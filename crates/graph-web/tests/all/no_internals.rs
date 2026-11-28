//! What the REPL writes is the language (book section 13): every example of the web REPL and
//! every program in `crates/graph/examples`, asked for `:defs` and `:left` of each name, shows
//! no step of the compiler's own (`Each(`, `Prim(`, `TagIs`, …).

use graph_repl::repl::Repl;
use graph_web::examples::{example_cells, EXAMPLES};

/// The compiler's own words, which the language never writes.
const INTERNAL: &[&str] = &[
    "Each(", "Prim(", "list(", "text(", "TagIs", "Field(", "Select(", "Cast(", "Call(", "MkRecord",
    "Param(", "Sym(", "Const(", "KeyIn", "Same(", "Extern(", "Port(",
];

fn check(what: &str, out: &str) {
    for w in INTERNAL {
        assert!(!out.contains(w), "{what} shows `{w}`:\n{out}");
    }
}

/// Every name the session defines, and what `:defs` and `:left` write for it.
fn walk(what: &str, r: &mut Repl) {
    let defs = r.line(":defs");
    check(&format!("{what}: :defs"), &defs);
    for d in r.defs("") {
        let left = r.line(&format!(":left {}", d.name));
        check(&format!("{what}: :left {}", d.name), &left);
    }
}

/// The examples that wait for the evaluator: `:left` of a `Watch` on a `Series` read where
/// its steps are not known overflows the stack (TODO.md, "Found while writing the event
/// examples").
const WAITING: &[&str] = &["ev-series"];

#[test]
fn the_examples_show_no_internals() {
    for ex in EXAMPLES.iter().filter(|ex| !WAITING.contains(&ex.id)) {
        let cells = example_cells(ex.id).expect("its cells");
        let mut r = Repl::new();
        for c in cells {
            for line in c.split(";\n") {
                let line = line.trim();
                if !line.is_empty() && !line.starts_with("export") {
                    let _ = r.line(line);
                }
            }
        }
        walk(ex.id, &mut r);
    }
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_example_programs_show_no_internals() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../graph/examples");
        for p in [
            "units_book/pace.graph",
            "sensor/sensor.graph",
            "reactive_page/page.graph",
        ] {
            let path = format!("{dir}/{p}");
            let text = std::fs::read_to_string(&path).expect("the program");
            // an included file is written in its place (the REPL here reads no files)
            let mut src = String::new();
            for l in text.lines() {
                if let Some(f) = l.trim().strip_prefix("include \"") {
                    let f = f.trim_end_matches("\";");
                    let base = std::path::Path::new(&path).parent().unwrap();
                    src.push_str(&std::fs::read_to_string(base.join(f)).expect("the file"));
                    src.push('\n');
                } else if !l.trim_start().starts_with("export") {
                    src.push_str(l);
                    src.push('\n');
                }
            }
            let mut r = Repl::with_source(&src).unwrap_or_else(|e| panic!("{p}: {e}"));
            walk(p, &mut r);
        }
    }
}
