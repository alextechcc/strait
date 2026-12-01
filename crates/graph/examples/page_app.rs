//! A page app whose Rust is generated: the page that holds rows (`tests/programs/events/
//! page.graph`: a counter whose tenth click pages someone, a title box whose `Enter` makes a
//! row, each row a box to tick and a button that takes it out), which `graph!` writes as an
//! `App` implementing `graph_html::BrowserApp`, served by `graph_html::serve_with`. The one
//! thing written by hand is the user's own `Outputs`: what paging means.
//!
//!     cargo run -p graph --example page_app -- 127.0.0.1:8080
//!
//! `crates/graph-html/tests/browser/serve.mjs` drives it in a browser.

graph::graph! { include "tests/programs/events/page.graph"; }

/// The user's own boundary: what paging means.
struct Pager;

impl Outputs for Pager {
    fn milestone(&mut self, e: Milestone) {
        eprintln!("paged: {} clicks", e.count);
    }
}

fn main() {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8080".into());
    eprintln!("serving on http://{addr}");
    if let Err(e) = graph_html::serve_with(App::new(), addr.as_str(), Pager) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
