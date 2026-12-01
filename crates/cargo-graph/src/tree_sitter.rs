//! `cargo graph tree-sitter [--check] [<folder>]`: the tree-sitter grammar and highlights of
//! the language, written by the program `tree_sitter.graph` in the folder
//! (`editors/tree-sitter-graph` by default) from the tables the parser reads (DESIGN_TYPES §8).
//!
//! The host only hands the program what it reads and writes what it prints: `parse.graph`'s
//! statements as data (the regexes of `Lexeme` are read where they are written), then
//! `(tree_sitter: { lexer }).grammar_js` into `grammar.js` and `.highlights_scm` into
//! `queries/highlights.scm`. With `--check` nothing is written: the files that are not what
//! the program prints are named, and the exit code is 1.

use graph_compiler::book::data::Look;
use graph_compiler::book::library::LIBRARY_FILES;
use graph_compiler::book::tooling::statements_data;
use std::path::{Path, PathBuf};

/// What the program prints: each file (relative to the folder) and its text.
pub const PRINTED: [(&str, &str); 2] = [("grammar.js", "grammar_js"), ("queries/highlights.scm", "highlights_scm")];

/// The files the program in `folder` prints, each with its path and its text.
pub fn printed(folder: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    let file = folder.join("tree_sitter.graph");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let shown = |e: &graph_compiler::Error| e.render(Some(&file.display().to_string()), Some(&text));
    let program = graph_compiler::Source::text(&text).evaluate().map_err(|e| shown(&e))?;
    let (path, parse_graph) = LIBRARY_FILES
        .iter()
        .find(|(p, _)| *p == "parse.graph")
        .ok_or("the library has no `parse.graph`")?;
    let (statements, _) = statements_data(parse_graph, path)?;
    let lexer = program.eval_expr(&statements, &[]).map_err(|e| shown(&e))?;
    let mut out = Vec::new();
    for (name, field) in PRINTED {
        let h = program
            .eval_expr(&format!("(tree_sitter: {{ lexer }}).{field}"), &[("lexer", &lexer)])
            .map_err(|e| shown(&e))?;
        match program.look(&h).map_err(|e| shown(&e))? {
            Look::Text(t) => out.push((folder.join(name), t)),
            _ => return Err(format!("`tree_sitter.{field}` is not a text")),
        }
    }
    Ok(out)
}

pub fn tree_sitter(args: &[String]) -> i32 {
    let check = args.iter().any(|a| a == "--check");
    let folders: Vec<&String> = args.iter().filter(|a| *a != "--check").collect();
    let folder = match folders.as_slice() {
        [] => PathBuf::from("editors/tree-sitter-graph"),
        [f] => PathBuf::from(f),
        _ => {
            eprintln!("usage: cargo graph tree-sitter [--check] [<folder>]");
            return 2;
        }
    };
    let files = match printed(&folder) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut code = 0;
    for (path, text) in files {
        if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
            continue;
        }
        if check {
            println!("{}", path.display());
            code = 1;
            continue;
        }
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&path, &text));
        if let Err(e) = written {
            eprintln!("{}: {e}", path.display());
            code = 1;
        }
    }
    code
}
