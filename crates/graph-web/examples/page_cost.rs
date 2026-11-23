//! What the reactive page costs in the evaluator, when everything is known: the notebook's
//! page (`page_notebook.graph`) or the book's (`crates/graph/examples/reactive_page/
//! page.graph`), given three users and two comments, one of them 166 characters long, asked
//! for `page.view` (the page's top element, shown as its `html`). Prints the time and the
//! peak memory of the process.
//!
//! `cargo run --release -p graph-web --example page_cost -- notebook` (or `book`).

use graph_web::examples::example_cells;
use graph_web::notebook::{run, Cell};
use std::time::Instant;

const LONG: &str = "This is a longer comment, with some words in it to see how the page copes with it. This is a longer comment, with some words in it to see how the page copes with it. ";

fn peak_mib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        .map_or(0, |kb| kb / 1024)
}

fn main() {
    let which = std::env::args().nth(1).unwrap_or_else(|| "notebook".into());
    let mut code: Vec<String> = match which.as_str() {
        "book" => vec![graph_web::includes_by_name(include_str!(
            "../../graph/examples/reactive_page/page.graph"
        ))],
        _ => example_cells("page").expect("the example"),
    };
    let users = r#"[["u1", "Ann"], ["u2", "Bo"], ["u3", "Cy"]]"#;
    let comments = format!(r#"[["u2", "{LONG}"], ["u9", "Who? <b>bold</b> & more"]]"#);
    code.push(format!(
        "p: page & {{ users: {users}, comments: {comments}, selected: \"u1\" }};\np.view.html"
    ));
    let cells = code
        .into_iter()
        .enumerate()
        .map(|(i, code)| Cell { id: format!("c{i}"), code })
        .collect();
    let t = Instant::now();
    let r = run("", cells);
    let took = t.elapsed();
    let last = r.results.last().expect("a result");
    for c in &r.results {
        if c.error {
            eprintln!("cell {}: {}", c.id, c.output);
        }
    }
    println!("{}", &last.output[..last.output.len().min(120)]);
    println!("{which}: {:.2} s, peak {} MiB", took.as_secs_f64(), peak_mib());
}
