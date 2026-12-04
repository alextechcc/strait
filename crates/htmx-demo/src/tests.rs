//! The demo, asked as a browser asks it.

use super::*;
use axum::body::Body;
use axum::http::Request;
use graph_html::patch::{Dom, Step};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn send(server: &Server, method: &str, path: &str, body: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = router(server.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

/// A text written for a form (`application/x-www-form-urlencoded`).
fn form_text(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The path of the board's element `steps` (from the document: `html`, its `body`, `main`,
/// then the board, known by its `id`).
fn on_board(steps: &[Step]) -> Vec<Step> {
    let mut at = vec![Step::Place(0), Step::Place(1), Step::Place(0), Step::Key("board".into())];
    at.extend(steps.iter().cloned());
    at
}

/// The path of the `n`-th button of item `k` (0 done, 1 up, 2 delete): a button takes its own
/// clicks, so it is known by its address (`data-at`), as the page script reports it.
fn item(k: u32, button: u32) -> Vec<Step> {
    let name = ["toggle", "up", "remove"][button as usize];
    on_board(&[Step::Key("items".into()), Step::Key(k.to_string()), Step::Key(format!("board.items.{k}.{name}"))])
}

/// An event, as `graph-patch.js` posts it.
async fn event(server: &Server, at: &[Step], name: &str, value: Option<&str>) -> (StatusCode, String) {
    let path: Vec<String> = at.iter().map(|s| s.to_string()).collect();
    let mut body = format!("at={}&name={name}", form_text(&format!("[{}]", path.join(","))));
    if let Some(v) = value {
        body.push_str(&format!("&value={}", form_text(v)));
    }
    send(server, "POST", "/event", &body).await
}

/// The next thing every browser is sent.
fn next(changes: &mut broadcast::Receiver<String>) -> String {
    changes.try_recv().expect("a change was sent")
}

async fn page(server: &Server) -> String {
    send(server, "GET", "/", "").await.1
}

const TOGGLE: u32 = 0;
const UP: u32 = 1;
const DELETE: u32 = 2;

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "slow: the full tier"]
    async fn the_page_is_the_programs_and_loads_only_vendored_files() {
        let server = Server::new();
        let (status, page) = send(&server, "GET", "/", "").await;
        assert_eq!(status, StatusCode::OK);
        assert!(page.starts_with("<!doctype html><html data-theme=\"light\" lang=\"en\">"), "{page}");
        // daisyUI components, written by the program
        assert!(page.contains("<div class=\"stats shadow w-full\" id=\"summary\">"), "{page}");
        assert!(page.contains("<div class=\"stat-value\">3 of 3</div>"), "{page}");
        // written with its keys (`data-key`), so that the commands sent later find each row
        assert!(page.contains("<li data-key=\"2\" class=\"list-row items-center\" data-at=\"board.items.2\">"), "{page}");
        // an element that takes events is written with its address; no handler is written
        assert!(page.contains("<button class=\"btn btn-sm btn-ghost\" data-at=\"board.items.2.toggle\" title=\"Done or not\">"), "{page}");
        assert!(page.contains("<form data-key=\"add\" class=\"join w-full\" data-at=\"board.adder\">"), "{page}");
        assert!(!page.contains("onclick") && !page.contains("onsubmit"), "{page}");
        assert!(!page.contains("Toggle") && !page.contains("which"), "{page}");
        // nothing from anywhere else, and every file it names is served
        assert!(!page.contains("http://") && !page.contains("https://"), "{page}");
        for name in ["daisyui.css", "tailwind-browser.js", "htmx.min.js", "idiomorph-ext.min.js", "graph-patch.js"] {
            assert!(page.contains(&format!("/assets/{name}")), "{name}");
            assert_eq!(send(&server, "GET", &format!("/assets/{name}"), "").await.0, StatusCode::OK, "{name}");
        }
        assert_eq!(send(&server, "GET", "/assets/nope.js", "").await.0, StatusCode::NOT_FOUND);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "slow: the full tier"]
    async fn adding_trims_and_refuses_nothing_typed() {
        let server = Server::new();
        let mut changes = server.changes.subscribe();
        let add = on_board(&[Step::Key("add".into())]);
        assert_eq!(event(&server, &add, "submit", Some("  ")).await.0, StatusCode::NO_CONTENT);
        assert!(changes.try_recv().is_err(), "nothing changed, nothing sent");
        event(&server, &add, "submit", Some(" Buy <milk> ")).await;
        let sent = next(&mut changes);
        assert!(sent.contains("\"text\":\"4 of 4\""), "{sent}");
        // one row put in, by its key, its text escaped by the program where it is written
        assert_eq!(sent.matches("\"command\":\"Insertion\"").count(), 1, "{sent}");
        assert!(sent.contains("data-key=\\\"3\\\""), "{sent}");
        let page = page(&server).await;
        assert!(page.contains("<span class=\"list-col-grow\">Buy &lt;milk&gt;</span>"), "{page}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "slow: the full tier"]
    async fn moving_an_item_moves_its_row_and_not_the_summary() {
        let server = Server::new();
        let mut changes = server.changes.subscribe();
        event(&server, &item(2, UP), "click", None).await;
        let sent = next(&mut changes);
        // the row is moved, not written again, so a note typed into it stays
        assert!(sent.contains("\"command\":\"Move\""), "{sent}");
        assert!(!sent.contains("\"command\":\"TextChange\""), "{sent}");
        let page = page(&server).await;
        assert!(page.find("<li data-key=\"2\"").unwrap() < page.find("<li data-key=\"1\"").unwrap());
        // the first cannot go further up: nothing changes, nothing is sent
        event(&server, &item(0, UP), "click", None).await;
        assert!(changes.try_recv().is_err());
        // no such element: nothing is handed in
        assert_eq!(event(&server, &item(99, UP), "click", None).await.0, StatusCode::NOT_FOUND);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "slow: the full tier"]
    async fn deleting_sends_the_new_numbers() {
        let server = Server::new();
        let mut changes = server.changes.subscribe();
        event(&server, &item(0, DELETE), "click", None).await;
        let sent = next(&mut changes);
        assert!(sent.contains("\"text\":\"2 of 2\"") && sent.contains("\"command\":\"Removal\""), "{sent}");
        assert!(!page(&server).await.contains("<li data-key=\"0\""));
    }

    /// The commands sent, carried out on the page as a browser has it, give the page as the
    /// server has it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "slow: the full tier"]
    async fn the_commands_bring_a_browser_up_to_date() {
        let server = Server::new();
        let before = graph_html::patch::parse(&page(&server).await);
        let mut shown = Dom::page(before.as_slice());
        let add = on_board(&[Step::Key("add".into())]);
        for (at, name, value) in [(item(1, TOGGLE), "click", None), (add, "submit", Some("one more")), (item(3, UP), "click", None), (item(0, DELETE), "click", None)] {
            let e = BrowserEvent { at, name: name.to_string(), value: value.map(String::from), time_ms: None };
            let changes = server.with_program(move |p| p.run.interact("page", &e).map(|(_, out)| p.carry_out(out))).await.unwrap();
            shown.apply(&changes);
        }
        let now = graph_html::patch::parse(&page(&server).await);
        assert_eq!(shown.settled(), Dom::page(now.as_slice()).settled());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "slow: the full tier"]
    async fn watching_is_handed_in_by_rust_and_the_list_keeps_its_items() {
        let server = Server::new();
        event(&server, &item(2, TOGGLE), "click", None).await;
        let mut changes = server.changes.subscribe();
        server.watching(1).await;
        let sent = next(&mut changes);
        assert_eq!(sent.matches("\"command\":").count(), 1, "{sent}");
        assert!(sent.contains("\"text\":\"1\""), "{sent}");
        let page = page(&server).await;
        assert!(page.contains("<div class=\"stat-value\">2 of 3</div>"), "{page}");
        server.watching(-1).await;
        assert!(next(&mut changes).contains("\"text\":\"0\""));
        // a browser that connects is given the board as it is
        let snapshot = server.with_program(|p| p.run.page_html("{ inner: shown_board }")).await.unwrap();
        assert!(snapshot.starts_with("<div class=\"flex flex-col gap-4\" id=\"board\">"), "{snapshot}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "slow: the full tier"]
    async fn ticking_an_item_sends_the_texts_and_the_class_that_changed() {
        let server = Server::new();
        let mut changes = server.changes.subscribe();
        let (status, body) = event(&server, &item(2, TOGGLE), "click", None).await;
        assert_eq!((status, body.as_str()), (StatusCode::NO_CONTENT, ""));
        let sent = next(&mut changes);
        assert!(sent.starts_with("[{\"target\":\"\",\"changes\":["), "{sent}");
        // the two numbers, the box and the line through the words: nothing written again
        assert!(sent.contains("\"text\":\"2 of 3\"") && sent.contains("\"text\":\"1\""), "{sent}");
        assert!(sent.contains("\"text\":\"☑\""), "{sent}");
        assert!(sent.contains("line-through"), "{sent}");
        assert!(!sent.contains("\"command\":\"Insertion\"") && !sent.contains("\"command\":\"Removal\""), "{sent}");
    }
}
