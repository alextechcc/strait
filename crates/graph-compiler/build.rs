//! The library's tree, read once when the compiler is built: its four files read as one text
//! (as `book::library::LIBRARY_SOURCE` joins them) and packed as bytes
//! (`graph_syntax::book::packed`) that `book::library` reads back, rather than every process
//! reading the text again. A text the packer does not write is left for the compiler to read
//! as before (an empty file).

fn main() {
    const FILES: [&str; 4] = ["graphlang.graph", "events.graph", "parse.graph", "tooling.graph"];
    let mut text = String::new();
    for f in FILES {
        let path = format!("src/book/{f}");
        println!("cargo:rerun-if-changed={path}");
        text.push_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}")));
    }
    let packed = graph_syntax::book::parse_program_str(&text)
        .ok()
        .and_then(|p| graph_syntax::book::packed::pack(&p, &text))
        .unwrap_or_default();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("library.packed");
    std::fs::write(&out, packed).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
