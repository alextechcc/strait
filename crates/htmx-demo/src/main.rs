//! A to-do list shared by everyone who has it open.
//!
//! The page is a program in the graph language (`board.graph`) that runs on events: HTML
//! elements and daisyUI components written as structs, items that are things of their own,
//! and a board whose order is a rule over the topic `moves`, read at it. This file is the web server around it, the host,
//! and it has three jobs:
//!
//! 1. run the program on events (`graph_html::run::Running`, on a thread of its own);
//! 2. hand it each event a browser reports (`/event`: the element's path, the event's name and
//!    its value), and the number of browsers watching (`Watching`, into the topic `watching`);
//! 3. send every open browser the commands the page sends `browser`, and no more.
//!
//! Run it with `cargo run -p htmx-demo` and open <http://127.0.0.1:8123> in two windows.

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Form, Router};
use graph_html::patch::{Change, Command, Message, MessagesJson};
use graph_html::run::{BrowserEvent, OnThread, Out, Running};
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

// ---------------------------------------------------------------- the state

/// Everything the server remembers: the program (on a thread of its own, since it runs on
/// the language's evaluator, which is not `Send`), and where changes go.
#[derive(Clone)]
struct Server {
    run: OnThread<Running>,
    /// What changed on the page, as JSON, to every open browser.
    changes: broadcast::Sender<String>,
    /// The browsers listening now.
    watching: Arc<AtomicI32>,
}

/// The program, started (what it sends at the start, the first page, is for no browser yet:
/// a browser is sent the page as it is when it asks for it).
fn start() -> Result<Running, String> {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/board.graph");
    Running::from_file(file).map(|(run, _first)| run)
}

/// One event as `graph-patch.js` posts it: the element's path (JSON), the event's name and
/// what the element sends.
#[derive(serde::Deserialize)]
struct Posted {
    at: String,
    name: String,
    #[serde(default)]
    value: Option<String>,
}

/// The commands for the page, in order, from what the program sent; the rest is for no one
/// here (this program sends nothing else outside).
fn commands(out: Vec<Out>) -> Vec<Command> {
    out.into_iter()
        .flat_map(|o| match o {
            Out::Patch { commands, .. } => commands,
            Out::Other(_) => Vec::new(),
        })
        .collect()
}

impl Server {
    fn new() -> Server {
        let run = OnThread::spawn(start).unwrap_or_else(|e| panic!("{e}"));
        Server { run, changes: broadcast::channel(64).0, watching: Arc::new(AtomicI32::new(0)) }
    }

    /// Runs `f` on the program, off the async threads.
    async fn with_run<T: Send + 'static>(&self, f: impl FnOnce(&mut Running) -> T + Send + 'static) -> T {
        let run = self.run.clone();
        tokio::task::spawn_blocking(move || run.call(f)).await.expect("the program answers")
    }

    /// Tells every browser what changed: the commands, from the document (the place the
    /// page, its `html` element, is shown in: the target `""`).
    fn publish(&self, changes: Vec<Command>) {
        if !changes.is_empty() {
            // (no browser listening is not an error)
            let _ = self.changes.send(MessagesJson(&[Message { target: String::new(), change: Change::Commands(changes) }]).to_string());
        }
    }

    /// How many browsers are watching, handed in to the program.
    async fn watching(&self, by: i32) {
        let watching = self.watching.clone();
        let out = self
            .with_run(move |run| {
                // counted on the program's thread, so the counts arrive in order
                let now = watching.fetch_add(by, Ordering::SeqCst) + by;
                run.handle(&format!("Watching: {{ to: watching, now: {now} }}")).map(commands)
            })
            .await;
        match out {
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

/// The whole page, as the program shows it now.
async fn page(State(server): State<Server>) -> Result<Html<String>, (StatusCode, String)> {
    // written with its keys, so that the commands sent later find them
    match server.with_run(|run| run.page_html("page")).await {
        Ok(html) => Ok(Html(format!("<!doctype html>{html}"))),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e)),
    }
}

/// A click, a form sent, a box typed into: `graph-patch.js` posts the element's path, the
/// event's name and the text it sends. Nothing is answered but whether it was taken: the
/// change reaches this browser the way it reaches every other one, over `/changes`. An
/// element the page no longer has, or one with no handler for the event, hands nothing in.
async fn event(State(server): State<Server>, Form(posted): Form<Posted>) -> (StatusCode, String) {
    let e = match BrowserEvent::from_json_path(&posted.at, &posted.name, posted.value) {
        Ok(e) => e,
        Err(why) => return (StatusCode::BAD_REQUEST, why),
    };
    // (the nearest `EventHandler` around the element that takes it, else the
    // element's handler field)
    let found = server
        .with_run(move |run| run.events_for("page", &e).map(|texts| run.handle_first_taken(texts).map(|(_, out)| commands(out))))
        .await;
    match found {
        Ok(Ok(changes)) => {
            server.publish(changes);
            (StatusCode::NO_CONTENT, String::new())
        }
        Ok(Err(e)) => (StatusCode::UNPROCESSABLE_ENTITY, e),
        Err(e) => (StatusCode::NOT_FOUND, e),
    }
}

/// The changes of the page, as server-sent events named `graph-patch`: first the board as it
/// is, then each change as it happens. `graph-patch.js` (loaded by the page) applies them.
async fn changes(State(server): State<Server>) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    // listening starts before the snapshot, so no change falls between the two
    let later = server.changes.subscribe();
    server.watching(1).await;
    // (the board's element, as a page whose `inner` it is writes it)
    let snapshot = server.with_run(|run| run.page_html("{ inner: shown_board }")).await.unwrap_or_default();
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
    graph_compiler::guard::start();
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8123".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("To do: http://{}", listener.local_addr()?);
    axum::serve(listener, router(Server::new())).await
}

#[cfg(test)]
mod tests;
