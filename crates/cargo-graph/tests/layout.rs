//! Every example program, every code cell of an example notebook (`.notebook`, whose
//! program beside it is generated and not checked again) and every ```` ```graph ```` block
//! of the book is laid out by the
//! language's one layout (book: Style; `graph_syntax::format`, which `cargo graph fmt`
//! applies), and laying out never changes what a program means:
//!
//! - each is laid out as it is (`format(text) == text`: run `cargo graph fmt` on it);
//! - the same text with its layout taken away (every line's indentation, and runs of spaces
//!   outside texts, made one) is laid out back to it;
//! - and the two read as the same program: the same tokens (a comma before a closing bracket
//!   aside), the same syntax tree and the same comments (`same_meaning`).

use graph_syntax::format::{format, same_meaning};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut es: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    es.sort();
    for p in es {
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// The example files of a kind (`graph`, `notebook`): `examples/` at the root, each crate's
/// `examples/`, and the boards of the demo. A program generated from a notebook is left out:
/// its notebook is checked.
fn example_files(ext: &str) -> Vec<PathBuf> {
    let r = root();
    let mut out = Vec::new();
    files(&r.join("examples"), ext, &mut out);
    for c in ["graph-web", "graph"] {
        files(&r.join("crates").join(c).join("examples"), ext, &mut out);
    }
    files(&r.join("crates/htmx-demo/src"), ext, &mut out);
    out.retain(|p| !p.with_extension("notebook").is_file() || ext == "notebook");
    out
}

fn example_programs() -> Vec<PathBuf> {
    example_files("graph")
}

/// The ```graph blocks of the book that read as programs, each with where it is.
fn book_blocks() -> Vec<(String, String)> {
    let mut mds = Vec::new();
    files(&root().join("book/src"), "md", &mut mds);
    let mut out = Vec::new();
    for md in mds {
        let text = std::fs::read_to_string(&md).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].trim() == "```graph" {
                let indent = lines[i].len() - lines[i].trim_start().len();
                let start = i + 1;
                let mut j = start;
                while j < lines.len() && lines[j].trim() != "```" {
                    j += 1;
                }
                let body: String = lines[start..j]
                    .iter()
                    .map(|l| format!("{}\n", l.get(indent..).unwrap_or(l.trim_start())))
                    .collect();
                if graph_syntax::book::parse_program_str(&body).is_ok() {
                    out.push((format!("{}:{}", md.display(), start + 1), body));
                }
                i = j;
            }
            i += 1;
        }
    }
    out
}

/// The text with its layout taken away: each line's indentation, and every run of spaces
/// outside a text, made one space (texts, and comments, as they are).
fn unlaid(text: &str) -> String {
    let mut out = String::new();
    let cs: Vec<char> = text.chars().collect();
    let (mut i, mut line_start) = (0, true);
    while i < cs.len() {
        let c = cs[i];
        if c == '/' && cs.get(i + 1) == Some(&'/') {
            while i < cs.len() && cs[i] != '\n' {
                out.push(cs[i]);
                i += 1;
            }
            continue;
        }
        if c == '"' {
            // a text (with a raw text's `#`s before it, if any) to its end, as it is
            let hashes = out.chars().rev().take_while(|c| *c == '#').count();
            let raw = out.trim_end_matches('#').ends_with('r');
            out.push(c);
            i += 1;
            while i < cs.len() {
                let d = cs[i];
                out.push(d);
                i += 1;
                if !raw && d == '\\' && i < cs.len() {
                    out.push(cs[i]);
                    i += 1;
                } else if d == '"' && (0..hashes).all(|h| cs.get(i + h) == Some(&'#')) {
                    break;
                }
            }
            line_start = false;
            continue;
        }
        if c == '\n' {
            out.push(c);
            line_start = true;
            i += 1;
            continue;
        }
        if c == ' ' {
            while cs.get(i) == Some(&' ') {
                i += 1;
            }
            if !line_start {
                out.push(' ');
            }
            continue;
        }
        line_start = false;
        out.push(c);
        i += 1;
    }
    out
}

fn check(what: &str, text: &str, bad: &mut Vec<String>) {
    let laid = format(text);
    if laid != text {
        let at = text.lines().zip(laid.lines()).position(|(a, b)| a != b).unwrap_or(0);
        bad.push(format!(
            "{what}: not laid out (`cargo graph fmt` it); line {}:\n  {}\n  {}",
            at + 1,
            text.lines().nth(at).unwrap_or(""),
            laid.lines().nth(at).unwrap_or("")
        ));
    }
    if let Err(e) = same_meaning(text, &laid) {
        bad.push(format!("{what}: laying it out changes it: {e}"));
    }
    let bare = unlaid(text);
    if let Err(e) = same_meaning(text, &bare) {
        bad.push(format!("{what}: (the test's own unlaid text differs: {e})"));
    }
    if format(&bare) != laid {
        bad.push(format!("{what}: laid out again from no layout, it is not the same"));
    }
}

#[test]
fn every_example_is_laid_out_and_keeps_its_meaning() {
    let mut bad = Vec::new();
    let all = example_programs();
    assert!(all.len() >= 15, "{} examples", all.len());
    for f in all {
        let text = std::fs::read_to_string(&f).unwrap();
        check(&f.display().to_string(), &text, &mut bad);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A notebook is laid out a block of code at a time (`graph_syntax::notebook::format`, which
/// `cargo graph fmt` applies to a `.notebook`): each code cell as it is typed, its last
/// declaration with or without its `;`, and its REPL commands (`:type x`) left as they are.
#[test]
fn every_notebook_is_laid_out_a_cell_at_a_time() {
    let mut bad = Vec::new();
    let all = example_files("notebook");
    assert!(all.len() >= 18, "{} notebooks", all.len());
    let mut shown = 0;
    for f in all {
        let text = std::fs::read_to_string(&f).unwrap();
        match graph_syntax::notebook::format(&text) {
            Ok(laid) if laid == text => {}
            Ok(_) => bad.push(format!("{}: not laid out (`cargo graph fmt` it)", f.display())),
            Err(e) => bad.push(format!("{}: {e}", f.display())),
        }
        for (k, cell) in graph_syntax::notebook::cells(&text).iter().enumerate() {
            if cell.markdown || cell.text.lines().any(|l| l.trim_start().starts_with(':')) {
                continue;
            }
            let body = format!("{}\n", cell.text);
            shown += usize::from(!graph_syntax::notebook::program(&body).eq(&body));
            check(&format!("{} cell {}", f.display(), k + 1), &body, &mut bad);
        }
    }
    // cells that show their value (no `;`) are among those checked
    assert!(shown > 50, "{shown} cells show their value");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A cell typed badly is laid out as the notebook keeps it, its `;` (or its lack) as it was.
#[test]
fn a_cell_without_its_semicolon_is_laid_out() {
    let nb = "//! # Prose\n\nkitchen:{w:3,\n  h:4}\n\nRoom: {  w: Int32 };\n";
    let laid = graph_syntax::notebook::format(nb).unwrap();
    assert_eq!(laid, "//! # Prose\n\nkitchen: { w: 3, h: 4 }\n\nRoom: { w: Int32 };\n");
}

#[test]
fn every_block_of_the_book_is_laid_out_and_keeps_its_meaning() {
    let mut bad = Vec::new();
    let blocks = book_blocks();
    assert!(blocks.len() > 100, "{} blocks", blocks.len());
    for (at, body) in blocks {
        check(&at, &body, &mut bad);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
