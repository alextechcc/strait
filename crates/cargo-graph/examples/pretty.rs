//! `pretty <file>`: the Rust `graph!` writes for a program, laid out (`include`s are read
//! relative to the file's directory).
//!
//!     cargo run -p cargo-graph --example pretty -- examples/report.graph
//!
//! A target's `.rs` file is read for its `PROGRAM` (`pretty crates/graph-codegen/tests/targets/events_order.rs`).
fn main() {
    graph_compiler::guard::start();
    let Some(f) = std::env::args().nth(1) else {
        eprintln!("usage: cargo run -p cargo-graph --example pretty -- <file.graph>");
        std::process::exit(2);
    };
    let text = match std::fs::read_to_string(&f) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{f}: {e}");
            std::process::exit(1);
        }
    };
    let text = match (f.ends_with(".rs"), text.find("PROGRAM: &str = r#\"")) {
        (true, Some(at)) => {
            let start = at + "PROGRAM: &str = r#\"".len();
            let end = start + text[start..].find("\"#;").expect("the PROGRAM's end");
            text[start..end].to_string()
        }
        _ => text,
    };
    let dir = std::path::Path::new(&f).parent().map(|p| p.to_path_buf());
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            graph_codegen::expand(
                graph_compiler::Source::text(&text).relative_to(dir),
                graph_codegen::Tooling::Without,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap();
    let ts: proc_macro2::TokenStream = out.parse().unwrap();
    match syn::parse2::<syn::File>(ts) {
        Ok(_) if std::env::var_os("PRETTY_RAW").is_some() => print!("{out}"),
        Ok(f) => print!("{}", prettyplease::unparse(&f)),
        Err(_) => print!("{out}"),
    }
}
