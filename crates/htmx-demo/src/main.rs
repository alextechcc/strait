//! A to-do list shared by everyone who has it open.
//!
//! The page is a program in the graph language (`board.graph`): HTML elements and daisyUI
//! components written as structs, and a list that keeps its items with the `Reducer`
//! contract: each button holds a message, and the program's `update` says what a message does.
//! This file is the web server around it, and it has three jobs:
//!
//! 1. hold the page in a `graph_html::App`, which keeps the list's model;
//! 2. hand each event a browser sends (`/event`) to the app;
//! 3. send every open browser the commands that change its page, and no more.
//!
//! Run it with `cargo run -p htmx-demo` and open <http://127.0.0.1:8123> in two windows.

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Form, Router};
use graph_html::app::{App, AppError, AppThread, Event};
use graph_html::patch::{Message, MessagesJson};
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

// ---------------------------------------------------------------- the state

/// Everything the server remembers: the app (on a thread of its own, since the page is worked
/// out by the language's evaluator, which is not `Send`), and where changes go.
#[derive(Clone)]
struct Server {
    app: AppThread,
    /// What changed on the page, as JSON, to every open browser.
    changes: broadcast::Sender<String>,
    /// The browsers listening now.
    watching: Arc<AtomicI32>,
}

/// The program, mounted at its `page`, with nobody watching yet.
fn mount() -> Result<App, AppError> {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/board.graph");
    let source = std::fs::read_to_string(&file).map_err(|e| AppError::Program(e.to_string()))?;
    App::with_inputs(&source, file.parent().map(PathBuf::from), "page", &[("watching", "0")])
}

impl Server {
    fn new() -> Server {
        let app = AppThread::spawn(mount).unwrap_or_else(|e| panic!("{e}"));
        Server { app, changes: broadcast::channel(64).0, watching: Arc::new(AtomicI32::new(0)) }
    }

    /// Runs `f` on the app, off the async threads.
    async fn with_app<T: Send + 'static>(&self, f: impl FnOnce(&mut App) -> T + Send + 'static) -> T {
        let app = self.app.clone();
        tokio::task::spawn_blocking(move || app.call(f)).await.expect("the app answers")
    }

    /// Tells every browser what changed: the commands, from the document (the place the
    /// page, its `html` element, is shown in: the target `""`).
    fn publish(&self, changes: Vec<graph_html::patch::Command>) {
        if !changes.is_empty() {
            // (no browser listening is not an error)
            let _ = self.changes.send(MessagesJson(&[Message { target: String::new(), change: graph_html::patch::Change::Commands(changes) }]).to_string());
        }
    }

    /// How many browsers are watching, given to the page.
    async fn watching(&self, by: i32) {
        let watching = self.watching.clone();
        let changes = self
            .with_app(move |app| {
                // counted on the app's thread, so the counts arrive in order
                let now = watching.fetch_add(by, Ordering::SeqCst) + by;
                app.give("watching", &now.to_string())
            })
            .await;
        match changes {
            Ok(changes) => self.publish(changes),
            Err(e) => eprintln!("{e}"),
        }
    }
}

// ---------------------------------------------------------------- the routes

fn router(server: Server) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/event", post(event))
        .route("/changes", get(changes))
        .route("/assets/:name", get(asset))
        .with_state(server)
}

/// The whole page, as the program draws it with the model as it is.
async fn page(State(server): State<Server>) -> Html<String> {
    // written with its keys, so that the commands sent later find them
    Html(format!("<!doctype html>{}", server.with_app(|app| graph_html::patch::ForBrowser(app.nodes()).to_string()).await))
}

/// A click, a form sent, a box typed into: `graph-patch.js` posts the element's address,
/// the event's name and the text it sends. Nothing is answered but whether it was taken: the
/// change reaches this browser the way it reaches every other one, over `/changes`.
async fn event(State(server): State<Server>, Form(event): Form<Event>) -> (StatusCode, String) {
    match server.with_app(move |app| app.handle(&event)).await {
        Ok(changes) => {
            server.publish(changes);
            (StatusCode::NO_CONTENT, String::new())
        }
        Err(e @ (AppError::NoTarget(_) | AppError::NoHandler { .. })) => (StatusCode::NOT_FOUND, e.to_string()),
        Err(e) => (StatusCode::UNPROCESSABLE_ENTITY, e.to_string()),
    }
}

/// The changes of the page, as server-sent events named `graph-patch`: first the list as it
/// is, then each change as it happens. `graph-patch.js` (loaded by the page) applies them.
async fn changes(State(server): State<Server>) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    // listening starts before the snapshot, so no change falls between the two
    let later = server.changes.subscribe();
    server.watching(1).await;
    let snapshot = server.with_app(|app| app.html_of("board")).await.unwrap_or_default();
    let snapshot = MessagesJson(&[Message::html("#board", snapshot)]).to_string();
    let watcher = Watcher(server.clone());
    let event = |json: String| Ok(SseEvent::default().event("graph-patch").data(json));
    let stream = tokio_stream::once(event(snapshot)).chain(BroadcastStream::new(later).filter_map(move |json| {
        let _held = &watcher; // counted for as long as the browser listens
        json.ok().map(event)
    }));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// One browser listening; when it goes away, the others are told.
struct Watcher(Server);

impl Drop for Watcher {
    fn drop(&mut self) {
        let server = self.0.clone();
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move { server.watching(-1).await });
        }
    }
}

/// The styles and scripts the page loads, from the copies kept with graph-html: nothing is
/// fetched from a CDN.
async fn asset(Path(name): Path<String>) -> impl IntoResponse {
    match graph_html::assets::get(&name) {
        Some(a) => ([(header::CONTENT_TYPE, a.content_type), (header::CACHE_CONTROL, "public, max-age=3600")], a.bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8123".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("To do: http://{}", listener.local_addr()?);
    axum::serve(listener, router(Server::new())).await
}

#[cfg(test)]
mod tests;
