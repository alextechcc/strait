//! The parser written in the language (`parse.graph`, in the library; DESIGN_TYPES §7)
//! against the Rust parser: a text read by `(parse: { text, path })` gives, statement for
//! statement and node for node, the values the Rust parser's tree converts to
//! (`graph_syntax::book::data`, whose agreement with the tree is checked in
//! `graph-syntax/tests/data.rs`): each node's form, its places (counted from its statement's
//! `at`), names, texts and `///` lines.
//!
//! `AGREE` is the programs of the repository read alike, checked in the fast tier; the slow
//! tier reads every program the converter's test reads (every `.graph` file and every book
//! block) and says how many agree (`slow::parse_graph_coverage`).

use graph_syntax::book::data::{text_data, Data};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `s` as the language writes a text.
fn literal(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A field of a node of the converter's data.
fn field<'a>(d: &'a Data, name: &str) -> &'a Data {
    match d {
        Data::Node(_, fs) => &fs.iter().find(|(k, _)| *k == name).unwrap().1,
        _ => panic!("not a node"),
    }
}

/// How `parse.graph` reads `text` against the Rust parser: the number of statements, all
/// read alike, or the first difference.
fn agree(text: &str) -> Result<usize, String> {
    let data = text_data(text, "f.graph").map_err(|e| format!("the converter: {e}"))?;
    let Data::List(theirs) = field(&data, "statements") else { unreachable!() };
    let Data::List(errors) = field(&data, "errors") else { unreachable!() };
    if !errors.is_empty() {
        return Err("the Rust parser refuses it".into());
    }
    let doc = match field(&data, "doc") {
        Data::Text(t) => literal(t),
        _ => "None".into(),
    };
    // (the fields read, not the struct `parse` makes: a name holding that struct is checked
    // with each field nobody narrows as one member to choose, and the lexer's question
    // `f"{p}{Str}" is k` then has more than one answer; TODO.md, "parse.graph")
    // (two programs, one after the other: what parse.graph gives, shown, then the Rust
    // parser's data, shown; a long text's are not held at once, `slow`)
    let t = literal(text);
    let mut src = format!(
        "mine_: (parse: {{ text: {t}, path: \"f.graph\" }}).statements;\nn_mine_: mine_.len;\n\
         errors_mine_: (parse: {{ text: {t}, path: \"f.graph\" }}).errors;\n\
         doc_mine_: (parse: {{ text: {t}, path: \"f.graph\" }}).doc;\n"
    );
    for i in 0..theirs.len() {
        src.push_str(&format!("m{i}_: mine_[{i}];\n"));
    }
    let shown = |src: &str, paths: &[String]| -> Result<Vec<String>, String> {
        let p = graph_compiler::Source::text(src).evaluate().map_err(|e| format!("does not build: {e}"))?;
        Ok(paths.iter().map(|path| p.show(path).unwrap_or_else(|e| format!("error {}: {}", e.code, e.message))).collect())
    };
    let mut paths: Vec<String> = ["errors_mine_", "n_mine_", "doc_mine_"].iter().map(|s| s.to_string()).collect();
    paths.extend((0..theirs.len()).map(|i| format!("m{i}_")));
    let mine = shown(&src, &paths)?;
    if mine[0] != "[]" {
        return Err(format!("parse.graph's errors: {}", mine[0]));
    }
    if mine[1] != theirs.len().to_string() {
        return Err(format!("{} statements, the Rust parser {}", mine[1], theirs.len()));
    }
    let mut src = format!("doc_theirs_: {doc};\n");
    for (i, s) in theirs.iter().enumerate() {
        src.push_str(&format!("t{i}_: {};\n", s.text()));
    }
    let mut paths = vec!["doc_theirs_".to_string()];
    paths.extend((0..theirs.len()).map(|i| format!("t{i}_")));
    let rust = shown(&src, &paths)?;
    if mine[2] != rust[0] {
        return Err(format!("the file's doc: {} against {}", mine[2], rust[0]));
    }
    for i in 0..theirs.len() {
        let (a, b) = (&mine[3 + i], &rust[1 + i]);
        if a != b {
            return Err(format!("statement {i}:\n  parse.graph: {a}\n  Rust:        {b}"));
        }
    }
    Ok(theirs.len())
}

#[track_caller]
fn agrees(text: &str) {
    if let Err(e) = agree(text) {
        panic!("parse.graph and the Rust parser differ: {e}\n--- text ---\n{text}");
    }
}

#[test]
fn statements_and_operators() {
    agrees("a: 1 + 2 * x;\n");
    agrees("b: (1 + 2) * x - -3;\nc: not a and b or c;\nd: x: Int32: > 0 | Str;\n");
    agrees("e: a.b.c[0][1..n][..=3][2..];\nf: 1..=10;\ng: x is > 3;\nh: % 2 == 0;\n");
    agrees("i: Rational: .binary is { s: Int };\nj: .len <= 80;\nk: .x[0] == 1;\n");
}

#[test]
fn literals_and_words() {
    agrees("a: \"text\";\nb: r\"[a-z]+\";\nc: true;\nd: _;\ne: never;\nf: 5km;\ng: -2.5;\nh: ^x;\ni: ^^y;\nj: .len;\n");
    agrees("k: \"a \\\"quoted\\\" \\\\ line\\n\";\n");
    // raw texts with one and two `#`s, a `"` and a `"#` inside
    agrees("l: r#\"a\"b\"#;\nm: r##\"x\"#y\"##;\nn: r##\"\"\"##;\n");
    // three `#`s, with a `"##` inside
    agrees("o: r###\"a\"##b\"###;\n");
    // a text going on after a `\` at a line's end: the next line's leading spaces left out
    agrees("p: \"one \\\n      two\";\n");
}

#[test]
fn lists_braces_walks_and_matches() {
    agrees("a: [1, 2, ..rest];\nb: [x, ..xs, y];\nc: [Int32; _];\nd: [x * 2 for x in xs];\n");
    agrees("e: { x: 1, y, id, ..p };\nf: { k: v for k: v in s };\nT: id;\nU: { id, x: Int32 };\n");
    agrees("g: match n { 0 => \"zero\", n: > 0 => \"pos\", _ => \"neg\" };\nh: match p { { x, y: 0 } => x, [a, ..] => a, _ => 0 };\n");
}

#[test]
fn rules_and_walks_in_keys() {
    // the forms of OPEN_QUESTIONS 145: a rule after its name, a walk in a key, nested walks,
    // a struct's fields walked as pairs
    agrees("fib[n: Nat]: UInt64: match n { 0 => 0, _ => fib[n - 1] };\narea[{ w: Number, h: Number }]: w * h;\n");
    agrees("m: { plus[o: Money]: o, cents: 1 };\nby_name[p.name for p in people]: p.age;\n");
    agrees("doubled[k for [k, v] in prices]: v * 2;\nflat: [m for part in parts for m in part];\n[one, two]: pair;\n");
}

#[test]
fn a_pattern_begins_a_statements_path() {
    // OPEN_QUESTIONS 149: a pattern may begin the path on a statement's left, a rule after it
    // too; and a rule over a struct's own keys, `self[k: …]: …`
    agrees("(s: {}).self: s;\n(f: Failure).or[d: _]: d;\n(p: { x: Int }).a.b: p.x;\n");
    agrees("Budget: { limit: Int32, self[k: r\".*_cost\"]: Int32: <= limit };\n");
}

#[test]
fn quoted_names_and_words_before_a_colon() {
    agrees("a: { \"data-row\": 4, \"title\": 1, for: 2, match: 3, id: 4 };\n\"x-y\": 5;\nfor: 6;\nextern: 7;\n");
    agrees("b: a.\"data-row\" + a.for;\nc: .\"x-y\";\nd: { \"k\": v for v in xs };\ne: match p { { \"data-row\": r } => r, _ => 0 };\n");
}

#[test]
fn docs_and_comments() {
    agrees("//! The file.\n//! Two lines.\n\n/// The answer.\n/// More.\na: 42; // a comment\n\nb: {\n    /// A field.\n    x: 1,\n};\n");
}

#[test]
fn texts_with_holes_and_externs() {
    agrees("a: f\"{x} of {y.z:?}\";\nb: f\"{{{n}}} and {m:>4}\";\nc: f\"plain\";\nd: f\"{text}\";\ne: f\"{template} {values:?}\";\n");
    // (an escape in a hole's code, as written inside the text: `\"` is a `"` there)
    agrees("a: f\"{c.old or \\\"nothing\\\"} to {c.new}\";\nb: f\"{left} {match left { 1 => \\\"item\\\", _ => \\\"items\\\" }} left\";\n");
    agrees("c: f\"{(join: { parts: xs, by: \\\", \\\" }).text} and {y}\";\n");
    // (a width or precision written with a name: its value after the holes' in `values`)
    agrees("d: f\"[{n * 100 / total:>w$}%]\";\ne: f\"{a:w$.p$} {b:>w$} {text:p$}\";\n");
    // (a spec as Rust writes it: a fill that is a space is not written, an empty spec is `{}`)
    agrees("f: f\"{x: >5}|{y:}|{z: <w$}\";\n");
    // (a text with holes going on after a `\\` at a line's end, a hole after it)
    agrees("g: f\"one {a} \\\n        two {b:?}\";\n");
    agrees("extern Order;\nextern Token = super::helpers::Token;\nextern total: fn ([Order; _], Int32) => Int32;\n");
}

#[test]
fn include_and_places_on_later_lines() {
    // (a list of files read as one, as the prelude includes the program)
    agrees("include [\"main.graph\", \"tuning.graph\"] as main;\ninclude [\"a.graph\"];\n");
    agrees("include \"other.graph\" as o;\n\nPoint: {\n    x: Int32,\n    y: Int32,\n    sum: x\n        + y,\n};\n");
}

/// The programs of the repository `parse.graph` reads as the Rust parser does (each a path
/// from the root).
const AGREE: &[&str] = &[
    "examples/tour/01_hello.graph",
    "examples/tour/02_narrowing.graph",
    "examples/tour/03_structs.graph",
    "examples/tour/05_for.graph",
    "examples/tour/06_match.graph",
    "crates/graph-compiler/examples/lex.graph",
    "crates/graph-compiler/src/book/events.graph",
    "crates/graph/examples/sensor/sensor.graph",
    "crates/graph/tests/programs/events/alarm.graph",
    "crates/graph/tests/programs/order.graph",
    "crates/graph/tests/include_modules/held.graph",
];

#[test]
fn programs_of_the_repository() {
    for f in AGREE {
        let text = std::fs::read_to_string(root().join(f)).unwrap();
        if let Err(e) = agree(&text) {
            panic!("{f}: {e}");
        }
    }
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut es: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    es.sort();
    for p in es {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|e| e == ext) {
            out.push(p);
        }
    }
}

/// Every program text the converter's test reads: the repository's `.graph` files and the
/// book's ```graph blocks, each with where it is.
fn texts() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut gs = Vec::new();
    files(&root(), "graph", &mut gs);
    for g in gs {
        let name = g.strip_prefix(root()).unwrap_or(&g).display().to_string();
        out.push((name, std::fs::read_to_string(&g).unwrap()));
    }
    let mut mds = Vec::new();
    files(&root().join("book/src"), "md", &mut mds);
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
                let body: String =
                    lines[start..j].iter().map(|l| format!("{}\n", l.get(indent..).unwrap_or(l.trim_start()))).collect();
                let name = md.strip_prefix(root()).unwrap_or(&md).display().to_string();
                out.push((format!("{name}:{}", start + 1), body));
                i = j;
            }
            i += 1;
        }
    }
    out
}

mod slow {
    use super::*;

    /// The budgets a long text needs (the prelude is many more steps than a program the
    /// budget is made for; the memory guard still holds).
    fn long_budgets() {
        for (k, v) in [("GRAPH_MAX_STEPS", "2000000000"), ("GRAPH_MAX_TERMS", "40000000"), ("GRAPH_MAX_STRUCTS", "40000000")] {
            if std::env::var(k).is_err() {
                std::env::set_var(k, v);
            }
        }
    }

    /// The fixpoint (DESIGN_TYPES §7, "Bootstrapping"): `parse.graph` reads its own text as
    /// the Rust parser reads it, statement for statement and node for node.
    #[test]
    #[ignore = "slow: the full tier"]
    fn parse_graph_reads_itself() {
        if !crate::support::in_own_process("parse_graph::slow::parse_graph_reads_itself") {
            return;
        }
        long_budgets();
        let text = std::fs::read_to_string(root().join("crates/graph-compiler/src/book/parse.graph")).unwrap();
        match agree(&text) {
            Ok(n) => println!("parse.graph reads itself as the Rust parser does ({n} statements)"),
            Err(e) => panic!("parse.graph reading itself differs from the Rust parser: {e}"),
        }
    }

    /// What `parse.graph` costs reading the prelude (DESIGN_OPTIMIZER §12), one file at a time
    /// (`graphlang.graph`, each file of `prelude/` and the postlude): each within a ceiling of
    /// steps (the evaluator's own count, the same on every machine and build), and all of them
    /// within a ceiling of time (generous: the machine may be busy). A change to the evaluator
    /// or to `parse.graph` that makes a file cost more than the ceiling fails here; one that
    /// makes it cost less lowers the ceiling (IMPLEMENTATION_LOG, "The evaluator's cost: by
    /// design"). The prelude as one file: 71.3 million steps on branch `eval-speed` (100.1
    /// million before it), 39.5 million on branch `eval-core-1`. Read a file at a time since
    /// branch `prelude-split`: the largest file is about a fifth of the prelude. Branch
    /// `eval-core-2` measured the largest, `prelude/operators.graph`, at 10.3 million steps
    /// (10.4 million before it), and branch `eval-core-3` at 7.6 million, so the ceiling is 9
    /// million a file. The time ceiling is about four times the debug test's 14.5 s.
    #[test]
    #[ignore = "slow: the full tier"]
    fn parse_graph_reads_the_prelude_within_its_cost() {
        if !crate::support::in_own_process("parse_graph::slow::parse_graph_reads_the_prelude_within_its_cost") {
            return;
        }
        const MAX_STEPS: &str = "9000000";
        const MAX_SECONDS: u64 = 60;
        std::env::set_var("GRAPH_MAX_STEPS", MAX_STEPS);
        for (k, v) in [("GRAPH_MAX_TERMS", "40000000"), ("GRAPH_MAX_STRUCTS", "40000000")] {
            std::env::set_var(k, v);
        }
        let t0 = std::time::Instant::now();
        let mut all = 0;
        for (path, text) in graph_compiler::book::library::LIBRARY_FILES {
            if matches!(path, "events.graph" | "parse.graph" | "tooling.graph") {
                continue;
            }
            let src = format!("n_: (parse: {{ text: {}, path: {path:?} }}).statements.len;\n", literal(text));
            let t = std::time::Instant::now();
            let p = graph_compiler::Source::text(&src)
                .evaluate()
                .unwrap_or_else(|e| panic!("parse.graph on {path} went past {MAX_STEPS} steps or failed: {e}"));
            let n = p.show("n_").unwrap();
            println!("parse.graph read {path} ({n} statements) in {:.1} s", t.elapsed().as_secs_f64());
            all += n.parse::<usize>().unwrap_or_else(|_| panic!("{path} read as {n} statements"));
        }
        let took = t0.elapsed();
        println!("parse.graph read the prelude ({all} statements) in {:.1} s", took.as_secs_f64());
        assert!(all > 200, "the prelude read as {all} statements");
        assert!(took.as_secs() <= MAX_SECONDS, "parse.graph on the prelude took {:.1} s, past {MAX_SECONDS} s", took.as_secs_f64());
    }

    /// Every program the converter's test reads, through `parse.graph`: how many it reads as
    /// the Rust parser does (printed), and every one of `AGREE` among them.
    #[test]
    #[ignore = "slow: the full tier"]
    fn parse_graph_coverage() {
        if !crate::support::in_own_process("parse_graph::slow::parse_graph_coverage") {
            return;
        }
        long_budgets();
        let only = std::env::var("PARSE_GRAPH_ONLY").ok();
        // (every text, the prelude's 123,000 chars among them, since branch `parser-speed-2`:
        // IMPLEMENTATION_LOG, "The parser's speed and memory, round 2"; `PARSE_GRAPH_MAX_CHARS`
        // leaves the longer ones out)
        let longest: usize = std::env::var("PARSE_GRAPH_MAX_CHARS").ok().and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
        let (mut same, mut refused, mut differ, mut long) = (0, 0, Vec::new(), 0);
        let mut statements = 0;
        for (name, text) in texts() {
            if only.as_deref().is_some_and(|o| !name.contains(o)) {
                continue;
            }
            if text.chars().count() > longest {
                long += 1;
                println!("long    {name} ({} chars)", text.chars().count());
                continue;
            }
            match agree(&text) {
                Ok(n) => {
                    same += 1;
                    statements += n;
                    println!("same    {name} ({n} statements)");
                }
                Err(e) if e == "the Rust parser refuses it" => refused += 1,
                Err(e) => {
                    println!("differ  {name}: {}", e.lines().next().unwrap_or(""));
                    differ.push((name, e));
                }
            }
        }
        println!(
            "parse.graph reads {same} programs as the Rust parser does ({statements} statements); {} differ; {refused} the Rust parser refuses; {long} longer than {longest} chars not read",
            differ.len()
        );
        for f in AGREE {
            assert!(!differ.iter().any(|(n, _)| n == f), "{f} is in AGREE but differs");
        }
        // (every program the Rust parser reads is read alike, since branch `parser-speed-2`)
        assert!(
            differ.is_empty(),
            "parse.graph reads these unlike the Rust parser:\n{}",
            differ.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("\n")
        );
    }
}
