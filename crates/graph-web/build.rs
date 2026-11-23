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
    runner_lib();
}

/// The crates a notebook's runner is built with (graph-ui, its derive, graph-std,
/// graph-runtime) and the workspace's lock file, kept in the program: the server writes
/// them out where it builds runners, so it needs no source tree beside it.
fn runner_lib() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..").canonicalize().unwrap();
    let mut out = String::from("pub const LIB: &[(&str, &str)] = &[\n");
    for krate in ["graph-ui", "graph-ui-derive", "graph-std", "graph-runtime"] {
        let dir = root.join("crates").join(krate);
        let mut files = vec![dir.join("Cargo.toml")];
        let mut stack = vec![dir.join("src")];
        while let Some(d) = stack.pop() {
            println!("cargo:rerun-if-changed={}", d.display());
            for e in fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files.push(p);
                }
            }
        }
        files.sort();
        for f in files {
            println!("cargo:rerun-if-changed={}", f.display());
            let rel = f.strip_prefix(root.join("crates")).unwrap().display().to_string();
            out.push_str(&format!("    ({rel:?}, include_str!({:?})),\n", f.display().to_string()));
        }
    }
    out.push_str("];\n");
    let lock = root.join("Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    out.push_str(&format!("pub const LOCK: &str = include_str!({:?});\n", lock.display().to_string()));
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("runner_lib.rs"), out).unwrap();
}
