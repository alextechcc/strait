//! The demo, asked as a browser asks it.

use super::*;
use axum::body::Body;
use axum::http::Request;
use graph_html::patch::{Change, Dom, Op};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn shared() -> Shared {
    Arc::new(Mutex::new(App::new()))
}

async fn send(app: &Shared, method: &str, path: &str, body: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = router(app.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

/// The next thing every browser is sent.
fn next(changes: &mut broadcast::Receiver<String>) -> String {
    changes.try_recv().expect("a change was sent")
}

#[tokio::test]
async fn the_page_is_the_programs_and_loads_only_vendored_files() {
    let app = shared();
    let (status, page) = send(&app, "GET", "/", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.starts_with("<!doctype html><html data-theme=\"light\" lang=\"en\">"), "{page}");
    // daisyUI components, written by the program
    assert!(page.contains("<div class=\"stats shadow w-full\" id=\"summary\">"), "{page}");
    assert!(page.contains("<div class=\"stat-value\">1 of 3</div>"), "{page}");
    assert!(page.contains("<li class=\"list-row items-center\" id=\"item-3\">"), "{page}");
    assert!(page.contains("hx-post=\"/items/3/toggle\" hx-swap=\"none\""), "{page}");
    assert!(page.contains("<form class=\"join w-full\" hx-on--after-request=\"this.reset()\" hx-post=\"/items\" hx-swap=\"none\">"), "{page}");
    // nothing from anywhere else, and every file it names is served
    assert!(!page.contains("http://") && !page.contains("https://"), "{page}");
    for name in ["daisyui.css", "tailwind-browser.js", "htmx.min.js", "idiomorph-ext.min.js", "graph-patch.js"] {
        assert!(page.contains(&format!("/assets/{name}")), "{name}");
        assert_eq!(send(&app, "GET", &format!("/assets/{name}"), "").await.0, StatusCode::OK, "{name}");
    }
    assert_eq!(send(&app, "GET", "/assets/nope.js", "").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn ticking_an_item_sends_one_text_of_the_summary_and_the_list() {
    let app = shared();
    let mut changes = app.lock().unwrap().changes.subscribe();
    let (status, body) = send(&app, "POST", "/items/3/toggle", "").await;
    assert_eq!((status, body.as_str()), (StatusCode::NO_CONTENT, ""));
    let sent = next(&mut changes);
    // the summary: two numbers changed, two `text` ops, each by its path from `#summary`
    assert!(
        sent.starts_with(
            "[{\"target\":\"#summary\",\"ops\":[{\"op\":\"text\",\"path\":[0,1,0],\"text\":\"0 of 3\"},\
             {\"op\":\"text\",\"path\":[1,1,0],\"text\":\"3\"}]},{\"target\":\"#items\",\"html\":"
        ),
        "{sent}"
    );
    assert!(sent.contains("line-through"), "{sent}");
}

#[tokio::test]
async fn adding_trims_and_refuses_nothing_typed() {
    let app = shared();
    let mut changes = app.lock().unwrap().changes.subscribe();
    assert_eq!(send(&app, "POST", "/items", "words=++").await.0, StatusCode::NO_CONTENT);
    assert!(changes.try_recv().is_err(), "nothing changed, nothing sent");
    send(&app, "POST", "/items", "words=+Buy+%3Cmilk%3E+").await;
    let sent = next(&mut changes);
    assert!(sent.contains("\"text\":\"2 of 4\""), "{sent}");
    // what was typed is escaped by the program, where it is written
    let page = send(&app, "GET", "/", "").await.1;
    assert!(page.contains("<span class=\"list-col-grow\">Buy &lt;milk&gt;</span>"), "{page}");
}

#[tokio::test]
async fn moving_an_item_changes_the_list_and_not_the_summary() {
    let app = shared();
    let mut changes = app.lock().unwrap().changes.subscribe();
    send(&app, "POST", "/items/3/up", "").await;
    let sent = next(&mut changes);
    // the numbers did not change, so the summary is not mentioned at all
    assert!(sent.starts_with("[{\"target\":\"#items\",\"html\":"), "{sent}");
    let order: Vec<_> = app.lock().unwrap().items.iter().map(|t| t.id.to_string()).collect();
    assert_eq!(order, ["1", "3", "2"]);
    // the first cannot go further up: nothing changes, nothing is sent
    send(&app, "POST", "/items/1/up", "").await;
    assert!(changes.try_recv().is_err());
    assert_eq!(send(&app, "POST", "/items/99/up", "").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn deleting_sends_the_new_numbers() {
    let app = shared();
    let mut changes = app.lock().unwrap().changes.subscribe();
    send(&app, "POST", "/items/1/delete", "").await;
    let sent = next(&mut changes);
    assert!(sent.contains("\"text\":\"1 of 2\"") && !sent.contains("item-1\\\""), "{sent}");
}

/// The ops sent for the summary, done to the summary as a browser has it, give the summary
/// as the server has it.
#[test]
fn the_ops_bring_a_browser_up_to_date() {
    let mut app = App::new();
    let mut shown = Dom::of(app.board.settled().summary_nodes().as_slice());
    let before = app.board.settled().summary_nodes().clone();
    app.items[2].done = true;
    app.watching = 2;
    app.publish();
    let now = app.board.settled().summary_nodes();
    let Change::Ops(ops) = Message::ops("#summary", before.as_slice(), now.as_slice()).change else { unreachable!() };
    assert_eq!(ops.len(), 3, "{ops:?}");
    assert!(ops.iter().all(|op| matches!(op, Op::Text { .. })), "{ops:?}");
    shown.apply(&ops);
    assert_eq!(shown, Dom::of(now.as_slice()));
}

#[test]
fn a_browser_that_connects_is_given_the_page_as_it_is() {
    let app = App::new();
    let snapshot = app.snapshot();
    assert!(snapshot.starts_with("[{\"target\":\"#summary\",\"html\":"), "{snapshot}");
    assert!(snapshot.contains("{\"target\":\"#items\",\"html\":"), "{snapshot}");
}
