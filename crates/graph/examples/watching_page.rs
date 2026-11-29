//! A page app whose Rust is generated: the watching program (`tests/programs/events/
//! watching.graph`, a room's temperature, two watches on it and a page that shows the three),
//! which `graph!` writes as an `App` implementing `graph_html::BrowserApp`, served by
//! `graph_html::serve`. Nothing here is written by hand but the address.
//!
//!     cargo run -p graph --example watching_page -- 127.0.0.1:8080
//!
//! `crates/graph-html/tests/browser/watching.mjs` drives it in a browser.

graph::graph! { include "tests/programs/events/watching.graph"; }

fn main() {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8080".into());
    eprintln!("serving on http://{addr}");
    if let Err(e) = graph_html::serve(App::new(), addr.as_str()) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
