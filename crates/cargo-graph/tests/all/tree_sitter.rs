//! `cargo graph tree-sitter`: the tree-sitter grammar and highlights printed by
//! `editors/tree-sitter-graph/tree_sitter.graph` from the tables the parser reads
//! (DESIGN_TYPES §8). The files committed are what the program prints; the grammar has each
//! operator at its rank; and, with the tree-sitter CLI at hand (`TREE_SITTER`), it reads every
//! program of the repository the parser reads, and the highlights' tests pass.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn folder() -> PathBuf {
    root().join("editors/tree-sitter-graph")
}

#[test]
fn the_committed_grammar_and_highlights_are_what_the_program_prints() {
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .args(["tree-sitter", "--check"])
        .arg(folder())
        .output()
        .expect("cargo-graph runs");
    assert!(
        out.status.success(),
        "not what `tree_sitter.graph` prints (run `cargo graph tree-sitter`):\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The rule of `grammar.js` named `name`: its text up to the next rule.
fn rule<'a>(grammar: &'a str, name: &str) -> &'a str {
    let start = grammar.find(&format!("    {name}: $ =>")).unwrap_or_else(|| panic!("no rule `{name}`"));
    let rest = &grammar[start..];
    let end = rest[4..].find("\n    _").map_or(rest.len(), |e| e + 4);
    &rest[..end]
}

#[test]
fn each_operator_is_at_its_rank_as_the_parser_reads_it() {
    use graph_syntax::book::operators::{BINARY, PREFIX};
    let grammar = std::fs::read_to_string(folder().join("grammar.js")).unwrap();
    for f in BINARY {
        let r = rule(&grammar, &format!("_binary_{}", f.rank));
        assert!(r.contains(&format!("field('operator', '{}')", f.text)), "`{}` is not in `_binary_{}`:\n{r}", f.text, f.rank);
    }
    for f in PREFIX {
        let r = rule(&grammar, &format!("_prefixed_{}", f.rank));
        assert!(r.contains(&format!("field('operator', '{}')", f.text)), "`{}` is not in `_prefixed_{}`:\n{r}", f.text, f.rank);
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut es: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    es.sort();
    for p in es {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|e| e == "graph") {
            out.push(p);
        }
    }
}

mod slow {
    use super::*;

    /// The tree-sitter CLI named by `TREE_SITTER`, run in `dir` with its parsers built there.
    fn cli(ts: &str, dir: &Path, args: &[&str]) -> std::process::Output {
        Command::new(ts)
            .args(args)
            .current_dir(dir)
            .env("TREE_SITTER_LIBDIR", dir.join("lib"))
            .output()
            .expect("the tree-sitter CLI runs")
    }

    /// With `TREE_SITTER` naming the tree-sitter CLI: the grammar generates, reads every
    /// `.graph` file of the repository that the parser reads with no `ERROR` or `MISSING`
    /// node, and the highlights' tests (`test/highlight`) pass. Without it, nothing is checked.
    #[test]
    #[ignore = "slow: the full tier"]
    fn tree_sitter_reads_what_the_parser_reads() {
        let Ok(ts) = std::env::var("TREE_SITTER") else {
            eprintln!("TREE_SITTER is not set: the grammar is not checked with the tree-sitter CLI");
            return;
        };
        let dir = std::env::temp_dir().join(format!("tree-sitter-graph-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("queries")).unwrap();
        std::fs::create_dir_all(dir.join("test/highlight")).unwrap();
        for f in ["grammar.js", "tree-sitter.json", "queries/highlights.scm"] {
            std::fs::copy(folder().join(f), dir.join(f)).unwrap();
        }
        for e in std::fs::read_dir(folder().join("test/highlight")).unwrap().flatten() {
            std::fs::copy(e.path(), dir.join("test/highlight").join(e.file_name())).unwrap();
        }
        let generated = cli(&ts, &dir, &["generate"]);
        assert!(generated.status.success(), "{}", String::from_utf8_lossy(&generated.stderr));

        let mut all = Vec::new();
        files(&root(), &mut all);
        let read: Vec<PathBuf> = all
            .into_iter()
            .filter(|p| graph_syntax::book::parse_program_str(&std::fs::read_to_string(p).unwrap()).is_ok())
            .collect();
        let list = dir.join("paths.txt");
        std::fs::write(&list, read.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")).unwrap();
        let parsed = cli(&ts, &dir, &["parse", "--quiet", "--stat", "--paths", list.to_str().unwrap()]);
        let stdout = String::from_utf8_lossy(&parsed.stdout);
        let failed: Vec<&PathBuf> = read.iter().filter(|p| stdout.contains(&p.display().to_string())).collect();
        assert!(read.len() > 50, "too few programs found: {}", read.len());
        assert!(failed.is_empty(), "tree-sitter does not read {} of {} programs:\n{stdout}", failed.len(), read.len());

        let tested = cli(&ts, &dir, &["test"]);
        let said = format!("{}{}", String::from_utf8_lossy(&tested.stdout), String::from_utf8_lossy(&tested.stderr));
        assert!(tested.status.success() && said.contains('✓') && !said.contains('✗'), "{said}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
