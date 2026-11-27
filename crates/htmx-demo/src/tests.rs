//! The demo, asked as a browser asks it.

use super::*;
use axum::body::Body;
use axum::http::Request;
use graph_html::patch::{Command, Dom};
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

/// An event, as `graph-patch.js` posts it.
async fn event(server: &Server, target: &str, name: &str, value: Option<&str>) -> (StatusCode, String) {
    let mut body = format!("target={}&name={name}", target.replace('/', "%2F"));
    if let Some(v) = value {
        body.push_str(&format!("&value={}", v.replace(' ', "+").replace('<', "%3C").replace('>', "%3E")));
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_is_the_programs_and_loads_only_vendored_files() {
    let server = Server::new();
    let (status, page) = send(&server, "GET", "/", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.starts_with("<!doctype html><html data-theme=\"light\" lang=\"en\">"), "{page}");
    // daisyUI components, written by the program
    assert!(page.contains("<div class=\"stats shadow w-full\" id=\"summary\">"), "{page}");
    assert!(page.contains("<div class=\"stat-value\">1 of 3</div>"), "{page}");
    // written with its keys (`data-key`), so that the commands sent later find each row
    assert!(page.contains("<li data-key=\"3\" class=\"list-row items-center\" id=\"item-3\">"), "{page}");
    // a button holds a message; the page shows only where it is and what it listens to
    assert!(page.contains("data-graph-key=\"board/3/toggle\" data-graph-on=\"click\""), "{page}");
    assert!(page.contains("<form data-key=\"add\" class=\"join w-full\" data-graph-key=\"board/add\" data-graph-on=\"submit\">"), "{page}");
    assert!(!page.contains("onclick") && !page.contains("kind"), "{page}");
    // nothing from anywhere else, and every file it names is served
    assert!(!page.contains("http://") && !page.contains("https://"), "{page}");
    for name in ["daisyui.css", "tailwind-browser.js", "htmx.min.js", "idiomorph-ext.min.js", "graph-patch.js"] {
        assert!(page.contains(&format!("/assets/{name}")), "{name}");
        assert_eq!(send(&server, "GET", &format!("/assets/{name}"), "").await.0, StatusCode::OK, "{name}");
    }
    assert_eq!(send(&server, "GET", "/assets/nope.js", "").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ticking_an_item_sends_the_texts_and_the_class_that_changed() {
    let server = Server::new();
    let mut changes = server.changes.subscribe();
    let (status, body) = event(&server, "board/3/toggle", "click", None).await;
    assert_eq!((status, body.as_str()), (StatusCode::NO_CONTENT, ""));
    let sent = next(&mut changes);
    assert!(sent.starts_with("[{\"target\":\"\",\"changes\":["), "{sent}");
    // the two numbers, the box and the line through the words: four commands, nothing written again
    assert!(sent.contains("\"text\":\"0 of 3\"") && sent.contains("\"text\":\"3\""), "{sent}");
    assert!(sent.contains("\"text\":\"☑\""), "{sent}");
    assert!(sent.contains("line-through"), "{sent}");
    assert_eq!(sent.matches("\"command\":").count(), 4, "{sent}");
    assert!(!sent.contains("\"command\":\"Insert\"") && !sent.contains("\"command\":\"Remove\""), "{sent}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adding_trims_and_refuses_nothing_typed() {
    let server = Server::new();
    let mut changes = server.changes.subscribe();
    assert_eq!(event(&server, "board/add", "submit", Some("  ")).await.0, StatusCode::NO_CONTENT);
    assert!(changes.try_recv().is_err(), "nothing changed, nothing sent");
    event(&server, "board/add", "submit", Some(" Buy <milk> ")).await;
    let sent = next(&mut changes);
    assert!(sent.contains("\"text\":\"2 of 4\""), "{sent}");
    // one row put in, its text escaped by the program where it is written
    assert!(sent.contains("\"command\":\"Insert\""), "{sent}");
    let page = page(&server).await;
    assert!(page.contains("<span class=\"list-col-grow\">Buy &lt;milk&gt;</span>"), "{page}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn moving_an_item_moves_its_row_and_not_the_summary() {
    let server = Server::new();
    let mut changes = server.changes.subscribe();
    event(&server, "board/3/up", "click", None).await;
    let sent = next(&mut changes);
    // the row is moved, not written again, so a note typed into it stays
    assert!(sent.contains("\"command\":\"Move\""), "{sent}");
    assert!(!sent.contains("\"command\":\"SetText\""), "{sent}");
    let page = page(&server).await;
    assert!(page.find("id=\"item-3\"").unwrap() < page.find("id=\"item-2\"").unwrap());
    // the first cannot go further up: nothing changes, nothing is sent
    event(&server, "board/1/up", "click", None).await;
    assert!(changes.try_recv().is_err());
    // no such element
    assert_eq!(event(&server, "board/99/up", "click", None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deleting_sends_the_new_numbers() {
    let server = Server::new();
    let mut changes = server.changes.subscribe();
    event(&server, "board/1/delete", "click", None).await;
    let sent = next(&mut changes);
    assert!(sent.contains("\"text\":\"1 of 2\"") && sent.contains("\"command\":\"Remove\""), "{sent}");
    assert!(!page(&server).await.contains("item-1\""));
}

/// The commands sent, carried out on the page as a browser has it, give the page as the
/// server has it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_commands_bring_a_browser_up_to_date() {
    let server = Server::new();
    let before = server.with_app(|app| app.nodes().to_vec()).await;
    let mut shown = Dom::page(before.as_slice());
    let mut all: Vec<Command> = Vec::new();
    for (target, name, value) in [
        ("board/2/toggle", "click", None),
        ("board/add", "submit", Some("one more")),
        ("board/4/up", "click", None),
        ("board/1/delete", "click", None),
    ] {
        let target = target.to_string();
        let ops = server
            .with_app(move |app| app.handle(&Event::new(target, name, value.map(String::from))))
            .await
            .unwrap();
        all.extend(ops);
    }
    shown.apply(&all);
    let now = server.with_app(|app| app.nodes().to_vec()).await;
    assert_eq!(shown.settled(), Dom::page(now.as_slice()).settled());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn watching_is_given_by_rust_and_the_list_keeps_its_model() {
    let server = Server::new();
    event(&server, "board/3/toggle", "click", None).await;
    let mut changes = server.changes.subscribe();
    server.watching(1).await;
    let sent = next(&mut changes);
    assert_eq!(sent.matches("\"command\":").count(), 1, "{sent}");
    assert!(sent.contains("\"text\":\"1\""), "{sent}");
    let page = page(&server).await;
    assert!(page.contains("<div class=\"stat-value\">0 of 3</div>"), "{page}");
    server.watching(-1).await;
    assert!(next(&mut changes).contains("\"text\":\"0\""));
    // a browser that connects is given the list as it is
    let snapshot = server.with_app(|app| app.html_of("board")).await.unwrap();
    assert!(snapshot.starts_with("<div class=\"flex flex-col gap-4\" id=\"board\">"), "{snapshot}");
}

