use mcp_bookstack::server::clean_html_snippet;
use mcp_bookstack::{BookStackClient, BookStackServer, Config};
use rmcp::handler::server::wrapper::Parameters;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Helper to run a mock HTTP server on a random local port
async fn spawn_mock_bookstack() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{}", addr);

    let handle = tokio::spawn(async move {
        loop {
            let (mut socket, _) = match listener.accept().await {
                Ok(conn) => conn,
                Err(_) => break,
            };

            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");

                let (status, content_type, body) = if first_line.starts_with("POST /api/pages") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":42,"name":"New Page","slug":"new-page","book_id":10}"#,
                    )
                } else if first_line.starts_with("PUT /api/pages/42") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":42,"name":"Updated Page","slug":"updated-page","book_id":10}"#,
                    )
                } else if first_line.starts_with("DELETE /api/pages/42") {
                    ("204 No Content", "text/plain", "")
                } else if first_line.starts_with("POST /api/chapters") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":20,"book_id":10,"book_slug":"advanced-systems","name":"New Chapter","slug":"new-chapter"}"#,
                    )
                } else if first_line.starts_with("PUT /api/chapters/20") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":20,"book_id":10,"book_slug":"advanced-systems","name":"Updated Chapter","slug":"updated-chapter"}"#,
                    )
                } else if first_line.starts_with("DELETE /api/chapters/20") {
                    ("204 No Content", "text/plain", "")
                } else if first_line.starts_with("POST /api/books") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":10,"name":"New Book","slug":"new-book"}"#,
                    )
                } else if first_line.starts_with("PUT /api/books/10") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":10,"name":"Updated Book","slug":"updated-book"}"#,
                    )
                } else if first_line.starts_with("DELETE /api/books/10") {
                    ("204 No Content", "text/plain", "")
                } else if first_line.starts_with("POST /api/shelves") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":5,"name":"New Shelf","slug":"new-shelf"}"#,
                    )
                } else if first_line.starts_with("PUT /api/shelves/5") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":5,"name":"Updated Shelf","slug":"updated-shelf"}"#,
                    )
                } else if first_line.starts_with("DELETE /api/shelves/5") {
                    ("204 No Content", "text/plain", "")
                } else if first_line.contains("/api/search") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"data":[{"id":42,"name":"Rust Guide","slug":"rust-guide","type":"page","url":"https://example.com/books/rust/page/rust-guide","preview_html":{"name":"Rust Guide","content":"Learn <strong>Rust</strong> fast"},"book_id":1,"tags":[],"created_at":"2026-11-20T10:00:00Z","updated_at":"2026-11-26T15:30:00Z"}],"total":1}"#,
                    )
                } else if first_line.contains("/api/pages/42/export/markdown") {
                    (
                        "200 OK",
                        "text/plain; charset=UTF-8",
                        "# Rust Guide\n\nWelcome to BookStack documentation written in Rust.",
                    )
                } else if first_line.starts_with("GET /api/pages") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"data":[{"id":42,"name":"Rust Guide","slug":"rust-guide","book_id":10,"chapter_id":20,"revision_count":3,"created_at":"2026-11-20T10:00:00Z","updated_at":"2026-11-26T15:30:00Z","updated_by":1}],"total":1}"#,
                    )
                } else if first_line.contains("/api/audit-log") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"data":[{"id":1,"type":"page_update","detail":"Updated section 2","user_id":1,"loggable_id":42,"loggable_type":"page","created_at":"2026-11-26T15:30:00Z","user":{"id":1,"name":"Admin","slug":"admin"}}],"total":1}"#,
                    )
                } else if first_line.contains("/api/books/10") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":10,"name":"Advanced Systems","slug":"advanced-systems","description":"Deep systems guide","created_at":"2026-11-01T08:00:00Z","updated_at":"2026-11-25T12:00:00Z","updated_by":{"id":1,"name":"Admin"},"tags":[{"name":"team","value":"infra"},{"name":"rust","value":""}],"shelves":[{"id":5,"name":"Engineering Shelf","slug":"engineering-shelf"}],"contents":[{"id":20,"name":"Concurrency","slug":"concurrency","type":"chapter","pages":[{"id":42,"name":"Rust Guide","slug":"rust-guide"}]}]}"#,
                    )
                } else if first_line.contains("/api/books") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"data":[{"id":10,"name":"Advanced Systems","slug":"advanced-systems","description":"Deep systems guide","created_at":"2026-11-01T08:00:00Z","updated_at":"2026-11-25T12:00:00Z","updated_by":1}],"total":1}"#,
                    )
                } else if first_line.contains("/api/shelves/5") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":5,"name":"Engineering Shelf","slug":"engineering-shelf","description":"All engineering books","created_at":"2026-10-15T09:00:00Z","updated_at":"2026-11-24T11:00:00Z","tags":[{"name":"org","value":"eng"}],"books":[{"id":10,"name":"Advanced Systems","slug":"advanced-systems"}]}"#,
                    )
                } else if first_line.contains("/api/shelves") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"data":[{"id":5,"name":"Engineering Shelf","slug":"engineering-shelf","description":"All engineering books","created_at":"2026-10-15T09:00:00Z","updated_at":"2026-11-24T11:00:00Z"}],"total":1}"#,
                    )
                } else if first_line.contains("/api/chapters/20") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"id":20,"book_id":10,"book_slug":"advanced-systems","name":"Concurrency","slug":"concurrency","description":"Threads and channels","created_at":"2026-11-02T09:00:00Z","updated_at":"2026-11-25T14:00:00Z","pages":[{"id":42,"name":"Rust Guide","slug":"rust-guide"}]}"#,
                    )
                } else if first_line.contains("/api/chapters") {
                    (
                        "200 OK",
                        "application/json",
                        r#"{"data":[{"id":20,"book_id":10,"name":"Concurrency","slug":"concurrency","description":"Threads and channels","created_at":"2026-11-02T09:00:00Z","updated_at":"2026-11-25T14:00:00Z"}],"total":1}"#,
                    )
                } else {
                    ("404 Not Found", "text/plain", "Not Found")
                };

                let response = format!(
                    "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status,
                    content_type,
                    body.len(),
                    body
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });

    (base_url, handle)
}

#[test]
fn test_clean_html_snippet() {
    let snippet = "This is a <strong>highlighted</strong> snippet with &amp; entity.";
    let cleaned = clean_html_snippet(snippet);
    assert_eq!(cleaned, "This is a **highlighted** snippet with & entity.");

    // Verify entities with comparison operators are preserved without dropping inner text
    let code_snippet = "Compare where a &lt; b and c &gt; d.";
    let cleaned_code = clean_html_snippet(code_snippet);
    assert_eq!(cleaned_code, "Compare where a < b and c > d.");
}

#[tokio::test]
async fn test_server_tool_definitions() {
    let config = Config::new("https://bookstack.example.com", "id", "secret").unwrap();
    let client = Arc::new(BookStackClient::new(&config));
    let server = BookStackServer::new(client);

    let tools = server.tool_router.list_all();
    assert_eq!(tools.len(), 24);

    let expected_tools = [
        "search_content",
        "read_page",
        "list_pages",
        "create_page",
        "update_page",
        "delete_page",
        "list_books",
        "get_book_details",
        "create_book",
        "update_book",
        "delete_book",
        "list_shelves",
        "get_shelf_details",
        "add_books_to_shelf",
        "remove_books_from_shelf",
        "create_shelf",
        "update_shelf",
        "delete_shelf",
        "list_chapters",
        "read_chapter",
        "create_chapter",
        "update_chapter",
        "delete_chapter",
        "get_recent_activity",
    ];

    let tool_names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    for expected in expected_tools {
        assert!(tool_names.contains(&expected), "Missing tool: {}", expected);
    }

    for tool in &tools {
        assert!(
            tool.description.is_some(),
            "Tool {} missing description",
            tool.name
        );
    }

    // Verify tools use anyOf for optional parameters (portable JSON Schema)
    for tool_name in ["list_books", "list_shelves", "search_content"] {
        let tool = tools.iter().find(|t| t.name == tool_name).unwrap();
        let schema_json = serde_json::to_value(&tool.input_schema).unwrap();
        let page_prop = &schema_json["properties"]["page"];
        assert!(
            page_prop.get("anyOf").is_some(),
            "Expected anyOf in {}.page schema, got: {:?}",
            tool_name,
            page_prop
        );
        let count_prop = &schema_json["properties"]["count"];
        assert!(
            count_prop.get("anyOf").is_some(),
            "Expected anyOf in {}.count schema, got: {:?}",
            tool_name,
            count_prop
        );
    }

    // Verify write tools use anyOf for nullable parameters
    let create_page_tool = tools.iter().find(|t| t.name == "create_page").unwrap();
    let cp_schema = serde_json::to_value(&create_page_tool.input_schema).unwrap();
    assert!(cp_schema["properties"]["book_id"].get("anyOf").is_some());
    assert!(cp_schema["properties"]["markdown"].get("anyOf").is_some());
    assert!(cp_schema["properties"]["tags"].get("anyOf").is_some());

    let create_shelf_tool = tools.iter().find(|t| t.name == "create_shelf").unwrap();
    let cs_schema = serde_json::to_value(&create_shelf_tool.input_schema).unwrap();
    assert!(cs_schema["properties"]["books"].get("anyOf").is_some());

    // Verify TagInput.order uses anyOf for portable schema
    let tag_order = &cp_schema["$defs"]["TagInput"]["properties"]["order"];
    assert!(
        tag_order.get("anyOf").is_some(),
        "Expected anyOf in TagInput.order schema, got: {:?}",
        tag_order
    );
}

#[tokio::test]
async fn test_tools_execution_with_mock_bookstack() {
    let (base_url, _handle) = spawn_mock_bookstack().await;
    let config = Config::new(&base_url, "test_token_id", "test_token_secret").unwrap();
    let client = Arc::new(BookStackClient::new(&config));
    let server = BookStackServer::new(client);

    // 1. search_content
    use mcp_bookstack::server::{
        GetBookDetailsArgs, GetRecentActivityArgs, ListBooksArgs, ListChaptersArgs, ListPagesArgs,
        ListShelvesArgs, ReadChapterArgs, ReadPageArgs, SearchContentArgs,
    };

    let search_res = server
        .search_content(Parameters(SearchContentArgs {
            query: "Rust".to_string(),
            page: None,
            count: None,
        }))
        .await
        .expect("search_content failed");
    assert!(search_res.contains("Rust Guide"));
    assert!(search_res.contains("42"));
    assert!(search_res.contains("**Rust**"));
    assert!(search_res.contains("**Updated**: 2026-11-26T15:30:00Z"));

    // 2. read_page
    let page_res = server
        .read_page(Parameters(ReadPageArgs { page_id: 42 }))
        .await
        .expect("read_page failed");
    assert!(page_res.contains("# Rust Guide"));
    assert!(page_res.contains("Welcome to BookStack documentation"));

    // 3. list_books
    let books_res = server
        .list_books(Parameters(ListBooksArgs {
            page: None,
            count: None,
        }))
        .await
        .expect("list_books failed");
    assert!(books_res.contains("*Showing 1 of 1 total (page 1, count 100)*"));
    assert!(books_res.contains("Advanced Systems"));
    assert!(books_res.contains("ID: 10"));
    assert!(books_res.contains("Updated: 2026-11-25T12:00:00Z (by User #1)"));

    // 4. get_book_details
    let book_res = server
        .get_book_details(Parameters(GetBookDetailsArgs { book_id: 10 }))
        .await
        .expect("get_book_details failed");
    assert!(book_res.contains("Advanced Systems"));
    assert!(book_res.contains(&format!("- **URL**: {}/books/advanced-systems", base_url)));
    assert!(book_res.contains("- **Tags**: team=infra, rust"));
    assert!(book_res.contains("- **Shelves**: Engineering Shelf (ID: 5, Slug: `engineering-shelf`)"));
    assert!(book_res.contains("Concurrency"));
    assert!(book_res.contains("Rust Guide"));
    assert!(book_res.contains("**Updated**: 2026-11-25T12:00:00Z (by Admin (ID: 1))"));

    // 5. list_shelves
    let shelves_res = server
        .list_shelves(Parameters(ListShelvesArgs::default()))
        .await
        .expect("list_shelves failed");
    assert!(shelves_res.contains("*Showing 1 of 1 total (page 1, count 100)*"));
    assert!(shelves_res.contains("Engineering Shelf"));
    assert!(shelves_res.contains("ID: 5"));
    assert!(shelves_res.contains("Updated: 2026-11-24T11:00:00Z"));

    // 6. read_chapter
    let chapter_res = server
        .read_chapter(Parameters(ReadChapterArgs { chapter_id: 20 }))
        .await
        .expect("read_chapter failed");
    assert!(chapter_res.contains("Concurrency"));
    assert!(chapter_res.contains(&format!(
        "- **URL**: {}/books/advanced-systems/chapter/concurrency",
        base_url
    )));
    assert!(chapter_res.contains("Rust Guide"));
    assert!(chapter_res.contains("**Updated**: 2026-11-25T14:00:00Z"));

    // 7. list_chapters
    let list_chap_res = server
        .list_chapters(Parameters(ListChaptersArgs {
            book_id: Some(10),
            page: None,
            count: None,
        }))
        .await
        .expect("list_chapters failed");
    assert!(list_chap_res.contains("*Showing 1 of 1 total (page 1, count 100)*"));
    assert!(list_chap_res.contains("Concurrency"));
    assert!(list_chap_res.contains("ID: 20"));
    assert!(list_chap_res.contains("Updated: 2026-11-25T14:00:00Z"));

    // 8. list_pages
    let list_pages_res = server
        .list_pages(Parameters(ListPagesArgs {
            sort: Some("-updated_at".to_string()),
            ..Default::default()
        }))
        .await
        .expect("list_pages failed");
    assert!(list_pages_res.contains("*Showing 1 of 1 total (page 1, count 100)*"));
    assert!(list_pages_res.contains("Rust Guide"));
    assert!(list_pages_res.contains("Revisions: 3"));
    assert!(list_pages_res.contains("Updated: 2026-11-26T15:30:00Z (by User #1)"));

    // 9. get_recent_activity (audit-log path)
    let activity_res = server
        .get_recent_activity(Parameters(GetRecentActivityArgs::default()))
        .await
        .expect("get_recent_activity failed");
    assert!(activity_res.contains("Recent Activity (Audit Log)"));
    assert!(activity_res.contains("[page_update]"));
    assert!(activity_res.contains("Admin (ID: 1)"));
    assert!(activity_res.contains("Updated section 2"));
}

#[tokio::test]
async fn test_write_tools_execution_and_safety_guards() {
    let (base_url, _handle) = spawn_mock_bookstack().await;
    let config = Config::new(&base_url, "test_token_id", "test_token_secret").unwrap();
    let client = Arc::new(BookStackClient::new(&config));

    // Server with allow_delete = false (default)
    let server = BookStackServer::new(client.clone());

    use mcp_bookstack::server::{
        CreateBookArgs, CreateChapterArgs, CreatePageArgs, CreateShelfArgs, DeleteBookArgs,
        DeleteChapterArgs, DeletePageArgs, DeleteShelfArgs, UpdateBookArgs, UpdateChapterArgs,
        UpdatePageArgs, UpdateShelfArgs,
    };

    // Test create_page validation (requires book_id or chapter_id)
    let invalid_create = server
        .create_page(Parameters(CreatePageArgs {
            name: "Invalid".to_string(),
            book_id: None,
            chapter_id: None,
            markdown: Some("# Hi".to_string()),
            html: None,
            priority: None,
            tags: None,
        }))
        .await;
    assert!(invalid_create.is_err());

    // Test create_page success
    let page_res = server
        .create_page(Parameters(CreatePageArgs {
            name: "New Page".to_string(),
            book_id: Some(10),
            chapter_id: None,
            markdown: Some("# Hi".to_string()),
            html: None,
            priority: None,
            tags: None,
        }))
        .await
        .expect("create_page failed");
    assert!(page_res.contains("# Page Created Successfully"));
    assert!(page_res.contains("**ID**: 42"));
    assert!(page_res.contains(&format!("- **URL**: {}/link/42", base_url)));

    // Test update_page success
    let update_res = server
        .update_page(Parameters(UpdatePageArgs {
            page_id: 42,
            name: Some("Updated Page".to_string()),
            book_id: None,
            chapter_id: None,
            markdown: None,
            html: None,
            priority: None,
            tags: None,
        }))
        .await
        .expect("update_page failed");
    assert!(update_res.contains("# Page Updated Successfully"));
    assert!(update_res.contains(&format!("- **URL**: {}/link/42", base_url)));

    // Test delete_page guarded by allow_delete = false
    let delete_denied = server
        .delete_page(Parameters(DeletePageArgs {
            page_id: 42,
            confirm: true,
        }))
        .await;
    let err_str = delete_denied.unwrap_err().message;
    assert!(err_str.contains("Deletions are disabled on this server"));

    // Server with allow_delete = true
    let server_with_delete = BookStackServer::new(client).with_allow_delete(true);

    // Test delete without confirm flag
    let delete_unconfirmed = server_with_delete
        .delete_page(Parameters(DeletePageArgs {
            page_id: 42,
            confirm: false,
        }))
        .await;
    let err_unconf = delete_unconfirmed.unwrap_err().message;
    assert!(err_unconf.contains("'confirm' must be explicitly set to true"));

    // Test delete with confirm: true
    let delete_ok = server_with_delete
        .delete_page(Parameters(DeletePageArgs {
            page_id: 42,
            confirm: true,
        }))
        .await
        .expect("delete_page failed");
    assert!(delete_ok.contains("# Page Deleted Successfully"));

    // Test chapters
    let ch_res = server_with_delete
        .create_chapter(Parameters(CreateChapterArgs {
            book_id: 10,
            name: "New Chapter".to_string(),
            description: None,
            description_html: None,
            priority: None,
            tags: None,
            default_template_id: None,
        }))
        .await
        .expect("create_chapter failed");
    assert!(ch_res.contains("# Chapter Created Successfully"));
    assert!(ch_res.contains(&format!(
        "- **URL**: {}/books/advanced-systems/chapter/new-chapter",
        base_url
    )));

    let ch_up_res = server_with_delete
        .update_chapter(Parameters(UpdateChapterArgs {
            chapter_id: 20,
            book_id: None,
            name: Some("Updated Chapter".to_string()),
            description: None,
            description_html: None,
            priority: None,
            tags: None,
            default_template_id: None,
        }))
        .await
        .expect("update_chapter failed");
    assert!(ch_up_res.contains("# Chapter Updated Successfully"));
    assert!(ch_up_res.contains(&format!(
        "- **URL**: {}/books/advanced-systems/chapter/updated-chapter",
        base_url
    )));

    let ch_del_res = server_with_delete
        .delete_chapter(Parameters(DeleteChapterArgs {
            chapter_id: 20,
            confirm: true,
        }))
        .await
        .expect("delete_chapter failed");
    assert!(ch_del_res.contains("# Chapter Deleted Successfully"));

    // Test books
    let b_res = server_with_delete
        .create_book(Parameters(CreateBookArgs {
            name: "New Book".to_string(),
            description: None,
            description_html: None,
            tags: None,
            default_template_id: None,
            shelf_ids: None,
        }))
        .await
        .expect("create_book failed");
    assert!(b_res.contains("# Book Created Successfully"));
    assert!(b_res.contains(&format!("- **URL**: {}/books/new-book", base_url)));

    let b_up_res = server_with_delete
        .update_book(Parameters(UpdateBookArgs {
            book_id: 10,
            name: Some("Updated Book".to_string()),
            description: None,
            description_html: None,
            tags: None,
            default_template_id: None,
        }))
        .await
        .expect("update_book failed");
    assert!(b_up_res.contains("# Book Updated Successfully"));
    assert!(b_up_res.contains(&format!("- **URL**: {}/books/updated-book", base_url)));

    let b_del_res = server_with_delete
        .delete_book(Parameters(DeleteBookArgs {
            book_id: 10,
            confirm: true,
        }))
        .await
        .expect("delete_book failed");
    assert!(b_del_res.contains("# Book Deleted Successfully"));

    // Test shelves
    let s_res = server_with_delete
        .create_shelf(Parameters(CreateShelfArgs {
            name: "New Shelf".to_string(),
            description: None,
            description_html: None,
            books: Some(vec![10]),
            tags: None,
        }))
        .await
        .expect("create_shelf failed");
    assert!(s_res.contains("# Shelf Created Successfully"));
    assert!(s_res.contains(&format!("- **URL**: {}/shelves/new-shelf", base_url)));

    let s_up_res = server_with_delete
        .update_shelf(Parameters(UpdateShelfArgs {
            shelf_id: 5,
            name: Some("Updated Shelf".to_string()),
            description: None,
            description_html: None,
            books: None,
            tags: None,
        }))
        .await
        .expect("update_shelf failed");
    assert!(s_up_res.contains("# Shelf Updated Successfully"));
    assert!(s_up_res.contains(&format!("- **URL**: {}/shelves/updated-shelf", base_url)));

    let s_del_res = server_with_delete
        .delete_shelf(Parameters(DeleteShelfArgs {
            shelf_id: 5,
            confirm: true,
        }))
        .await
        .expect("delete_shelf failed");
    assert!(s_del_res.contains("# Shelf Deleted Successfully"));
}

#[tokio::test]
async fn test_main_binary_stdio_initialize() -> anyhow::Result<()> {
    // Build binary first if not built
    let (base_url, _handle) = spawn_mock_bookstack().await;

    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_mcp-bookstack"))
        .env("BOOKSTACK_URL", base_url)
        .env("BOOKSTACK_TOKEN_ID", "dummy_id")
        .env("BOOKSTACK_TOKEN_SECRET", "dummy_secret")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;

    let mut stdin = child.stdin.take().expect("Failed to open stdin");
    let mut stdout = tokio::io::BufReader::new(child.stdout.take().expect("Failed to open stdout"));

    // Send JSON-RPC initialize
    let init_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": "test-runner",
                "version": "1.0.0"
            }
        }
    });

    let init_line = format!("{}\n", init_req);
    stdin.write_all(init_line.as_bytes()).await?;
    stdin.flush().await?;

    use tokio::io::AsyncBufReadExt;
    let mut resp_line = String::new();
    stdout.read_line(&mut resp_line).await?;

    let init_resp: serde_json::Value = serde_json::from_str(&resp_line).unwrap_or_else(|e| {
        panic!(
            "Failed to parse initialize response: {}\nLine was: {}",
            e, resp_line
        )
    });

    assert_eq!(init_resp["id"], 1);
    assert!(init_resp["result"]["capabilities"]["tools"].is_object());

    // Send initialized notification
    let initialized_notif = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let notif_line = format!("{}\n", initialized_notif);
    stdin.write_all(notif_line.as_bytes()).await?;
    stdin.flush().await?;

    // Send tools/list request
    let list_tools_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    });
    let list_line = format!("{}\n", list_tools_req);
    stdin.write_all(list_line.as_bytes()).await?;
    stdin.flush().await?;

    let mut list_resp_line = String::new();
    stdout.read_line(&mut list_resp_line).await?;

    let list_resp: serde_json::Value = serde_json::from_str(&list_resp_line).unwrap_or_else(|e| {
        panic!(
            "Failed to parse tools/list response: {}\nLine was: {}",
            e, list_resp_line
        )
    });

    assert_eq!(list_resp["id"], 2);
    let tools = list_resp["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert_eq!(tools.len(), 24);

    let tool_names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert!(tool_names.contains(&"search_content"));
    assert!(tool_names.contains(&"read_page"));
    assert!(tool_names.contains(&"list_pages"));
    assert!(tool_names.contains(&"create_page"));
    assert!(tool_names.contains(&"update_page"));
    assert!(tool_names.contains(&"delete_page"));
    assert!(tool_names.contains(&"list_books"));
    assert!(tool_names.contains(&"get_book_details"));
    assert!(tool_names.contains(&"create_book"));
    assert!(tool_names.contains(&"update_book"));
    assert!(tool_names.contains(&"delete_book"));
    assert!(tool_names.contains(&"list_shelves"));
    assert!(tool_names.contains(&"get_shelf_details"));
    assert!(tool_names.contains(&"add_books_to_shelf"));
    assert!(tool_names.contains(&"remove_books_from_shelf"));
    assert!(tool_names.contains(&"create_shelf"));
    assert!(tool_names.contains(&"update_shelf"));
    assert!(tool_names.contains(&"delete_shelf"));
    assert!(tool_names.contains(&"list_chapters"));
    assert!(tool_names.contains(&"read_chapter"));
    assert!(tool_names.contains(&"create_chapter"));
    assert!(tool_names.contains(&"update_chapter"));
    assert!(tool_names.contains(&"delete_chapter"));
    assert!(tool_names.contains(&"get_recent_activity"));

    // Send tools/call request for read_page
    let call_tool_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "read_page",
            "arguments": {
                "page_id": 42
            }
        }
    });
    let call_line = format!("{}\n", call_tool_req);
    stdin.write_all(call_line.as_bytes()).await?;
    stdin.flush().await?;

    let mut call_resp_line = String::new();
    stdout.read_line(&mut call_resp_line).await?;

    let call_resp: serde_json::Value = serde_json::from_str(&call_resp_line).unwrap_or_else(|e| {
        panic!(
            "Failed to parse tools/call response: {}\nLine was: {}",
            e, call_resp_line
        )
    });

    assert_eq!(call_resp["id"], 3);
    let content = call_resp["result"]["content"]
        .as_array()
        .expect("content array");
    assert!(!content.is_empty());
    let text = content[0]["text"].as_str().expect("text content");
    assert!(text.contains("# Rust Guide"));
    assert!(text.contains("Welcome to BookStack documentation written in Rust."));

    // Close stdin and terminate child
    drop(stdin);
    let _ = child.kill().await;

    Ok(())
}

#[tokio::test]
async fn test_get_recent_activity_fallback_on_403() {
    use mcp_bookstack::server::GetRecentActivityArgs;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let base_url = format!("http://127.0.0.1:{}", port);

    tokio::spawn(async move {
        let mut buf = [0u8; 2048];

        // 1. /api/audit-log -> 403 Forbidden
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut buf).await.unwrap();
        let err_body = r#"{"error":{"code":403,"message":"Forbidden"}}"#;
        let resp = format!(
            "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            err_body.len(),
            err_body
        );
        socket.write_all(resp.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;

        // 2. Fallback to /api/pages?sort=-updated_at
        let (mut socket, _) = listener.accept().await.unwrap();
        let n = socket.read(&mut buf).await.unwrap();
        let req_str = String::from_utf8_lossy(&buf[..n]);
        assert!(req_str.contains("/api/pages"));
        assert!(req_str.contains("sort=-updated_at"));
        let pages_body = r#"{"data":[{"id":77,"name":"Fallback Page","slug":"fallback-page","updated_at":"2026-11-26T18:00:00Z","updated_by":2}],"total":1}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            pages_body.len(),
            pages_body
        );
        socket.write_all(resp.as_bytes()).await.unwrap();
        let _ = socket.shutdown().await;
    });

    let config = Config::new(base_url, "id", "secret").unwrap();
    let client = Arc::new(BookStackClient::new(&config));
    let server = BookStackServer::new(client);

    let res = server
        .get_recent_activity(Parameters(GetRecentActivityArgs {
            count: Some(5),
            activity_type: None,
        }))
        .await
        .expect("get_recent_activity fallback failed");

    assert!(res.contains("Recent Activity (Recently Updated Pages)"));
    assert!(res.contains("Fallback Page"));
    assert!(res.contains("Updated: 2026-11-26T18:00:00Z (by User #2)"));
}

async fn read_http_request(socket: &mut tokio::net::TcpStream) -> (String, String) {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let header_end = loop {
        let n = socket.read(&mut buf).await.unwrap_or(0);
        if n == 0 {
            return (String::new(), String::new());
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };

    let headers = String::from_utf8_lossy(&data[..header_end]).to_string();
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, val) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                val.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);

    while data.len() < header_end + content_length {
        let n = socket.read(&mut buf).await.unwrap_or(0);
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
    }

    let body = String::from_utf8_lossy(&data[header_end..data.len().min(header_end + content_length)])
        .to_string();
    let first_line = headers.lines().next().unwrap_or("").to_string();
    (first_line, body)
}

#[tokio::test]
async fn test_get_shelf_details_with_books_and_empty() {
    use mcp_bookstack::server::GetShelfDetailsArgs;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let (first_line, _) = read_http_request(&mut socket).await;
                let (status, body) = if first_line.starts_with("GET /api/shelves/5 ") {
                    (
                        "200 OK",
                        r#"{"id":5,"name":"Engineering Shelf","slug":"engineering-shelf","description":"Core engineering docs","created_at":"2026-10-15T09:00:00Z","updated_at":"2026-11-24T11:00:00Z","tags":[{"name":"team","value":"platform"},{"name":"internal","value":""}],"books":[{"id":10,"name":"Systems Book","slug":"systems-book"},{"id":20,"name":"API Book","slug":"api-book"}]}"#,
                    )
                } else if first_line.starts_with("GET /api/shelves/6 ") {
                    (
                        "200 OK",
                        r#"{"id":6,"name":"Empty Shelf","slug":"empty-shelf","description":"Nothing here yet","tags":[],"books":[]}"#,
                    )
                } else {
                    ("404 Not Found", r#"{"error":{"code":404,"message":"Not Found"}}"#)
                };
                let resp = format!(
                    "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status,
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let config = Config::new(&base_url, "id", "secret").unwrap();
    let server = BookStackServer::new(Arc::new(BookStackClient::new(&config)));

    let res = server
        .get_shelf_details(Parameters(GetShelfDetailsArgs { shelf_id: 5 }))
        .await
        .expect("get_shelf_details(5) failed");
    assert!(res.contains("# Shelf: Engineering Shelf (ID: 5)"));
    assert!(res.contains("- **Slug**: `engineering-shelf`"));
    assert!(res.contains(&format!("- **URL**: {}/shelves/engineering-shelf", base_url)));
    assert!(res.contains("- **Description**: Core engineering docs"));
    assert!(res.contains("- **Tags**: team=platform, internal"));
    assert!(res.contains(&format!(
        "- **Systems Book** (ID: 10, Slug: `systems-book`, URL: {}/books/systems-book)",
        base_url
    )));
    assert!(res.contains(&format!(
        "- **API Book** (ID: 20, Slug: `api-book`, URL: {}/books/api-book)",
        base_url
    )));

    let empty_res = server
        .get_shelf_details(Parameters(GetShelfDetailsArgs { shelf_id: 6 }))
        .await
        .expect("get_shelf_details(6) failed");
    assert!(empty_res.contains("# Shelf: Empty Shelf (ID: 6)"));
    assert!(empty_res.contains(&format!("- **URL**: {}/shelves/empty-shelf", base_url)));
    assert!(empty_res.contains("No books assigned to this shelf."));
}

#[tokio::test]
async fn test_add_and_remove_books_from_shelf() {
    use mcp_bookstack::server::{AddBooksToShelfArgs, RemoveBooksFromShelfArgs};
    use tokio::sync::Mutex;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let shelf_books = Arc::new(Mutex::new(vec![10u64, 20u64]));
    let put_payloads = Arc::new(Mutex::new(Vec::<Vec<u64>>::new()));

    let books_state = shelf_books.clone();
    let puts_state = put_payloads.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let books_state = books_state.clone();
            let puts_state = puts_state.clone();
            tokio::spawn(async move {
                let (first_line, body) = read_http_request(&mut socket).await;
                let (status, resp_body) = if first_line.starts_with("GET /api/shelves/5 ") {
                    let ids = books_state.lock().await.clone();
                    let books_json: Vec<serde_json::Value> = ids
                        .iter()
                        .map(|id| {
                            serde_json::json!({
                                "id": id,
                                "name": format!("Book {}", id),
                                "slug": format!("book-{}", id)
                            })
                        })
                        .collect();
                    (
                        "200 OK",
                        serde_json::json!({
                            "id": 5,
                            "name": "Engineering Shelf",
                            "slug": "engineering-shelf",
                            "books": books_json
                        })
                        .to_string(),
                    )
                } else if first_line.starts_with("PUT /api/shelves/5 ") {
                    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
                    let ids: Vec<u64> = parsed["books"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_u64().unwrap())
                        .collect();
                    puts_state.lock().await.push(ids.clone());
                    *books_state.lock().await = ids.clone();
                    let books_json: Vec<serde_json::Value> = ids
                        .iter()
                        .map(|id| {
                            serde_json::json!({
                                "id": id,
                                "name": format!("Book {}", id),
                                "slug": format!("book-{}", id)
                            })
                        })
                        .collect();
                    (
                        "200 OK",
                        serde_json::json!({
                            "id": 5,
                            "name": "Engineering Shelf",
                            "slug": "engineering-shelf",
                            "books": books_json
                        })
                        .to_string(),
                    )
                } else {
                    ("404 Not Found", r#"{"error":{"code":404,"message":"Not Found"}}"#.to_string())
                };

                let resp = format!(
                    "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status,
                    resp_body.len(),
                    resp_body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let config = Config::new(&base_url, "id", "secret").unwrap();
    let server = BookStackServer::new(Arc::new(BookStackClient::new(&config)));

    // Reject empty book_ids with invalid_params
    let add_err = server
        .add_books_to_shelf(Parameters(AddBooksToShelfArgs {
            shelf_id: 5,
            book_ids: vec![],
        }))
        .await
        .unwrap_err();
    assert_eq!(add_err.code, rmcp::model::ErrorCode::INVALID_PARAMS);

    let remove_err = server
        .remove_books_from_shelf(Parameters(RemoveBooksFromShelfArgs {
            shelf_id: 5,
            book_ids: vec![],
        }))
        .await
        .unwrap_err();
    assert_eq!(remove_err.code, rmcp::model::ErrorCode::INVALID_PARAMS);

    // Add books preserves existing [10, 20] and appends 30 (deduping 20)
    let add_res = server
        .add_books_to_shelf(Parameters(AddBooksToShelfArgs {
            shelf_id: 5,
            book_ids: vec![20, 30],
        }))
        .await
        .expect("add_books_to_shelf failed");
    assert!(add_res.contains("# Books Added to Shelf"));
    assert!(add_res.contains(&format!("- **URL**: {}/shelves/engineering-shelf", base_url)));
    assert!(add_res.contains("- **Books on Shelf**: 3"));
    assert!(add_res.contains("Book 10"));
    assert!(add_res.contains("Book 20"));
    assert!(add_res.contains("Book 30"));

    // Remove only 20 while preserving 10 and 30
    let remove_res = server
        .remove_books_from_shelf(Parameters(RemoveBooksFromShelfArgs {
            shelf_id: 5,
            book_ids: vec![20],
        }))
        .await
        .expect("remove_books_from_shelf failed");
    assert!(remove_res.contains("# Books Removed from Shelf"));
    assert!(remove_res.contains("- **Books on Shelf**: 2"));
    assert!(remove_res.contains("Book 10"));
    assert!(!remove_res.contains("Book 20"));
    assert!(remove_res.contains("Book 30"));

    let puts = put_payloads.lock().await;
    assert_eq!(puts.len(), 2);
    assert_eq!(puts[0], vec![10, 20, 30]);
    assert_eq!(puts[1], vec![10, 30]);
}

#[tokio::test]
async fn test_create_book_with_shelf_ids_success_and_partial_failure() {
    use mcp_bookstack::server::CreateBookArgs;
    use tokio::sync::Mutex;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let shelf5_put = Arc::new(Mutex::new(Vec::<u64>::new()));
    let shelf5_put_state = shelf5_put.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let shelf5_put_state = shelf5_put_state.clone();
            tokio::spawn(async move {
                let (first_line, body) = read_http_request(&mut socket).await;
                let (status, resp_body) = if first_line.starts_with("POST /api/books ") {
                    (
                        "200 OK",
                        r#"{"id":100,"name":"Runbooks","slug":"runbooks"}"#.to_string(),
                    )
                } else if first_line.starts_with("GET /api/shelves/5 ") {
                    (
                        "200 OK",
                        r#"{"id":5,"name":"Ops Shelf","slug":"ops-shelf","books":[{"id":1,"name":"Existing","slug":"existing"}]}"#.to_string(),
                    )
                } else if first_line.starts_with("PUT /api/shelves/5 ") {
                    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
                    let ids: Vec<u64> = parsed["books"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_u64().unwrap())
                        .collect();
                    *shelf5_put_state.lock().await = ids;
                    (
                        "200 OK",
                        r#"{"id":5,"name":"Ops Shelf","slug":"ops-shelf","books":[{"id":1,"name":"Existing","slug":"existing"},{"id":100,"name":"Runbooks","slug":"runbooks"}]}"#.to_string(),
                    )
                } else if first_line.starts_with("GET /api/shelves/7 ") {
                    (
                        "200 OK",
                        r#"{"id":7,"name":"SRE Shelf","slug":"sre-shelf","books":[]}"#.to_string(),
                    )
                } else if first_line.starts_with("PUT /api/shelves/7 ") {
                    (
                        "200 OK",
                        r#"{"id":7,"name":"SRE Shelf","slug":"sre-shelf","books":[{"id":100,"name":"Runbooks","slug":"runbooks"}]}"#.to_string(),
                    )
                } else if first_line.starts_with("GET /api/shelves/99 ") {
                    (
                        "404 Not Found",
                        r#"{"error":{"code":404,"message":"Shelf not found"}}"#.to_string(),
                    )
                } else {
                    (
                        "403 Forbidden",
                        r#"{"error":{"code":403,"message":"Forbidden"}}"#.to_string(),
                    )
                };

                let resp = format!(
                    "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status,
                    resp_body.len(),
                    resp_body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let config = Config::new(&base_url, "id", "secret").unwrap();
    let server = BookStackServer::new(Arc::new(BookStackClient::new(&config)));

    // 1. Success linking to multiple shelves (with duplicate shelf_id deduplicated)
    let ok_res = server
        .create_book(Parameters(CreateBookArgs {
            name: "Runbooks".to_string(),
            description: None,
            description_html: None,
            tags: None,
            default_template_id: None,
            shelf_ids: Some(vec![5, 5, 7]),
        }))
        .await
        .expect("create_book with shelf_ids failed");
    assert!(ok_res.contains("# Book Created Successfully"));
    assert!(ok_res.contains(&format!("- **URL**: {}/books/runbooks", base_url)));
    assert!(ok_res.contains("## Shelf Links"));
    assert!(ok_res.contains("- **Linked**: Ops Shelf (ID: 5), SRE Shelf (ID: 7)"));
    assert!(!ok_res.contains("Warnings / Failed"));
    assert_eq!(*shelf5_put.lock().await, vec![1, 100]);

    // 2. Partial failure: shelf 5 succeeds, shelf 99 returns 404
    let partial_res = server
        .create_book(Parameters(CreateBookArgs {
            name: "Runbooks".to_string(),
            description: None,
            description_html: None,
            tags: None,
            default_template_id: None,
            shelf_ids: Some(vec![5, 99]),
        }))
        .await
        .expect("create_book with partial shelf failure should still return Ok");
    assert!(partial_res.contains("# Book Created Successfully"));
    assert!(partial_res.contains("**ID**: 100"));
    assert!(partial_res.contains(&format!("- **URL**: {}/books/runbooks", base_url)));
    assert!(partial_res.contains("## Shelf Links"));
    assert!(partial_res.contains("- **Linked**: Ops Shelf (ID: 5)"));
    assert!(partial_res.contains("- **Warnings / Failed**:"));
    assert!(partial_res.contains("Shelf ID 99:"));
}

#[tokio::test]
async fn test_pagination_headers_with_explicit_page_and_count() {
    use mcp_bookstack::server::{ListBooksArgs, ListChaptersArgs, ListPagesArgs, ListShelvesArgs};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let (first_line, _) = read_http_request(&mut socket).await;
                let body = if first_line.contains("/api/books") {
                    r#"{"data":[{"id":1,"name":"B1","slug":"b1"}],"total":42}"#
                } else if first_line.contains("/api/shelves") {
                    r#"{"data":[{"id":2,"name":"S1","slug":"s1"}],"total":42}"#
                } else if first_line.contains("/api/chapters") {
                    r#"{"data":[{"id":3,"book_id":1,"name":"C1","slug":"c1"}],"total":42}"#
                } else if first_line.contains("/api/pages") {
                    r#"{"data":[{"id":4,"name":"P1","slug":"p1"}],"total":42}"#
                } else {
                    r#"{"data":[],"total":0}"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let config = Config::new(&base_url, "id", "secret").unwrap();
    let server = BookStackServer::new(Arc::new(BookStackClient::new(&config)));

    let books = server
        .list_books(Parameters(ListBooksArgs {
            page: Some(2),
            count: Some(10),
        }))
        .await
        .unwrap();
    assert!(books.contains("*Showing 1 of 42 total (page 2, count 10)*"));

    let shelves = server
        .list_shelves(Parameters(ListShelvesArgs {
            page: Some(2),
            count: Some(10),
        }))
        .await
        .unwrap();
    assert!(shelves.contains("*Showing 1 of 42 total (page 2, count 10)*"));

    let chapters = server
        .list_chapters(Parameters(ListChaptersArgs {
            book_id: None,
            page: Some(2),
            count: Some(10),
        }))
        .await
        .unwrap();
    assert!(chapters.contains("*Showing 1 of 42 total (page 2, count 10)*"));

    let pages = server
        .list_pages(Parameters(ListPagesArgs {
            page: Some(2),
            count: Some(10),
            ..Default::default()
        }))
        .await
        .unwrap();
    assert!(pages.contains("*Showing 1 of 42 total (page 2, count 10)*"));
}
