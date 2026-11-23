//! A to-do list shared by everyone who has it open.
//!
//! The page is a program in the graph language (`board.graph`): HTML elements and daisyUI
//! components written as structs. This file is the web server around it, and it has three
//! jobs:
//!
//! 1. keep the state (the items) and give it to the program;
//! 2. turn requests into changes of the state (small axum handlers);
//! 3. after each change, send every open browser what changed on the page, and no more.
//!
//! Run it with `cargo run -p htmx-demo` and open <http://127.0.0.1:8123> in two windows.

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Form, Router};
use graph::graph_std::VecList;
use graph_html::patch::{Message, MessagesJson, Rendered};
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

// The page. `graph!` makes a Rust type `Board` that runs it: Rust gives `items` and
// `watching`, calls `settle`, and reads the parts of the page and whether each changed.
graph::graph! {
    include "src/board.graph";
}

// The program's nodes are the HTML library's, so graph-html can compare two lists of them.
graph_html::nodes!(Node, Attr);

// ---------------------------------------------------------------- the state

/// Everything the server remembers.
struct App {
    board: Board,
    items: Vec<Todo>,
    next_id: u32,
    watching: i32,
    /// What changed on the page, as JSON, to every open browser.
    changes: broadcast::Sender<String>,
}

type Shared = Arc<Mutex<App>>;

impl App {
    fn new() -> App {
        let items = vec![todo(1, "Write the page as structs", true), todo(2, "Serve it with axum", true), todo(3, "Open it in two windows", false)];
        let board = Board::new(BoardInputs { items: VecList::from(items.clone()), watching: 0 }).expect("no watchers yet");
        App { board, items, next_id: 4, watching: 0, changes: broadcast::channel(64).0 }
    }

    /// Gives the program the state as it is now, and tells every browser what that changed.
    ///
    /// `settle` works out only what reads what changed, and says which outputs did. The
    /// summary is three numbers in elements that never change, so its nodes before and after
    /// give exact ops (one `text` op for each number that moved). The list is as long as
    /// the items, so it is sent as HTML, and the browser morphs its list into it: a row
    /// that changed places is moved, because every row has an `id`.
    fn publish(&mut self) {
        let before = self.board.settled().summary_nodes().clone();
        self.board.set_items(VecList::from(self.items.clone()));
        self.board.set_watching(self.watching).expect("never below zero");
        let page = self.board.settle();
        let mut messages = Vec::new();
        if page.summary_nodes_changed() {
            messages.push(Message::ops("#summary", before.as_slice(), page.summary_nodes().as_slice()));
        }
        if page.list_changed() {
            messages.push(Message::html("#items", page.list()));
        }
        if !messages.is_empty() {
            // (no browser listening is not an error)
            let _ = self.changes.send(MessagesJson(&messages).to_string());
        }
    }

    /// The whole of both parts, for a browser that has just connected: whatever it missed
    /// between loading the page and listening, morphing into this brings it up to date.
    fn snapshot(&self) -> String {
        let page = self.board.settled();
        let summary = Rendered(page.summary_nodes().as_slice()).to_string();
        MessagesJson(&[Message::html("#summary", summary), Message::html("#items", page.list())]).to_string()
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|t| t.id == id)
    }
}

fn todo(id: u32, words: &str, done: bool) -> Todo {
    Todo { id: id.to_string().into(), words: words.to_string().into(), done }
}

// ---------------------------------------------------------------- the routes

fn router(app: Shared) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/items", post(add))
        .route("/items/:id/toggle", post(toggle))
        .route("/items/:id/up", post(move_up))
        .route("/items/:id/delete", post(delete))
        .route("/changes", get(changes))
        .route("/assets/:name", get(asset))
        .with_state(app)
}

/// The whole page, as the program wrote it.
async fn page(State(app): State<Shared>) -> Html<String> {
    Html(app.lock().unwrap().board.settled().page().to_owned())
}

#[derive(serde::Deserialize)]
struct NewItem {
    words: String,
}

/// htmx posts the form. Nothing is answered: the change reaches this browser the way it
/// reaches every other one, over `/changes`.
async fn add(State(app): State<Shared>, Form(new): Form<NewItem>) -> StatusCode {
    let mut app = app.lock().unwrap();
    let words = new.words.trim();
    if !words.is_empty() {
        let id = app.next_id;
        app.next_id += 1;
        app.items.push(todo(id, words, false));
        app.publish();
    }
    StatusCode::NO_CONTENT
}

async fn toggle(State(app): State<Shared>, Path(id): Path<String>) -> StatusCode {
    let mut app = app.lock().unwrap();
    let Some(i) = app.position(&id) else { return StatusCode::NOT_FOUND };
    app.items[i].done = !app.items[i].done;
    app.publish();
    StatusCode::NO_CONTENT
}

async fn move_up(State(app): State<Shared>, Path(id): Path<String>) -> StatusCode {
    let mut app = app.lock().unwrap();
    let Some(i) = app.position(&id) else { return StatusCode::NOT_FOUND };
    if i > 0 {
        app.items.swap(i - 1, i);
        app.publish();
    }
    StatusCode::NO_CONTENT
}

async fn delete(State(app): State<Shared>, Path(id): Path<String>) -> StatusCode {
    let mut app = app.lock().unwrap();
    let Some(i) = app.position(&id) else { return StatusCode::NOT_FOUND };
    app.items.remove(i);
    app.publish();
    StatusCode::NO_CONTENT
}

/// The changes of the page, as server-sent events named `graph-patch`: first the page as
/// it is, then each change as it happens. `graph-patch.js` (loaded by the page) applies them.
async fn changes(State(app): State<Shared>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let (snapshot, later, watcher) = {
        let mut state = app.lock().unwrap();
        state.watching += 1;
        state.publish();
        // listening starts under the lock, so no change falls between the snapshot and it
        (state.snapshot(), state.changes.subscribe(), Watcher(app.clone()))
    };
    let event = |json: String| Ok(Event::default().event("graph-patch").data(json));
    let stream = tokio_stream::once(event(snapshot)).chain(BroadcastStream::new(later).filter_map(move |json| {
        let _held = &watcher; // counted for as long as the browser listens
        json.ok().map(event)
    }));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// One browser listening; when it goes away, the others are told.
struct Watcher(Shared);

impl Drop for Watcher {
    fn drop(&mut self) {
        let mut app = self.0.lock().unwrap();
        app.watching -= 1;
        app.publish();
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
    axum::serve(listener, router(Arc::new(Mutex::new(App::new())))).await
}

#[cfg(test)]
mod tests;
