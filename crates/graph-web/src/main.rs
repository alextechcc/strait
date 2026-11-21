//! `graph-web [address]`: the web REPL, on `0.0.0.0:8790` unless an address is given.
//!
//!     cargo run -p graph-web -- 0.0.0.0:8790
//!
//! A plain HTTP/1.1 server on the standard library: one thread for each connection, each
//! request read whole (at most 1 MiB) and answered by `graph_web::App`.

use graph_web::{parse_request, App, Limits, Response};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

const MAX_REQUEST: usize = 1 << 20;

fn main() -> std::io::Result<()> {
    let addr = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "0.0.0.0:8790".to_string());
    let listener = TcpListener::bind(&addr)?;
    println!("graph-web: the REPL is at http://{addr}/");
    let app = Arc::new(App::new(Limits::default()));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let req = loop {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => return,
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                }
                if buf.len() > MAX_REQUEST {
                    let r = Response {
                        status: 413,
                        content_type: "text/plain",
                        body: "too large".into(),
                        set_session: None,
                    };
                    let _ = stream.write_all(&r.to_bytes());
                    return;
                }
                if let Some(r) = parse_request(&buf) {
                    break r;
                }
            };
            let resp = app.handle(&req);
            let _ = stream.write_all(&resp.to_bytes());
        });
    }
    Ok(())
}
