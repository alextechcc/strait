//! `graph-web [address]`: the web REPL, on `0.0.0.0:8790` unless an address is given.
//!
//!     cargo run -p graph-web -- 0.0.0.0:8790
//!
//! A plain HTTP/1.1 server on the standard library: one thread for each connection (at most
//! `MAX_CONNECTIONS` at once), each request read whole (at most 1 MiB, within
//! `REQUEST_TIME`) and answered by `graph_web::App`. `graph-web --worker` is the child
//! process each compile runs in (see `graph_web::worker_main`).
//!
//! The Assistant panel's model server is set by `NEWLANG_LLM_KEY_FILE` (or `--llm-key-file`),
//! `--llm-url`, `--llm-model` and `--llm-effort` (see `graph_web::assistant::Config`); its
//! requests are answered by `Assistant::handle`, the chat streamed on the connection.

use graph_web::assistant::{Assistant, Config as AssistantConfig};
use graph_web::{parse_request, App, Limits, Response};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_REQUEST: usize = 1 << 20;
const MAX_CONNECTIONS: usize = 64;
/// The longest a whole request may take to arrive.
const REQUEST_TIME: Duration = Duration::from_secs(20);

/// A connection counted as open, uncounted when dropped.
struct Open(Arc<AtomicUsize>);
impl Drop for Open {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn main() -> std::io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--worker") {
        std::process::exit(graph_web::worker_main());
    }
    // the assistant's flags (`--llm-key-file`, `--llm-url`, …) are taken out first
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let assistant = Arc::new(Assistant::new(AssistantConfig::from_env_and_args(&mut args)));
    let addr = args
        .first()
        .cloned()
        .unwrap_or_else(|| "0.0.0.0:8790".to_string());
    let listener = TcpListener::bind(&addr)?;
    println!("graph-web: the REPL is at http://{addr}/");
    let app = Arc::new(App::new(Limits::default()));
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            open.fetch_sub(1, Ordering::SeqCst);
            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
            let _ = stream.write_all(&Response::plain(503, "too many connections").to_bytes());
            continue;
        }
        let guard = Open(open.clone());
        let app = app.clone();
        let assistant = assistant.clone();
        let spawned = std::thread::Builder::new().spawn(move || {
            let _guard = guard;
            serve(&app, &assistant, stream);
        });
        // a thread that cannot start drops its closure, and with it the guard
        drop(spawned);
    }
    Ok(())
}

/// Reads one request (within the size and time limits) and answers it.
fn serve(app: &App, assistant: &Assistant, mut stream: TcpStream) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    let start = Instant::now();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let req = loop {
        let left = REQUEST_TIME.saturating_sub(start.elapsed());
        if left.is_zero() {
            let _ = stream.write_all(&Response::plain(408, "too slow").to_bytes());
            return;
        }
        let _ = stream.set_read_timeout(Some(left));
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
        if buf.len() > MAX_REQUEST {
            let _ = stream.write_all(&Response::plain(413, "too large").to_bytes());
            return;
        }
        if let Some(r) = parse_request(&buf) {
            break r;
        }
    };
    let req = graph_web::Request {
        client: stream.peer_addr().ok().map(|a| a.ip()),
        ..req
    };
    // the assistant's requests (its chat is streamed as it happens)
    if Assistant::owns(&req.path) {
        assistant.handle(app, &req, &mut stream);
        return;
    }
    let resp = app.handle(&req);
    let _ = stream.write_all(&resp.to_bytes());
}
