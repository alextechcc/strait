//! `pretty <file>`: the Rust `graph!` writes for a program, laid out (`include`s are read
//! relative to the file's directory).
//!
//!     cargo run -p cargo-graph --example pretty -- examples/report.graph
fn main() {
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
    let dir = std::path::Path::new(&f).parent().map(|p| p.to_path_buf());
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = text.parse().expect("tokens");
            graph_codegen::expand(
                graph_compiler::Source::tokens(ts).relative_to(dir),
                if std::env::var("GRAPH_NOTES").is_ok() { graph_codegen::Tooling::With } else { graph_codegen::Tooling::Without },
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap();
    let ts: proc_macro2::TokenStream = out.parse().unwrap();
    match syn::parse2::<syn::File>(ts) {
        Ok(f) => print!("{}", prettyplease::unparse(&f)),
        Err(_) => print!("{out}"),
    }
}
