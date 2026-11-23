//! Builds the book (`book/src`, an mdBook) into the program: one entry per page that
//! `SUMMARY.md` lists, in its order, for the assistant's `search_book` and `read_book`.

use std::{env, fs, path::Path};

fn main() {
    let src = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../book/src");
    let src = src.canonicalize().expect("book/src is there");
    println!("cargo:rerun-if-changed={}", src.display());
    let summary = fs::read_to_string(src.join("SUMMARY.md")).expect("book/src/SUMMARY.md");
    println!("cargo:rerun-if-changed={}", src.join("SUMMARY.md").display());
    let mut out = String::from("pub const PAGES: &[Page] = &[\n");
    for line in summary.lines() {
        let Some(open) = line.find('[') else { continue };
        let Some(mid) = line[open..].find("](").map(|i| i + open) else { continue };
        let Some(close) = line[mid..].find(')').map(|i| i + mid) else { continue };
        let (title, path) = (&line[open + 1..mid], &line[mid + 2..close]);
        if path.is_empty() || !src.join(path).is_file() {
            continue;
        }
        let file = src.join(path);
        println!("cargo:rerun-if-changed={}", file.display());
        out.push_str(&format!(
            "    Page {{ path: {path:?}, title: {title:?}, text: include_str!({:?}) }},\n",
            file.display().to_string()
        ));
    }
    out.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("book_pages.rs"), out).unwrap();
}
