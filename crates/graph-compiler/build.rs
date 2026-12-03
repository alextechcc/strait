//! The library's files and its tree, read once when the compiler is built.
//!
//! The library is `src/book/graphlang.graph` and the files its `include [ … ];` names (the
//! prelude's files, the postlude, the event system, the parser and the tools), read as one
//! text in that order. This writes, beside the build:
//!
//! - `library_files.rs`: `LIBRARY_FILES`, each file's name (as the `include` writes it) with
//!   its text, and `LIBRARY_SOURCE`, the texts joined, which `book::library` includes: so the
//!   root's `include` is the one place the library's files are listed;
//! - `library.packed`: the joined text's tree, packed as bytes (`graph_syntax::book::packed`)
//!   that `book::library` reads back, rather than every process reading the text again. A text
//!   the packer does not write is left for the compiler to read as before (an empty file).

use graph_syntax::book as ast;

fn main() {
    const ROOT: &str = "graphlang.graph";
    let dir = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("src/book");
    let read = |f: &str| {
        let path = dir.join(f);
        println!("cargo:rerun-if-changed={}", path.display());
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let root = read(ROOT);
    // the files the root includes as more of itself (an `include` with no `as`); `include
    // ["main.graph", "tuning.graph"] as main;` is the program, which no build reads
    let parsed = ast::parse_program_str(&root).unwrap_or_else(|e| panic!("{ROOT}: {}", e.message));
    let mut files = vec![ROOT.to_string()];
    for it in &parsed.items {
        if let ast::Item::Include(i) = it {
            if i.as_name.is_none() {
                files.push(i.file.clone());
                files.extend(i.more.iter().map(|(f, _)| f.clone()));
            }
        }
    }
    let mut text = String::new();
    let mut listed = String::new();
    let mut joined = String::new();
    for f in &files {
        let t = if f == ROOT { root.clone() } else { read(f) };
        assert!(t.ends_with('\n'), "{f}: a library file ends with a line break, so the next one starts a line");
        text.push_str(&t);
        let at = format!("{:?}", dir.join(f).display().to_string());
        listed.push_str(&format!("    ({f:?}, include_str!({at})),\n"));
        joined.push_str(&format!("    include_str!({at}),\n"));
    }
    let out_dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let consts = format!(
        "/// The library's files, each with its name as `graphlang.graph` names it, in the order\n\
         /// `LIBRARY_SOURCE` joins them: what a tool shows a place of the library in (`tooling`).\n\
         pub const LIBRARY_FILES: [(&str, &str); {n}] = [\n{listed}];\n\n\
         /// The library's statements, in the book's notation: `graphlang.graph` and the files it\n\
         /// includes, in order (one library, read as one text).\n\
         pub const LIBRARY_SOURCE: &str = concat!(\n{joined});\n",
        n = files.len()
    );
    let at = out_dir.join("library_files.rs");
    std::fs::write(&at, consts).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    let packed = ast::parse_program_str(&text)
        .ok()
        .and_then(|p| ast::packed::pack(&p, &text))
        .unwrap_or_default();
    let out = out_dir.join("library.packed");
    std::fs::write(&out, packed).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
