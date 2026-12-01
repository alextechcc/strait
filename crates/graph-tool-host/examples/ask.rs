//! Asks the language's tools one question about a file, as a host does:
//! `ask <own.graph> <file.graph> <expr>` (the expression reads `file` and `text`; the library's
//! outline is kept in `GRAPH_TOOLS_CACHE`). Prints the answer as JSON and how long it took.
use graph_tool_host::{library_dir, outline_in, ToolHost};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let own = std::fs::read_to_string(&a[1]).expect("own statements");
    let text = std::fs::read_to_string(&a[2]).expect("a file");
    let outline = outline_in(&library_dir("GRAPH_TOOLS_CACHE", "graph-tools")).expect("outline");
    let t = Instant::now();
    let mut host = ToolHost::new(own, outline);
    host.program().expect("program");
    eprintln!("program {} ms", t.elapsed().as_millis());
    let t = Instant::now();
    // (`ASK_FILES` names a folder the files the text includes are read from)
    let dir = std::env::var("ASK_FILES").ok();
    let f = host.file("notebook.graph", &text, &|n| dir.as_ref().and_then(|d| std::fs::read_to_string(std::path::Path::new(d).join(n)).ok())).expect("file");
    eprintln!("file {} ms", t.elapsed().as_millis());
    let t = Instant::now();
    let edited = format!("{text}\nedited_: 1;\n");
    let g = host.file("notebook.graph", &edited, &|n| dir.as_ref().and_then(|d| std::fs::read_to_string(std::path::Path::new(d).join(n)).ok())).expect("file");
    eprintln!("edited file {} ms", t.elapsed().as_millis());
    let t = Instant::now();
    let (st, _) = graph_compiler::book::tooling::statements_data(&edited, "notebook.graph").unwrap();
    eprintln!("statements as data {} ms ({} bytes)", t.elapsed().as_millis(), st.len());
    let t = Instant::now();
    let _ = host.value(&st, &[]);
    eprintln!("statements read {} ms", t.elapsed().as_millis());
    let t = Instant::now();
    let _ = host.ask("g.names.uses.len", &[("g", &g.file)]);
    eprintln!("edited names {} ms", t.elapsed().as_millis());
    let t = Instant::now();
    eprintln!("file {} ms", t.elapsed().as_millis());
    for expr in &a[3..] {
        let t = Instant::now();
        match host.ask(expr, &[("file", &f.file), ("text", &f.text)]) {
            Ok(v) => println!("{v}"),
            Err(e) => println!("error {}: {}", e.code, e.message),
        }
        eprintln!("asked {} ms", t.elapsed().as_millis());
    }
}
