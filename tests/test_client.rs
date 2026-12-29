use mcp_bookstack::client::ApiHttpError;
use mcp_bookstack::models::*;
use mcp_bookstack::{BookStackClient, Config};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn test_config() -> Config {
    Config::new("https://bookstack.test", "token-id", "token-secret").unwrap()
}

#[test]
fn test_client_header_and_url_construction() {
    let config = test_config();
    let client = BookStackClient::new(&config);

    assert_eq!(client.base_url, "https://bookstack.test");
    assert_eq!(client.auth_header, "Token token-id:token-secret");

    assert_eq!(client.search_url(), "https://bookstack.test/api/search");
    assert_eq!(client.books_url(), "https://bookstack.test/api/books");
    assert_eq!(client.book_url(42), "https://bookstack.test/api/books/42");
    assert_eq!(client.chapters_url(), "https://bookstack.test/api/chapters");
    assert_eq!(
        client.chapter_url(10),
        "https://bookstack.test/api/chapters/10"
    );
    assert_eq!(client.pages_url(), "https://bookstack.test/api/pages");
    assert_eq!(client.page_url(99), "https://bookstack.test/api/pages/99");
    assert_eq!(
        client.page_markdown_url(99),
        "https://bookstack.test/api/pages/99/export/markdown"
    );
    assert_eq!(client.shelves_url(), "https://bookstack.test/api/shelves");
    assert_eq!(client.shelf_url(7), "https://bookstack.test/api/shelves/7");
}

#[tokio::test]
async fn test_get_page_markdown_fallback_to_page_markdown_field() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    tokio::spawn(async move {
        // First request: GET /api/pages/1/export/markdown -> returns 404
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = socket.read(&mut buf).await.unwrap();

        let response = "HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // Second request: GET /api/pages/1 -> returns JSON with markdown
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();

        let page_json =
            r##"{"id":1,"name":"Test","slug":"test","markdown":"# Fallback Markdown"}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            page_json.len(),
            page_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;
    });

    let md = client.get_page_markdown(1).await.unwrap();
    assert_eq!(md, "# Fallback Markdown");
}

#[tokio::test]
async fn test_get_page_markdown_direct_success() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = socket.read(&mut buf).await.unwrap();

        let content = "# Direct Export Markdown";
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
            content.len(),
            content
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;
    });

    let md = client.get_page_markdown(1).await.unwrap();
    assert_eq!(md, "# Direct Export Markdown");
}

#[tokio::test]
async fn test_get_page_markdown_fallback_to_raw_html() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    tokio::spawn(async move {
        // First request: export returns empty text
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = socket.read(&mut buf).await.unwrap();

        let response = "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // Second request: get_page returns page with raw_html
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();

        let page_json = r##"{"id":1,"name":"Test","slug":"test","raw_html":"<p>Raw HTML</p>"}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            page_json.len(),
            page_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;
    });

    let content = client.get_page_markdown(1).await.unwrap();
    assert_eq!(content, "<p>Raw HTML</p>");
}

#[tokio::test]
async fn test_get_page_markdown_empty_page_placeholder() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    tokio::spawn(async move {
        // First request: export returns empty text
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = socket.read(&mut buf).await.unwrap();

        let response = "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // Second request: get_page returns page with empty markdown and html
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();

        let page_json = r##"{"id":1,"name":"Blank Page","slug":"blank-page"}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            page_json.len(),
            page_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;
    });

    let content = client.get_page_markdown(1).await.unwrap();
    assert_eq!(content, "# Blank Page\n\n*(This page is empty)*");
}

#[tokio::test]
async fn test_search_and_list_endpoints() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    tokio::spawn(async move {
        // 1. search
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 2048];
        let n = socket.read(&mut buf).await.unwrap();
        let req_str = String::from_utf8_lossy(&buf[..n]);
        assert!(
            req_str
                .to_lowercase()
                .contains("authorization: token test_id:test_sec")
        );
        assert!(req_str.contains("query=rust"));

        let search_json = r##"{"data":[{"id":10,"name":"Rust Guide","slug":"rust-guide","type":"book"}],"total":1}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            search_json.len(),
            search_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 2. list_books
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();
        let books_json =
            r##"{"data":[{"id":10,"name":"Rust Guide","slug":"rust-guide"}],"total":1}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            books_json.len(),
            books_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 3. get_book
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();
        let book_json = r##"{"id":10,"name":"Rust Guide","slug":"rust-guide","contents":[]}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            book_json.len(),
            book_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 4. list_chapters with filter
        let (mut socket, _) = listener.accept().await.unwrap();
        let n = socket.read(&mut buf).await.unwrap();
        let req_str = String::from_utf8_lossy(&buf[..n]);
        assert!(
            req_str.contains("filter%5Bbook_id%5D=10") || req_str.contains("filter[book_id]=10")
        );
        let chapters_json =
            r##"{"data":[{"id":20,"book_id":10,"name":"Intro","slug":"intro"}],"total":1}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            chapters_json.len(),
            chapters_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 5. get_chapter
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();
        let chapter_json = r##"{"id":20,"book_id":10,"name":"Intro","slug":"intro","pages":[]}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            chapter_json.len(),
            chapter_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 6. list_shelves
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();
        let shelves_json =
            r##"{"data":[{"id":30,"name":"Dev Shelf","slug":"dev-shelf"}],"total":1}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            shelves_json.len(),
            shelves_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 7. get_shelf
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();
        let shelf_json = r##"{"id":30,"name":"Dev Shelf","slug":"dev-shelf","books":[]}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            shelf_json.len(),
            shelf_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;
    });

    let search_res = client.search("rust", Some(1), Some(10)).await.unwrap();
    assert_eq!(search_res.data.len(), 1);
    assert_eq!(search_res.data[0].name, "Rust Guide");

    let books = client.list_books(Some(1), Some(10)).await.unwrap();
    assert_eq!(books.total, Some(1));
    assert_eq!(books.data.len(), 1);
    assert_eq!(books.data[0].id, 10);

    let book = client.get_book(10).await.unwrap();
    assert_eq!(book.id, 10);

    let chapters = client.list_chapters(Some(10), None, None).await.unwrap();
    assert_eq!(chapters.total, Some(1));
    assert_eq!(chapters.data.len(), 1);
    assert_eq!(chapters.data[0].id, 20);

    let chapter = client.get_chapter(20).await.unwrap();
    assert_eq!(chapter.id, 20);

    let shelves = client.list_shelves(None, None).await.unwrap();
    assert_eq!(shelves.total, Some(1));
    assert_eq!(shelves.data.len(), 1);
    assert_eq!(shelves.data[0].id, 30);

    let shelf = client.get_shelf(30).await.unwrap();
    assert_eq!(shelf.id, 30);
}

#[tokio::test]
async fn test_client_mutation_methods() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    tokio::spawn(async move {
        // Helper to serve responses
        async fn handle_req(socket: &mut tokio::net::TcpStream, status: &str, body: &str) {
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await.unwrap();
            let response = format!(
                "HTTP/1.1 {}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                status,
                body.len(),
                body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            let _ = socket.shutdown().await;
        }

        // 1. POST /api/pages
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":42,"name":"New Page","slug":"new-page","book_id":10}"#,
        )
        .await;

        // 2. PUT /api/pages/42
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":42,"name":"Updated Page","slug":"updated-page","book_id":10}"#,
        )
        .await;

        // 3. DELETE /api/pages/42
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(&mut socket, "204 No Content", "").await;

        // 4. POST /api/chapters
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":20,"book_id":10,"name":"New Chapter","slug":"new-chapter"}"#,
        )
        .await;

        // 5. PUT /api/chapters/20
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":20,"book_id":10,"name":"Updated Chapter","slug":"updated-chapter"}"#,
        )
        .await;

        // 6. DELETE /api/chapters/20
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(&mut socket, "204 No Content", "").await;

        // 7. POST /api/books
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":10,"name":"New Book","slug":"new-book"}"#,
        )
        .await;

        // 8. PUT /api/books/10
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":10,"name":"Updated Book","slug":"updated-book"}"#,
        )
        .await;

        // 9. DELETE /api/books/10
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(&mut socket, "204 No Content", "").await;

        // 10. POST /api/shelves
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":30,"name":"New Shelf","slug":"new-shelf"}"#,
        )
        .await;

        // 11. PUT /api/shelves/30
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(
            &mut socket,
            "200 OK",
            r#"{"id":30,"name":"Updated Shelf","slug":"updated-shelf"}"#,
        )
        .await;

        // 12. DELETE /api/shelves/30
        let (mut socket, _) = listener.accept().await.unwrap();
        handle_req(&mut socket, "204 No Content", "").await;
    });

    // 1. create_page
    let new_page = client
        .create_page(&CreatePagePayload {
            name: "New Page".to_string(),
            book_id: Some(10),
            chapter_id: None,
            markdown: Some("# Hello".to_string()),
            html: None,
            priority: None,
            tags: None,
        })
        .await
        .unwrap();
    assert_eq!(new_page.id, 42);
    assert_eq!(new_page.name, "New Page");

    // 2. update_page
    let updated_page = client
        .update_page(
            42,
            &UpdatePagePayload {
                name: Some("Updated Page".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated_page.id, 42);
    assert_eq!(updated_page.name, "Updated Page");

    // 3. delete_page
    client.delete_page(42).await.unwrap();

    // 4. create_chapter
    let new_chapter = client
        .create_chapter(&CreateChapterPayload {
            book_id: 10,
            name: "New Chapter".to_string(),
            description: None,
            description_html: None,
            priority: None,
            tags: None,
            default_template_id: None,
        })
        .await
        .unwrap();
    assert_eq!(new_chapter.id, 20);

    // 5. update_chapter
    let updated_chapter = client
        .update_chapter(
            20,
            &UpdateChapterPayload {
                name: Some("Updated Chapter".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated_chapter.id, 20);

    // 6. delete_chapter
    client.delete_chapter(20).await.unwrap();

    // 7. create_book
    let new_book = client
        .create_book(&CreateBookPayload {
            name: "New Book".to_string(),
            description: None,
            description_html: None,
            tags: None,
            default_template_id: None,
        })
        .await
        .unwrap();
    assert_eq!(new_book.id, 10);

    // 8. update_book
    let updated_book = client
        .update_book(
            10,
            &UpdateBookPayload {
                name: Some("Updated Book".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated_book.id, 10);

    // 9. delete_book
    client.delete_book(10).await.unwrap();

    // 10. create_shelf
    let new_shelf = client
        .create_shelf(&CreateShelfPayload {
            name: "New Shelf".to_string(),
            description: None,
            description_html: None,
            books: Some(vec![10]),
            tags: None,
        })
        .await
        .unwrap();
    assert_eq!(new_shelf.id, 30);

    // 11. update_shelf
    let updated_shelf = client
        .update_shelf(
            30,
            &UpdateShelfPayload {
                name: Some("Updated Shelf".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated_shelf.id, 30);

    // 12. delete_shelf
    client.delete_shelf(30).await.unwrap();
}

#[tokio::test]
async fn test_audit_log_and_list_pages_endpoints() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    assert_eq!(client.audit_log_url(), format!("{}/api/audit-log", server_url));

    tokio::spawn(async move {
        let mut buf = [0u8; 2048];

        // 1. list_pages with sort
        let (mut socket, _) = listener.accept().await.unwrap();
        let n = socket.read(&mut buf).await.unwrap();
        let req_str = String::from_utf8_lossy(&buf[..n]);
        assert!(req_str.contains("GET /api/pages"));
        assert!(req_str.contains("sort=-updated_at"));
        let pages_json = r##"{"data":[{"id":1,"name":"Recent Page","slug":"recent-page","book_id":10,"updated_at":"2026-11-26T12:00:00Z"}],"total":1}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            pages_json.len(),
            pages_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 2. get_audit_log success
        let (mut socket, _) = listener.accept().await.unwrap();
        let n = socket.read(&mut buf).await.unwrap();
        let req_str = String::from_utf8_lossy(&buf[..n]);
        assert!(req_str.contains("GET /api/audit-log"));
        let audit_json = r##"{"data":[{"id":1,"type":"page_update","user_id":1,"loggable_id":42,"loggable_type":"page","created_at":"2026-11-26T12:00:00Z","user":{"id":1,"name":"Admin"}}],"total":1}"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            audit_json.len(),
            audit_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 3. get_audit_log 403 Forbidden
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();
        let err_json = r##"{"error":{"code":403,"message":"Forbidden"}}"##;
        let response = format!(
            "HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            err_json.len(),
            err_json
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;
    });

    let pages = client
        .list_pages(None, None, None, Some(5), Some("-updated_at"))
        .await
        .unwrap();
    assert_eq!(pages.total, Some(1));
    assert_eq!(pages.data.len(), 1);
    assert_eq!(pages.data[0].name, "Recent Page");

    let audit = client
        .get_audit_log(None, Some(5), Some("-created_at"), None)
        .await
        .unwrap();
    assert_eq!(audit.data.len(), 1);
    assert_eq!(audit.data[0].r#type, "page_update");

    let err = client
        .get_audit_log(None, Some(5), None, None)
        .await
        .unwrap_err();
    let http_err = err.downcast_ref::<ApiHttpError>().expect("Expected ApiHttpError");
    assert_eq!(http_err.status, reqwest::StatusCode::FORBIDDEN);
}

async fn read_http_request(socket: &mut tokio::net::TcpStream) -> String {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let mut header_end = None;
    let mut content_length = 0usize;

    loop {
        let n = socket.read(&mut buf).await.unwrap();
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);

        if header_end.is_none()
            && let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n")
        {
            let end = pos + 4;
            header_end = Some(end);
            let headers = String::from_utf8_lossy(&data[..pos]);
            for line in headers.lines() {
                if let Some((k, v)) = line.split_once(':')
                    && k.trim().eq_ignore_ascii_case("content-length")
                {
                    content_length = v.trim().parse::<usize>().unwrap_or(0);
                }
            }
        }

        if let Some(end) = header_end
            && data.len() >= end + content_length
        {
            break;
        }
    }

    String::from_utf8_lossy(&data).into_owned()
}

async fn send_json_response(socket: &mut tokio::net::TcpStream, status: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        status,
        body.len(),
        body
    );
    socket.write_all(response.as_bytes()).await.unwrap();
    let _ = socket.shutdown().await;
}

#[test]
fn test_web_url_helpers() {
    let client = BookStackClient::new(&test_config());

    assert_eq!(
        client.book_web_url("rust-guide"),
        "https://bookstack.test/books/rust-guide"
    );
    assert_eq!(
        client.shelf_web_url("dev-shelf"),
        "https://bookstack.test/shelves/dev-shelf"
    );
    assert_eq!(
        client.chapter_web_url("rust-guide", "getting-started"),
        "https://bookstack.test/books/rust-guide/chapter/getting-started"
    );
    assert_eq!(
        client.page_web_url(Some("rust-guide"), "intro", 42),
        "https://bookstack.test/books/rust-guide/page/intro"
    );
    assert_eq!(
        client.page_web_url(None, "intro", 42),
        "https://bookstack.test/link/42"
    );
    assert_eq!(
        client.page_web_url(Some(""), "intro", 42),
        "https://bookstack.test/link/42"
    );
}

#[tokio::test]
async fn test_pagination_offset_and_search_page_and_totals() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    tokio::spawn(async move {
        let mut req_lines = Vec::new();
        let bodies = [
            // 1. list_books(Some(2), Some(50))
            r#"{"data":[{"id":1,"name":"Book 1","slug":"book-1"}],"total":123}"#,
            // 2. list_shelves(Some(2), None)
            r#"{"data":[{"id":2,"name":"Shelf 1","slug":"shelf-1"}],"total":234}"#,
            // 3. list_pages(None, None, Some(1), Some(100), None)
            r#"{"data":[{"id":3,"name":"Page 1","slug":"page-1"}],"total":345}"#,
            // 4. list_chapters(Some(10), Some(0), Some(25))
            r#"{"data":[{"id":4,"book_id":10,"name":"Chap 1","slug":"chap-1"}],"total":456}"#,
            // 5. get_audit_log(Some(2), Some(50), None, None)
            r#"{"data":[{"id":5,"type":"page_create","user_id":1,"loggable_id":3,"loggable_type":"page","created_at":"2026-11-26T12:00:00Z"}],"total":567}"#,
            // 6. search("rust", Some(2), Some(20))
            r#"{"data":[{"id":6,"name":"Rust","slug":"rust","type":"page"}],"total":678}"#,
        ];

        for body in bodies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let req = read_http_request(&mut socket).await;
            let first_line = req.lines().next().unwrap_or_default().to_string();
            req_lines.push(first_line);
            send_json_response(&mut socket, "200 OK", body).await;
        }

        // 1. list_books: page=2, count=50 -> offset=50&count=50
        assert!(req_lines[0].starts_with("GET /api/books?"), "got: {}", req_lines[0]);
        assert!(req_lines[0].contains("offset=50"), "got: {}", req_lines[0]);
        assert!(req_lines[0].contains("count=50"), "got: {}", req_lines[0]);

        // 2. list_shelves: page=2, count=None -> offset=100 (no count)
        assert!(req_lines[1].starts_with("GET /api/shelves?"), "got: {}", req_lines[1]);
        assert!(req_lines[1].contains("offset=100"), "got: {}", req_lines[1]);
        assert!(!req_lines[1].contains("count="), "got: {}", req_lines[1]);

        // 3. list_pages: page=1, count=100 -> offset=0&count=100
        assert!(req_lines[2].starts_with("GET /api/pages?"), "got: {}", req_lines[2]);
        assert!(req_lines[2].contains("offset=0"), "got: {}", req_lines[2]);
        assert!(req_lines[2].contains("count=100"), "got: {}", req_lines[2]);

        // 4. list_chapters: page=0, count=25 -> offset=0&count=25
        assert!(req_lines[3].starts_with("GET /api/chapters?"), "got: {}", req_lines[3]);
        assert!(req_lines[3].contains("offset=0"), "got: {}", req_lines[3]);
        assert!(req_lines[3].contains("count=25"), "got: {}", req_lines[3]);

        // 5. get_audit_log: page=2, count=50 -> offset=50&count=50
        assert!(req_lines[4].starts_with("GET /api/audit-log?"), "got: {}", req_lines[4]);
        assert!(req_lines[4].contains("offset=50"), "got: {}", req_lines[4]);
        assert!(req_lines[4].contains("count=50"), "got: {}", req_lines[4]);

        // 6. search: page=2, count=20 -> page=2&count=20 (NOT offset=)
        assert!(req_lines[5].starts_with("GET /api/search?"), "got: {}", req_lines[5]);
        assert!(req_lines[5].contains("page=2"), "got: {}", req_lines[5]);
        assert!(req_lines[5].contains("count=20"), "got: {}", req_lines[5]);
        assert!(!req_lines[5].contains("offset="), "got: {}", req_lines[5]);
    });

    let books = client.list_books(Some(2), Some(50)).await.unwrap();
    assert_eq!(books.total, Some(123));
    assert_eq!(books.data.len(), 1);

    let shelves = client.list_shelves(Some(2), None).await.unwrap();
    assert_eq!(shelves.total, Some(234));
    assert_eq!(shelves.data.len(), 1);

    let pages = client
        .list_pages(None, None, Some(1), Some(100), None)
        .await
        .unwrap();
    assert_eq!(pages.total, Some(345));
    assert_eq!(pages.data.len(), 1);

    let chapters = client
        .list_chapters(Some(10), Some(0), Some(25))
        .await
        .unwrap();
    assert_eq!(chapters.total, Some(456));
    assert_eq!(chapters.data.len(), 1);

    let audit = client
        .get_audit_log(Some(2), Some(50), None, None)
        .await
        .unwrap();
    assert_eq!(audit.total, Some(567));
    assert_eq!(audit.data.len(), 1);

    let search = client.search("rust", Some(2), Some(20)).await.unwrap();
    assert_eq!(search.total, Some(678));
    assert_eq!(search.data.len(), 1);
}

#[tokio::test]
async fn test_add_books_to_shelf_preserves_order_and_deduplicates() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    let server_handle = tokio::spawn(async move {
        // 1. GET /api/shelves/30
        let (mut socket, _) = listener.accept().await.unwrap();
        let req = read_http_request(&mut socket).await;
        assert!(req.starts_with("GET /api/shelves/30 "), "got: {}", req);
        send_json_response(
            &mut socket,
            "200 OK",
            r#"{"id":30,"name":"Dev Shelf","slug":"dev-shelf","books":[{"id":5,"name":"B5","slug":"b5"},{"id":2,"name":"B2","slug":"b2"}]}"#,
        )
        .await;

        // 2. PUT /api/shelves/30
        let (mut socket, _) = listener.accept().await.unwrap();
        let req = read_http_request(&mut socket).await;
        assert!(req.starts_with("PUT /api/shelves/30 "), "got: {}", req);
        let body = req.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
        let parsed: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(parsed["books"], serde_json::json!([5, 2, 8, 9]));
        send_json_response(
            &mut socket,
            "200 OK",
            r#"{"id":30,"name":"Dev Shelf","slug":"dev-shelf","books":[{"id":5,"name":"B5","slug":"b5"},{"id":2,"name":"B2","slug":"b2"},{"id":8,"name":"B8","slug":"b8"},{"id":9,"name":"B9","slug":"b9"}]}"#,
        )
        .await;
    });

    let updated = client
        .add_books_to_shelf(30, &[2, 8, 5, 9, 8])
        .await
        .unwrap();
    server_handle.await.unwrap();
    let ids: Vec<u64> = updated.books.unwrap().into_iter().map(|b| b.id).collect();
    assert_eq!(ids, vec![5, 2, 8, 9]);
}

#[tokio::test]
async fn test_remove_books_from_shelf_keeps_remaining_in_order() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_url = format!("http://127.0.0.1:{}", port);

    let config = Config::new(&server_url, "test_id", "test_sec").unwrap();
    let client = BookStackClient::new(&config);

    let server_handle = tokio::spawn(async move {
        // 1. GET /api/shelves/30
        let (mut socket, _) = listener.accept().await.unwrap();
        let req = read_http_request(&mut socket).await;
        assert!(req.starts_with("GET /api/shelves/30 "), "got: {}", req);
        send_json_response(
            &mut socket,
            "200 OK",
            r#"{"id":30,"name":"Dev Shelf","slug":"dev-shelf","books":[{"id":5,"name":"B5","slug":"b5"},{"id":2,"name":"B2","slug":"b2"},{"id":8,"name":"B8","slug":"b8"},{"id":9,"name":"B9","slug":"b9"}]}"#,
        )
        .await;

        // 2. PUT /api/shelves/30
        let (mut socket, _) = listener.accept().await.unwrap();
        let req = read_http_request(&mut socket).await;
        assert!(req.starts_with("PUT /api/shelves/30 "), "got: {}", req);
        let body = req.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
        let parsed: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(parsed["books"], serde_json::json!([5, 9]));
        send_json_response(
            &mut socket,
            "200 OK",
            r#"{"id":30,"name":"Dev Shelf","slug":"dev-shelf","books":[{"id":5,"name":"B5","slug":"b5"},{"id":9,"name":"B9","slug":"b9"}]}"#,
        )
        .await;
    });

    let updated = client
        .remove_books_from_shelf(30, &[2, 8, 999])
        .await
        .unwrap();
    server_handle.await.unwrap();
    let ids: Vec<u64> = updated.books.unwrap().into_iter().map(|b| b.id).collect();
    assert_eq!(ids, vec![5, 9]);
}
