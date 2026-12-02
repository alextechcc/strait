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
//! `--llm-url`, `--llm-model` and `--llm-effort`, and Codex by `assistant.toml` (or
//! `--assistant-config`; see `graph_web::assistant::Config` and `assistant::codex`); its
//! requests are answered by `Assistant::handle`: a turn runs on its own thread, and its
//! events stream on a connection of their own (`/api/assistant/events`).
//!
//! The notebooks the page opens and saves are in `--notebooks DIR`, else `GRAPH_NOTEBOOKS`,
//! else `~/notebooks` (made when missing; `graph_web::files`).
//!
//! To see where a request's time goes: `GRAPH_WEB_JOB_TIMES=1` writes how long each job took
//! on standard error (with `FLOW_TIMES=1`, the warm workers' own times too), and
//! `GRAPH_WEB_JOB_DUMP=<dir>` writes each job to that directory, to be done again with
//! `graph-web --worker < <file>`.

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
    graph_compiler::guard::start();
    if std::env::args().nth(1).as_deref() == Some("--page") {
        std::process::exit(graph_web::page_main());
    }
    if std::env::args().nth(1).as_deref() == Some("--worker") {
        std::process::exit(graph_web::worker_main());
    }
    // the assistant's flags (`--llm-key-file`, `--llm-url`, …) are taken out first
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let assistant = Arc::new(Assistant::new(AssistantConfig::from_env_and_args(&mut args)));
    // Codex's sandbox port (when `assistant.toml` sets Codex up)
    if let Err(e) = assistant.serve_sandbox() {
        eprintln!("graph-web: Codex: {e}");
    }
    // the notebooks folder (`--notebooks DIR`, taken out too)
    let notebooks = graph_web::files::Notebooks::dir_from(
        &mut args,
        std::env::var("GRAPH_NOTEBOOKS").ok(),
        std::env::var_os("HOME").map(std::path::PathBuf::from),
    );
    let addr = args
        .first()
        .cloned()
        .unwrap_or_else(|| "0.0.0.0:8790".to_string());
    let listener = TcpListener::bind(&addr)?;
    println!("graph-web: the REPL is at http://{addr}/");
    let mut app = App::new(Limits::default());
    match notebooks.map(|d| (graph_web::files::Notebooks::open(&d), d)) {
        Some((Ok(folder), _)) => {
            println!("graph-web: notebooks are in {}", folder.dir().display());
            app = app.with_notebooks(folder);
        }
        Some((Err(e), d)) => eprintln!("graph-web: no notebooks folder ({}: {e})", d.display()),
        None => eprintln!("graph-web: no notebooks folder (no HOME; give --notebooks DIR)"),
    }
    let app = Arc::new(app);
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
fn serve(app: &Arc<App>, assistant: &Arc<Assistant>, mut stream: TcpStream) {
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
    // the assistant's requests: a turn runs on its own, and its events are a stream that
    // stays open while it runs (each write within the write timeout; a stream that breaks
    // ends, the turn goes on, and the browser asks again after the last event it has, as
    // `?after=` or `Last-Event-ID`)
    if Assistant::owns(&req.path) {
        let mut req = req;
        if Assistant::streams(&req.path) && !req.query.contains("after=") {
            if let Some(n) = last_event_id(&buf) {
                req.query = format!("{}&after={n}", req.query);
            }
        }
        assistant.handle(app, &req, &mut stream);
        return;
    }
    let resp = app.handle(&req);
    let _ = stream.write_all(&resp.to_bytes());
}

/// The `Last-Event-ID` header of a request, when it is a number.
fn last_event_id(buf: &[u8]) -> Option<u64> {
    let end = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    String::from_utf8_lossy(&buf[..end]).split("\r\n").find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case("last-event-id")
            .then(|| v.trim().parse().ok())?
    })
}
