use crate::config::Config;
use crate::models::{
    AuditLogItem, BookDetails, BookListItem, ChapterDetails, ChapterListItem, CreateBookPayload,
    CreateChapterPayload, CreatePagePayload, CreateShelfPayload, ListResponse, PageDetails,
    PageListItem, SearchResponse, ShelfDetails, ShelfListItem, UpdateBookPayload,
    UpdateChapterPayload, UpdatePagePayload, UpdateShelfPayload,
};
use anyhow::{Context, Result, bail};
use reqwest::Client;

/// Error preserving the HTTP status code returned by the BookStack API.
#[derive(Debug)]
pub struct ApiHttpError {
    pub status: reqwest::StatusCode,
    pub message: String,
}

impl std::fmt::Display for ApiHttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ApiHttpError {}

/// Convert a 1-indexed `page` and optional `count` (default 100) into BookStack's
/// `offset` query parameter for standard listing endpoints.
fn pagination_offset(page: Option<u32>, count: Option<u32>) -> Option<u32> {
    let p = page?;
    let effective_page = p.max(1);
    let effective_count = count.unwrap_or(100);
    Some((effective_page - 1).saturating_mul(effective_count))
}

/// HTTP client wrapper for interacting with the BookStack REST API.
#[derive(Debug, Clone)]
pub struct BookStackClient {
    pub client: Client,
    pub base_url: String,
    pub auth_header: String,
}

impl BookStackClient {
    /// Creates a new `BookStackClient` from the given configuration.
    pub fn new(config: &Config) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self {
            client,
            base_url: config.url.clone(),
            auth_header: config.auth_header(),
        }
    }

    /// Creates a new `BookStackClient` with a customized `reqwest::Client`.
    pub fn with_client(config: &Config, client: Client) -> Self {
        Self {
            client,
            base_url: config.url.clone(),
            auth_header: config.auth_header(),
        }
    }

    /// URL helper for the search endpoint.
    pub fn search_url(&self) -> String {
        format!("{}/api/search", self.base_url)
    }

    /// URL helper for the books listing endpoint.
    pub fn books_url(&self) -> String {
        format!("{}/api/books", self.base_url)
    }

    /// URL helper for an individual book endpoint.
    pub fn book_url(&self, id: u64) -> String {
        format!("{}/api/books/{}", self.base_url, id)
    }

    /// URL helper for the chapters listing endpoint.
    pub fn chapters_url(&self) -> String {
        format!("{}/api/chapters", self.base_url)
    }

    /// URL helper for an individual chapter endpoint.
    pub fn chapter_url(&self, id: u64) -> String {
        format!("{}/api/chapters/{}", self.base_url, id)
    }

    /// URL helper for the pages listing endpoint.
    pub fn pages_url(&self) -> String {
        format!("{}/api/pages", self.base_url)
    }

    /// URL helper for an individual page endpoint.
    pub fn page_url(&self, id: u64) -> String {
        format!("{}/api/pages/{}", self.base_url, id)
    }

    /// URL helper for exporting a page in Markdown.
    pub fn page_markdown_url(&self, id: u64) -> String {
        format!("{}/api/pages/{}/export/markdown", self.base_url, id)
    }

    /// URL helper for the shelves listing endpoint.
    pub fn shelves_url(&self) -> String {
        format!("{}/api/shelves", self.base_url)
    }

    /// URL helper for an individual shelf endpoint.
    pub fn shelf_url(&self, id: u64) -> String {
        format!("{}/api/shelves/{}", self.base_url, id)
    }

    /// URL helper for the audit log endpoint.
    pub fn audit_log_url(&self) -> String {
        format!("{}/api/audit-log", self.base_url)
    }

    /// Web UI URL helper for a book.
    pub fn book_web_url(&self, slug: &str) -> String {
        format!("{}/books/{}", self.base_url, slug)
    }

    /// Web UI URL helper for a shelf.
    pub fn shelf_web_url(&self, slug: &str) -> String {
        format!("{}/shelves/{}", self.base_url, slug)
    }

    /// Web UI URL helper for a chapter.
    pub fn chapter_web_url(&self, book_slug: &str, chapter_slug: &str) -> String {
        format!("{}/books/{}/chapter/{}", self.base_url, book_slug, chapter_slug)
    }

    /// Web UI URL helper for a page. Falls back to `/link/{id}` when `book_slug` is absent or empty.
    pub fn page_web_url(&self, book_slug: Option<&str>, page_slug: &str, page_id: u64) -> String {
        match book_slug {
            Some(bs) if !bs.is_empty() => format!("{}/books/{}/page/{}", self.base_url, bs, page_slug),
            _ => format!("{}/link/{}", self.base_url, page_id),
        }
    }

    /// Search across BookStack content (books, chapters, pages, shelves).
    /// Calls `GET {base_url}/api/search`.
    pub async fn search(
        &self,
        query: &str,
        page: Option<u32>,
        count: Option<u32>,
    ) -> Result<SearchResponse> {
        let mut req = self
            .client
            .get(self.search_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .query(&[("query", query)]);

        if let Some(p) = page {
            req = req.query(&[("page", p.to_string())]);
        }
        if let Some(c) = count {
            req = req.query(&[("count", c.to_string())]);
        }

        let resp = req.send().await.context("Failed to send search request")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Search request failed with status {}: {}", status, body);
        }

        let result = resp
            .json::<SearchResponse>()
            .await
            .context("Failed to deserialize search response")?;
        Ok(result)
    }

    /// Fetch page markdown.
    /// Calls `GET {base_url}/api/pages/{id}/export/markdown`.
    /// If markdown endpoint returns empty or non-200, fallbacks to `get_page(id)` and returns
    /// `page.markdown`, `page.raw_html`, or `page.html`.
    pub async fn get_page_markdown(&self, id: u64) -> Result<String> {
        let export_url = self.page_markdown_url(id);
        let resp = self
            .client
            .get(&export_url)
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await;

        if let Ok(res) = resp
            && res.status().is_success()
        {
            let text = res.text().await.unwrap_or_default();
            if !text.trim().is_empty() {
                return Ok(text);
            }
        }

        // Fallback to get_page(id)
        let page = self.get_page(id).await?;
        if let Some(md) = page.markdown
            && !md.trim().is_empty()
        {
            return Ok(md);
        }
        if let Some(raw) = page.raw_html
            && !raw.trim().is_empty()
        {
            return Ok(raw);
        }
        if let Some(html) = page.html
            && !html.trim().is_empty()
        {
            return Ok(html);
        }

        // Page exists in BookStack but currently has empty content
        Ok(format!("# {}\n\n*(This page is empty)*", page.name))
    }

    /// Fetch page details.
    /// Calls `GET {base_url}/api/pages/{id}`.
    pub async fn get_page(&self, id: u64) -> Result<PageDetails> {
        let url = self.page_url(id);
        let resp = self
            .client
            .get(&url)
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to request page {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Get page {} failed with status {}: {}", id, status, body);
        }

        let page = resp
            .json::<PageDetails>()
            .await
            .with_context(|| format!("Failed to deserialize page {} details", id))?;
        Ok(page)
    }

    /// List books.
    /// Calls `GET {base_url}/api/books`.
    pub async fn list_books(
        &self,
        page: Option<u32>,
        count: Option<u32>,
    ) -> Result<ListResponse<BookListItem>> {
        let mut req = self
            .client
            .get(self.books_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header);

        if let Some(offset) = pagination_offset(page, count) {
            req = req.query(&[("offset", offset.to_string())]);
        }
        if let Some(c) = count {
            req = req.query(&[("count", c.to_string())]);
        }

        let resp = req
            .send()
            .await
            .context("Failed to send list_books request")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("List books failed with status {}: {}", status, body);
        }

        let list_resp = resp
            .json::<ListResponse<BookListItem>>()
            .await
            .context("Failed to deserialize books list response")?;
        Ok(list_resp)
    }

    /// Get book details.
    /// Calls `GET {base_url}/api/books/{id}`.
    pub async fn get_book(&self, id: u64) -> Result<BookDetails> {
        let url = self.book_url(id);
        let resp = self
            .client
            .get(&url)
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to request book {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Get book {} failed with status {}: {}", id, status, body);
        }

        let book = resp
            .json::<BookDetails>()
            .await
            .with_context(|| format!("Failed to deserialize book {} details", id))?;
        Ok(book)
    }

    /// List chapters.
    /// Calls `GET {base_url}/api/chapters`.
    pub async fn list_chapters(
        &self,
        book_id: Option<u64>,
        page: Option<u32>,
        count: Option<u32>,
    ) -> Result<ListResponse<ChapterListItem>> {
        let mut req = self
            .client
            .get(self.chapters_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header);

        if let Some(bid) = book_id {
            req = req.query(&[("filter[book_id]", bid.to_string())]);
        }
        if let Some(offset) = pagination_offset(page, count) {
            req = req.query(&[("offset", offset.to_string())]);
        }
        if let Some(c) = count {
            req = req.query(&[("count", c.to_string())]);
        }

        let resp = req
            .send()
            .await
            .context("Failed to send list_chapters request")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("List chapters failed with status {}: {}", status, body);
        }

        let list_resp = resp
            .json::<ListResponse<ChapterListItem>>()
            .await
            .context("Failed to deserialize chapters list response")?;
        Ok(list_resp)
    }

    /// Get chapter details.
    /// Calls `GET {base_url}/api/chapters/{id}`.
    pub async fn get_chapter(&self, id: u64) -> Result<ChapterDetails> {
        let url = self.chapter_url(id);
        let resp = self
            .client
            .get(&url)
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to request chapter {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Get chapter {} failed with status {}: {}", id, status, body);
        }

        let chapter = resp
            .json::<ChapterDetails>()
            .await
            .with_context(|| format!("Failed to deserialize chapter {} details", id))?;
        Ok(chapter)
    }

    /// List shelves with optional pagination.
    /// Calls `GET {base_url}/api/shelves`.
    pub async fn list_shelves(
        &self,
        page: Option<u32>,
        count: Option<u32>,
    ) -> Result<ListResponse<ShelfListItem>> {
        let mut req = self
            .client
            .get(self.shelves_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header);

        if let Some(offset) = pagination_offset(page, count) {
            req = req.query(&[("offset", offset.to_string())]);
        }
        if let Some(c) = count {
            req = req.query(&[("count", c.to_string())]);
        }

        let resp = req
            .send()
            .await
            .context("Failed to send list_shelves request")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("List shelves failed with status {}: {}", status, body);
        }

        let list_resp = resp
            .json::<ListResponse<ShelfListItem>>()
            .await
            .context("Failed to deserialize shelves list response")?;
        Ok(list_resp)
    }

    /// Get shelf details.
    /// Calls `GET {base_url}/api/shelves/{id}`.
    pub async fn get_shelf(&self, id: u64) -> Result<ShelfDetails> {
        let url = self.shelf_url(id);
        let resp = self
            .client
            .get(&url)
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to request shelf {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Get shelf {} failed with status {}: {}", id, status, body);
        }

        let shelf = resp
            .json::<ShelfDetails>()
            .await
            .with_context(|| format!("Failed to deserialize shelf {} details", id))?;
        Ok(shelf)
    }

    /// List pages with optional filtering, pagination, and sorting.
    /// Calls `GET {base_url}/api/pages`.
    pub async fn list_pages(
        &self,
        book_id: Option<u64>,
        chapter_id: Option<u64>,
        page: Option<u32>,
        count: Option<u32>,
        sort: Option<&str>,
    ) -> Result<ListResponse<PageListItem>> {
        let mut req = self
            .client
            .get(self.pages_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header);

        if let Some(bid) = book_id {
            req = req.query(&[("filter[book_id]", bid.to_string())]);
        }
        if let Some(cid) = chapter_id {
            req = req.query(&[("filter[chapter_id]", cid.to_string())]);
        }
        if let Some(offset) = pagination_offset(page, count) {
            req = req.query(&[("offset", offset.to_string())]);
        }
        if let Some(c) = count {
            req = req.query(&[("count", c.to_string())]);
        }
        if let Some(s) = sort {
            req = req.query(&[("sort", s)]);
        }

        let resp = req
            .send()
            .await
            .context("Failed to send list_pages request")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("List pages failed with status {}: {}", status, body);
        }

        let list_resp = resp
            .json::<ListResponse<PageListItem>>()
            .await
            .context("Failed to deserialize pages list response")?;
        Ok(list_resp)
    }

    /// Fetch system audit log entries (`GET {base_url}/api/audit-log`).
    /// Requires admin permissions (`SettingsManage` and `UsersManage`) in BookStack >= v24.05.
    pub async fn get_audit_log(
        &self,
        page: Option<u32>,
        count: Option<u32>,
        sort: Option<&str>,
        activity_type: Option<&str>,
    ) -> Result<ListResponse<AuditLogItem>> {
        let mut req = self
            .client
            .get(self.audit_log_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header);

        if let Some(offset) = pagination_offset(page, count) {
            req = req.query(&[("offset", offset.to_string())]);
        }
        if let Some(c) = count {
            req = req.query(&[("count", c.to_string())]);
        }
        if let Some(s) = sort {
            req = req.query(&[("sort", s)]);
        }
        if let Some(t) = activity_type {
            req = req.query(&[("filter[type]", t)]);
        }

        let resp = req
            .send()
            .await
            .context("Failed to send audit_log request")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(ApiHttpError {
                status,
                message: format!("Audit log request failed with status {}: {}", status, body),
            }
            .into());
        }

        let list_resp = resp
            .json::<ListResponse<AuditLogItem>>()
            .await
            .context("Failed to deserialize audit log response")?;
        Ok(list_resp)
    }

    /// Create a new page.
    /// Calls `POST {base_url}/api/pages`.
    pub async fn create_page(&self, payload: &CreatePagePayload) -> Result<PageDetails> {
        let resp = self
            .client
            .post(self.pages_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .context("Failed to send create_page request")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Create page failed with status {}: {}", status, body);
        }

        let page = resp
            .json::<PageDetails>()
            .await
            .context("Failed to deserialize created page details")?;
        Ok(page)
    }

    /// Update an existing page.
    /// Calls `PUT {base_url}/api/pages/{id}`.
    pub async fn update_page(&self, id: u64, payload: &UpdatePagePayload) -> Result<PageDetails> {
        let resp = self
            .client
            .put(self.page_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .with_context(|| format!("Failed to send update_page request for page {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Update page {} failed with status {}: {}", id, status, body);
        }

        let page = resp
            .json::<PageDetails>()
            .await
            .with_context(|| format!("Failed to deserialize updated page {} details", id))?;
        Ok(page)
    }

    /// Delete a page.
    /// Calls `DELETE {base_url}/api/pages/{id}`.
    pub async fn delete_page(&self, id: u64) -> Result<()> {
        let resp = self
            .client
            .delete(self.page_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to send delete_page request for page {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Delete page {} failed with status {}: {}", id, status, body);
        }

        Ok(())
    }

    /// Create a new chapter.
    /// Calls `POST {base_url}/api/chapters`.
    pub async fn create_chapter(&self, payload: &CreateChapterPayload) -> Result<ChapterDetails> {
        let resp = self
            .client
            .post(self.chapters_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .context("Failed to send create_chapter request")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Create chapter failed with status {}: {}", status, body);
        }

        let chapter = resp
            .json::<ChapterDetails>()
            .await
            .context("Failed to deserialize created chapter details")?;
        Ok(chapter)
    }

    /// Update an existing chapter.
    /// Calls `PUT {base_url}/api/chapters/{id}`.
    pub async fn update_chapter(
        &self,
        id: u64,
        payload: &UpdateChapterPayload,
    ) -> Result<ChapterDetails> {
        let resp = self
            .client
            .put(self.chapter_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .with_context(|| format!("Failed to send update_chapter request for chapter {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!(
                "Update chapter {} failed with status {}: {}",
                id,
                status,
                body
            );
        }

        let chapter = resp
            .json::<ChapterDetails>()
            .await
            .with_context(|| format!("Failed to deserialize updated chapter {} details", id))?;
        Ok(chapter)
    }

    /// Delete a chapter.
    /// Calls `DELETE {base_url}/api/chapters/{id}`.
    pub async fn delete_chapter(&self, id: u64) -> Result<()> {
        let resp = self
            .client
            .delete(self.chapter_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to send delete_chapter request for chapter {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!(
                "Delete chapter {} failed with status {}: {}",
                id,
                status,
                body
            );
        }

        Ok(())
    }

    /// Create a new book.
    /// Calls `POST {base_url}/api/books`.
    pub async fn create_book(&self, payload: &CreateBookPayload) -> Result<BookDetails> {
        let resp = self
            .client
            .post(self.books_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .context("Failed to send create_book request")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Create book failed with status {}: {}", status, body);
        }

        let book = resp
            .json::<BookDetails>()
            .await
            .context("Failed to deserialize created book details")?;
        Ok(book)
    }

    /// Update an existing book.
    /// Calls `PUT {base_url}/api/books/{id}`.
    pub async fn update_book(&self, id: u64, payload: &UpdateBookPayload) -> Result<BookDetails> {
        let resp = self
            .client
            .put(self.book_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .with_context(|| format!("Failed to send update_book request for book {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Update book {} failed with status {}: {}", id, status, body);
        }

        let book = resp
            .json::<BookDetails>()
            .await
            .with_context(|| format!("Failed to deserialize updated book {} details", id))?;
        Ok(book)
    }

    /// Delete a book.
    /// Calls `DELETE {base_url}/api/books/{id}`.
    pub async fn delete_book(&self, id: u64) -> Result<()> {
        let resp = self
            .client
            .delete(self.book_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to send delete_book request for book {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Delete book {} failed with status {}: {}", id, status, body);
        }

        Ok(())
    }

    /// Create a new shelf.
    /// Calls `POST {base_url}/api/shelves`.
    pub async fn create_shelf(&self, payload: &CreateShelfPayload) -> Result<ShelfDetails> {
        let resp = self
            .client
            .post(self.shelves_url())
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .context("Failed to send create_shelf request")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Create shelf failed with status {}: {}", status, body);
        }

        let shelf = resp
            .json::<ShelfDetails>()
            .await
            .context("Failed to deserialize created shelf details")?;
        Ok(shelf)
    }

    /// Update an existing shelf.
    /// Calls `PUT {base_url}/api/shelves/{id}`.
    pub async fn update_shelf(
        &self,
        id: u64,
        payload: &UpdateShelfPayload,
    ) -> Result<ShelfDetails> {
        let resp = self
            .client
            .put(self.shelf_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .json(payload)
            .send()
            .await
            .with_context(|| format!("Failed to send update_shelf request for shelf {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!(
                "Update shelf {} failed with status {}: {}",
                id,
                status,
                body
            );
        }

        let shelf = resp
            .json::<ShelfDetails>()
            .await
            .with_context(|| format!("Failed to deserialize updated shelf {} details", id))?;
        Ok(shelf)
    }

    /// Add books to an existing shelf, preserving existing order and deduplicating.
    pub async fn add_books_to_shelf(&self, shelf_id: u64, book_ids: &[u64]) -> Result<ShelfDetails> {
        let shelf = self.get_shelf(shelf_id).await?;
        let mut merged: Vec<u64> = shelf
            .books
            .unwrap_or_default()
            .into_iter()
            .map(|b| b.id)
            .collect();
        for &id in book_ids {
            if !merged.contains(&id) {
                merged.push(id);
            }
        }
        self.update_shelf(
            shelf_id,
            &UpdateShelfPayload {
                books: Some(merged),
                ..Default::default()
            },
        )
        .await
    }

    /// Remove books from an existing shelf, preserving the order of remaining books.
    pub async fn remove_books_from_shelf(
        &self,
        shelf_id: u64,
        book_ids: &[u64],
    ) -> Result<ShelfDetails> {
        let shelf = self.get_shelf(shelf_id).await?;
        let remaining: Vec<u64> = shelf
            .books
            .unwrap_or_default()
            .into_iter()
            .map(|b| b.id)
            .filter(|id| !book_ids.contains(id))
            .collect();
        self.update_shelf(
            shelf_id,
            &UpdateShelfPayload {
                books: Some(remaining),
                ..Default::default()
            },
        )
        .await
    }

    /// Delete a shelf.
    /// Calls `DELETE {base_url}/api/shelves/{id}`.
    pub async fn delete_shelf(&self, id: u64) -> Result<()> {
        let resp = self
            .client
            .delete(self.shelf_url(id))
            .header(reqwest::header::AUTHORIZATION, &self.auth_header)
            .send()
            .await
            .with_context(|| format!("Failed to send delete_shelf request for shelf {}", id))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!(
                "Delete shelf {} failed with status {}: {}",
                id,
                status,
                body
            );
        }

        Ok(())
    }
}
