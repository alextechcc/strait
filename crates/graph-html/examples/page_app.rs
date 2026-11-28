//! A page app served by `graph_html::serve_with`: the hand-written target of the page
//! (`graph-codegen/tests/targets/events/page.rs`), which is what the generator writes for its
//! program, with an `Outputs` of the user's own (a pager that prints).
//!
//!     cargo run -p graph-html --example page_app -- 127.0.0.1:8080
//!
//! `tests/browser/serve.mjs` drives it in a browser.

#[allow(dead_code)]
#[path = "../../graph-codegen/tests/targets/events/page.rs"]
mod page;

/// The user's own boundary: what paging means.
struct Pager;

impl page::Outputs for Pager {
    fn milestone(&mut self, e: page::Milestone) {
        eprintln!("paged: {} clicks", e.count);
    }
}

fn main() {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8080".into());
    eprintln!("serving on http://{addr}");
    if let Err(e) = graph_html::serve_with(page::App::new(), addr.as_str(), Pager) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
