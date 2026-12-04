//! The tools written in the language (`tooling.graph`, in the library; DESIGN_TYPES §8): the
//! names and scopes of a file read from its text as data (`tool_names`), checked against the
//! compiler's own lookup (`definition::noted_uses`, what `Ev::meaning` found for each name the
//! compile read), name for name; diagnostics found from the text alone; the check of one
//! definition; going to a definition and to its references.
//!
//! A file's text is given as the converter's data (`graph_syntax::book::data`), which the
//! parser written in the language gives too (`parse_graph.rs` checks the two agree). What a
//! file sees around it is the library's outline (`tool_outline` of each of its files), worked
//! out in the language once for the test binary and written as the language writes it.

use graph_compiler::book::definition::{noted_uses, File, Kind};
use graph_compiler::book::include::Files;
use graph_syntax::book::data::text_data;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A text's statements as data, written in the language.
fn statements(text: &str, path: &str) -> String {
    text_data(text, path).unwrap().get("statements").unwrap().text()
}

/// The library's outline (`tool_outline` of each of its files), worked out in the language
/// once and written as the language writes it: what a program's names are looked for in
/// after its own.
fn library_outline() -> &'static str {
    static OUTLINE: OnceLock<String> = OnceLock::new();
    OUTLINE.get_or_init(|| {
        // (`TOOL_OUTLINE_CACHE` names a file to keep it in between runs, while working on the
        // tools: the library's outline does not change unless the library does)
        let cache = std::env::var("TOOL_OUTLINE_CACHE").ok();
        if let Some(text) = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok()) {
            return text;
        }
        let made = outline_of_the_library();
        if let Some(c) = cache {
            let _ = std::fs::write(c, &made);
        }
        made
    })
}

/// The library's outline, worked out (`graph_compiler::book::tooling`, as a host works it out).
fn outline_of_the_library() -> String {
    graph_compiler::book::tooling::library_outline().unwrap_or_else(|e| panic!("the library's outline: {e}"))
}

/// What the test asks of the language about each use: one line each, `line:col name up
/// what`, `what` being `-` (nothing), `set`, or the kind and each place `path:line:col`.
const REPORT: &str = r#"
report_place_: { p: ToolPlace, value: Str: f"{p.path}:{p.place.lo.line}:{p.place.lo.col}" };
report_places_: { d: ToolDef, value: Str: (join: { parts: [(report_place_: { p }).value for p in d.places], by: " " }).text };
report_def_: { d: ToolDef | None, value: Str: match d {
    None => "-",
    x: ToolDef => match x.kind {
        ToolLanguageSet => "set",
        ToolTopName     => f"top {(report_places_: { d: x }).value}",
        ToolFieldName   => f"field {(report_places_: { d: x }).value}",
        _               => f"local {(report_places_: { d: x }).value}",
    },
} };
report_use_: { u: ToolUse, value: Str: f"{u.place.lo.line}:{u.place.lo.col} {u.name} {u.up} {(report_def_: { d: u.def }).value}" };
"#;

/// One name read, as the comparison sees it: what it means (`-`, `set`, `top`, `field`,
/// `local`) and the places of its definition in the file (line, column from 1), and whether
/// it has places in other files.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Meant {
    what: String,
    here: BTreeSet<(usize, usize)>,
    elsewhere: bool,
}

/// Each name `tool_names` says `text` reads: (line, column from 1, name) and what it means.
fn mine(text: &str) -> Result<Vec<((usize, usize), String, Meant)>, String> {
    let src = format!(
        "{REPORT}outside_: [ToolEntry; _]: {};\nuses_: (tool_names: {{ path: \"f.graph\", statements: {}, outside: outside_ }}).uses;\n\
         report_: (join: {{ parts: [(report_use_: {{ u }}).value for u in uses_], by: \"\\n\" }}).text;\n",
        library_outline(),
        statements(text, "f.graph")
    );
    let p = graph_compiler::Source::text(&src).evaluate().map_err(|e| format!("tool_names does not build: {e}"))?;
    let shown = p.show("report_").map_err(|e| format!("tool_names: {e}"))?;
    let report = unquote(&shown);
    let mut out = Vec::new();
    for line in report.lines().filter(|l| !l.is_empty()) {
        let mut parts = line.split(' ');
        let at = parts.next().unwrap();
        let (l, c) = at.split_once(':').unwrap();
        let name = parts.next().unwrap().to_string();
        let _up = parts.next().unwrap();
        let what = parts.next().unwrap().to_string();
        let mut here = BTreeSet::new();
        let mut elsewhere = false;
        // (a field with no place, a member every struct has: `field` and nothing after it)
        for pl in parts.filter(|p| !p.is_empty()) {
            let mut f = pl.rsplitn(3, ':');
            let col: usize = f.next().unwrap().parse().unwrap();
            let line: usize = f.next().unwrap().parse().unwrap();
            if f.next().unwrap() == "f.graph" {
                here.insert((line, col));
            } else {
                elsewhere = true;
            }
        }
        out.push(((l.parse().unwrap(), c.parse().unwrap()), name, Meant { what, here, elsewhere }));
    }
    Ok(out)
}

/// A text shown by the language, unquoted.
fn unquote(s: &str) -> String {
    let inner = &s[1..s.len() - 1];
    let mut out = String::new();
    let mut cs = inner.chars();
    while let Some(c) = cs.next() {
        if c == '\\' {
            match cs.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Each name the compile of `text` read, as the compiler's own lookup found it.
fn theirs(text: &str) -> Result<Vec<((usize, usize), String, Meant)>, String> {
    let noted = noted_uses(text, Files::Refused)?;
    // (a Rust item named with `extern` is found outside every scope, where the compiler's
    // lookup notes no place; the text has its `extern`)
    let externs: Vec<(String, (usize, usize))> = graph_syntax::book::parse_program_str(text)
        .map(|p| {
            p.items
                .iter()
                .filter_map(|i| match i {
                    graph_syntax::book::Item::ExternType(e) => Some(&e.name),
                    graph_syntax::book::Item::ExternRustFn(e) => Some(&e.name),
                    _ => None,
                })
                .map(|n| (n.name.to_string(), (n.span.start().line, n.span.start().column + 1)))
                .collect()
        })
        .unwrap_or_default();
    Ok(noted
        .into_iter()
        .map(|u| {
            if let (Kind::Nothing, Some((_, at))) = (&u.definition.kind, externs.iter().find(|(n, _)| *n == u.name)) {
                return ((u.line, u.col + 1), u.name, Meant { what: "top".into(), here: [*at].into(), elsewhere: false });
            }
            let d = &u.definition;
            let what = match d.kind {
                Kind::Nothing => "-",
                Kind::Set => "set",
                Kind::Name => "top",
                Kind::Field => "field",
                Kind::Local => "local",
            };
            let here = d.places.iter().filter(|p| p.file == File::Program).map(|p| (p.line, p.col + 1)).collect();
            let elsewhere = d.places.iter().any(|p| p.file != File::Program);
            ((u.line, u.col + 1), u.name, Meant { what: what.into(), here, elsewhere })
        })
        .collect())
}

/// Whether `tool_names` (`m`) means what the compiler (`t`) found: the same kind, and the
/// places of the definition `m` names among `t`'s. The compiler names the field of the value
/// it was working out when it read the name, so a statement elsewhere that narrows that value
/// (`k: Room: { w: 3 }`) is one of its places too; the text names the field of the braces the
/// name is written in, whatever value they describe.
fn same_meaning(m: &Meant, t: &Meant) -> bool {
    // (the name of the value being defined, `r` of `Room: r: { … }`: the compiler places a
    // name a pattern made by the syntax around, which has no scope for it)
    if m.what == "local" && t.what == "local" && t.here.is_empty() && !t.elsewhere {
        return true;
    }
    m.what == t.what
        && m.here.is_subset(&t.here)
        && (t.here.is_empty() || !m.here.is_empty() || m.elsewhere)
        && (m.elsewhere == t.elsewhere || (t.elsewhere && !m.here.is_empty()))
}

/// How `tool_names` reads `text` against the compiler: the number of names compared, or each
/// difference.
fn agree(text: &str) -> Result<usize, String> {
    let theirs = theirs(text)?;
    let mine = mine(text)?;
    let mut differ = Vec::new();
    for (at, name, t) in &theirs {
        match mine.iter().find(|(a, n, _)| a == at && n == name) {
            None => differ.push(format!("{}:{} `{name}`: not read by tool_names; the compiler: {t:?}", at.0, at.1)),
            Some((_, _, m)) if !same_meaning(m, t) => {
                differ.push(format!("{}:{} `{name}`:\n    tool_names: {m:?}\n    compiler:   {t:?}", at.0, at.1))
            }
            _ => {}
        }
    }
    if differ.is_empty() {
        Ok(theirs.len())
    } else {
        Err(differ.join("\n"))
    }
}

#[track_caller]
fn agrees(text: &str) {
    if let Err(e) = agree(text) {
        panic!("tool_names and the compiler differ:\n{e}\n--- text ---\n{text}");
    }
}

// ---------------------------------------------------------------- names and scopes

#[test]
fn names_of_files_and_braces() {
    agrees("Room: { w: Int32, h: Int32, area: w * h };\nk: Room: { w: 3, z: area + h };\nn: k.z + k.area;\n");
    // a field of the left of `:` is a name only in the braces on its right
    agrees("Base: { n: Int32, twice: n * 2 };\nC: Base: { n: 1, next: twice + 1 };\n");
    // pieces of one definition share their names
    agrees("Rect: { w: Int32, h: Int32 };\nRect: { area: w * h };\nr: Rect: { w: 2, h: 3 };\nz: r.area;\n");
    // `^` and `{ x }`
    agrees("v: 4;\nbox: { v: Int32, r: v + 1 };\nouter: { v: Int32, out: (box: { v }).r, up: ^v };\nfive: (outer: { v: 4 }).out;\n");
}

#[test]
fn names_of_patterns() {
    agrees("limit: 10;\nn: 12;\nx: match n { limit => 0, m: > 5 => m + limit, _ => 1 };\n");
    agrees("xs: [1, 2, 3];\nys: [x * 2 for x in xs];\nzs: [a + b for a in xs for b in ys];\n");
    agrees("p: { x: 1, y: 2 };\nks: [k for [k, _] in p.fields];\nvs: [v for [_, v] in p.fields];\n");
    agrees("pair: [1, 2];\n[one, two]: pair;\nt: one + two;\n");
    agrees("Odd: id;\nv: Int32 | Odd;\nw: match v { Odd => 0, n: Int32 => n };\n");
    // a name said twice in one pattern, or made in two `in` parts of one `for`, is one name
    // with both places (units.graph's `dims[k for [k, x] in … for [k, y] in …]: x + y`)
    agrees("xs: [[1, 1], [1, 2]];\nys: [a for [a, a] in xs];\n");
    agrees("p: { x: 1 };\nq: { x: 2 };\nc[k for [k, v] in p.fields for [k, w] in q.fields]: v + w;\n");
    let m = mine("p: { x: 1 };\nq: { x: 2 };\nc[k for [k, v] in p.fields for [k, w] in q.fields]: v + w;\n").unwrap();
    let (_, _, k) = m.iter().find(|(at, n, _)| *at == (3, 3) && n == "k").expect("the key's `k`");
    assert_eq!(k.here, [(3, 10), (3, 33)].into(), "{k:?}");
}

#[test]
fn self_is_a_field_of_every_braces() {
    // a member every struct has (the prelude's `(s: {}).self: s;`): a field with no place in
    // the file, in every braces; `^self` the one around; in `{ ..self, … }` the value copied
    agrees("Room: { w: Int32, h: Int32, area: self.w * self.h, inner: { up: ^self.w, me: self } };\nk: Room: { w: 3, h: 4 };\na: k.area;\n");
    agrees("Log: { events: List, before: { ..self, events: self.events[1..] } };\n");
    agrees("Budget: { limit: Int, fields[k: r\".*_cost\"]: Int: <= limit };\n");
}

/// The book's example ("The program's text as data", "Reading names"): the names of a text
/// read by the parser written in the language.
#[test]
fn the_books_example() {
    let src = "read: (tool_names: {\n    path:       \"f.graph\",\n    statements: (parse: { text: \"area: w * h;\\nw: 3;\\n\", path: \"f.graph\" }).statements,\n    outside:    [],\n});\n\
               first: read.uses[0].name;\nthere: read.uses[0].def.places[0].place.lo;\nnone:  read.uses[1].def;\n";
    let p = graph_compiler::Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.show("first").unwrap(), "\"w\"");
    assert_eq!(p.show("there").unwrap(), "{ col: 1, line: 2 }");
    assert_eq!(p.show("none").unwrap(), "None");
}

/// The programs of the repository `tool_names` reads as the compiler does (each a path from
/// the root).
const AGREE: &[&str] = &[
    "examples/tour/01_hello.graph",
    "examples/tour/02_narrowing.graph",
    "examples/tour/03_structs.graph",
    "examples/tour/04_lists.graph",
    "examples/tour/05_for.graph",
    "examples/tour/06_match.graph",
    "examples/tour/07_self.graph",
    "examples/tour/08_operators.graph",
    "examples/tour/09_texts.graph",
    "examples/tour/10_rust.graph",
    "crates/graph/tests/include_modules/held.graph",
    "crates/graph/tests/programs/events/counter.graph",
    // (each of these went past the evaluator's 20,000,000 steps before the walk a `[…, ..xs,
    // …]` is short for read its parts once: IMPLEMENTATION_LOG, "eval-cost-3")
    "crates/graph/tests/programs/events/readout.graph",
    "crates/graph/tests/programs/events/alarm.graph",
    "crates/graph/tests/programs/order.graph",
    "crates/graph-compiler/examples/lex.graph",
    "crates/graph-html/notebook.graph",
    "crates/graph-embedded-gui/display.graph",
    "crates/graph-web/examples/inputs.graph",
    // (a name two `in` parts of one `for` make: one name with both places, branch `eval-gaps-2`)
    "crates/graph/examples/units/units.graph",
    // (within the budget since branch `eval-gaps-2`: 15.9 million steps)
    "crates/graph-html/html.graph",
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

// ---------------------------------------------------------------- diagnostics

/// One diagnostic as `cargo graph lint` prints it: code, line, column, message, help.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Told {
    code: String,
    line: usize,
    col: usize,
    message: String,
    help: Option<String>,
}

/// What `tool_diagnostics` says of `text`.
fn diagnostics(text: &str) -> Result<Vec<Told>, String> {
    let src = format!(
        "outside_: [ToolEntry; _]: {};\ntold_: (tool_diagnostics: {{ path: \"program.graph\", statements: {}, outside: outside_ }}).value;\n\
         lines_: [f\"{{d.code}}\\t{{d.place.lo.line}}\\t{{d.place.lo.col}}\\t{{d.message}}\\t{{d.help or \\\"\\\"}}\" for d in told_];\n\
         report_: (join: {{ parts: lines_, by: \"\\n\" }}).text;\n",
        library_outline(),
        statements(text, "program.graph")
    );
    let p = graph_compiler::Source::text(&src).evaluate().map_err(|e| format!("tool_diagnostics does not build: {e}"))?;
    let shown = p.show("report_").map_err(|e| format!("tool_diagnostics: {e}"))?;
    Ok(unquote(&shown)
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Told {
                code: f[0].into(),
                line: f[1].parse().unwrap(),
                col: f[2].parse().unwrap(),
                message: f[3].into(),
                help: (!f[4].is_empty()).then(|| f[4].to_string()),
            }
        })
        .collect())
}

/// The error corpus of `cargo graph lint` (`crates/cargo-graph/tests/error_corpus.txt`): each
/// program, and what the lint prints for it.
fn corpus() -> Vec<(String, String, Vec<Told>)> {
    let text = std::fs::read_to_string(root().join("crates/cargo-graph/tests/error_corpus.txt")).unwrap();
    let mut out = Vec::new();
    for case in text.split("\n## ").skip(1) {
        let (name, rest) = case.split_once('\n').unwrap();
        let mut program = String::new();
        let mut told = Vec::new();
        let mut lines = rest.lines().peekable();
        let mut in_program = true;
        while let Some(l) = lines.next() {
            let head = l.starts_with("error[") || l.starts_with("warning[");
            if head {
                in_program = false;
                let code = l[l.find('[').unwrap() + 1..l.find(']').unwrap()].to_string();
                let message = l[l.find("]: ").unwrap() + 3..].to_string();
                let at = lines.next().unwrap_or("");
                let at = at.trim().trim_start_matches("--> program.graph:");
                let (line, col) = at.split_once(':').unwrap_or(("0", "0"));
                let mut help = None;
                while let Some(n) = lines.peek() {
                    if n.starts_with("error[") || n.starts_with("warning[") {
                        break;
                    }
                    if let Some(h) = n.trim().strip_prefix("= help: ") {
                        help = Some(h.to_string());
                    }
                    lines.next();
                }
                told.push(Told { code, line: line.parse().unwrap_or(0), col: col.parse().unwrap_or(0), message, help });
            } else if in_program {
                program.push_str(l);
                program.push('\n');
            }
        }
        out.push((name.to_string(), program.trim().to_string() + "\n", told));
    }
    out
}

/// The codes `tool_diagnostics` gives.
const TOLD_FROM_TEXT: &[&str] = &["E-NAME", "W-PATTERN-NEW-NAME"];

/// On the error corpus, where `tool_diagnostics` and `cargo graph lint` say something of the
/// same kind, they say the same: the code, the place, the message and the help. The lint stops
/// at a program's first error, so a diagnostic of `tool_diagnostics` the lint does not print
/// is not compared; each the lint prints of a code `tool_diagnostics` gives must be there,
/// but those listed in `NOT_FROM_TEXT`.
#[test]
fn diagnostics_say_what_the_lint_says() {
    // (the lint's because and help there come from what is around the name: `[e..]` is a
    // range in a list pattern, W-RANGE-MEMBER's matter)
    const NOT_FROM_TEXT: &[&str] = &["range where any rest was meant, its start not defined"];
    let mut compared = 0;
    let mut differ = Vec::new();
    for (name, program, told) in corpus() {
        // (the cases the lint tells something `tool_diagnostics` gives)
        if NOT_FROM_TEXT.contains(&name.as_str()) || !told.iter().any(|t| TOLD_FROM_TEXT.contains(&t.code.as_str())) {
            continue;
        }
        if text_data(&program, "program.graph").map_or(true, |d| d.get("errors").map_or(false, |e| e.text() != "[]")) {
            continue;
        }
        let mine = match diagnostics(&program) {
            Ok(m) => m,
            Err(e) => {
                differ.push(format!("{name}: {e}"));
                continue;
            }
        };
        for t in told.iter().filter(|t| TOLD_FROM_TEXT.contains(&t.code.as_str())) {
            compared += 1;
            if !mine.contains(t) {
                differ.push(format!("{name}: the lint says {t:?}\n    tool_diagnostics: {mine:?}"));
            }
        }
        for m in &mine {
            if let Some(t) = told.iter().find(|t| t.code == m.code && t.line == m.line && t.col == m.col) {
                if t != m {
                    differ.push(format!("{name}: {m:?}\n    the lint: {t:?}"));
                }
            }
        }
    }
    assert!(differ.is_empty(), "tool_diagnostics and the lint differ:\n{}", differ.join("\n"));
    assert!(compared >= 8, "only {compared} diagnostics compared");
}

// ---------------------------------------------------------------- checking one definition

/// After an edit to one statement of a file, the checks of the definitions that do not read
/// it are given the same values as before (each place is counted from its statement's `at`),
/// so they are the same checks: the programs worked out for the two versions of the file are
/// those of the first, and one more for each check the edit touched.
#[test]
fn an_edit_checks_again_only_what_it_touched() {
    let before = "w: 3;\nh: 4;\narea: w * h;\nlabel: \"room\";\n";
    let after = "w: 3;\nh: 5;\narea: w * h;\nlabel: \"room\";\n";
    let checks = |name: &str, text: &str| {
        format!(
            "{name}_: (tool_checks: {{ file: {{ path: \"f.graph\", statements: {}, outside: [] }} }}).value;\n\
             e{name}_: [c.check.errors for c in {name}_];\n",
            statements(text, "f.graph")
        )
    };
    let one = format!("{}names_: [c.name for c in a_];\nreads_: [[s.left.name for s in c.check.reads] for c in a_];\n", checks("a", before));
    let p = graph_compiler::Source::text(&one).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.show("names_").unwrap(), "[\"w\", \"h\", \"area\", \"label\"]");
    assert_eq!(p.show("reads_").unwrap(), "[[], [], [\"w\", \"h\"], []]");
    assert_eq!(p.show("ea_").unwrap(), "[[], [], [], []]");
    assert_eq!(p.programs_worked_out(), 4);
    // both versions: `h` and `area`, which reads it, are checked again; `w` and `label` are
    // the checks already made
    let both = format!("{}{}", checks("a", before), checks("b", after));
    let p = graph_compiler::Source::text(&both).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.show("eb_").unwrap(), "[[], [], [], []]");
    assert_eq!(p.programs_worked_out(), 6);
}

/// A definition's check says what building it says, at the place in the file.
#[test]
fn a_check_says_what_building_says() {
    let text = "x: 3;\nx: 4;\ny: z + 1;\nok: 1;\n";
    let src = format!(
        "c_: (tool_checks: {{ file: {{ path: \"f.graph\", statements: {}, outside: [] }} }}).value;\n\
         told_: [[f\"{{d.code}} {{d.place.lo.line}}:{{d.place.lo.col}}\" for d in c.check.errors] for c in c_];\n",
        statements(text, "f.graph")
    );
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    let told = p.show("told_").unwrap();
    assert!(told.starts_with("[[\"E-"), "{told}");
    assert!(told.contains("[\"E-NAME 3:4\"]"), "{told}");
    assert!(told.ends_with(", []]"), "{told}");
}

// ---------------------------------------------------------------- going to a definition

#[test]
fn definition_and_references() {
    let text = "Room: { w: Int32, h: Int32, area: w * h };\nk: Room: { w: 3, h: 4 };\nn: k.area + 1;\nm: k;\n";
    let src = format!(
        "file_: {{ path: \"f.graph\", statements: {}, outside: [] }};\n\
         at_k_: (tool_definition: {{ file: file_, at: {{ line: 3, col: 4 }} }}).value;\n\
         k_: at_k_.places[0].place.lo;\n\
         refs_: (tool_references: {{ file: file_, def: at_k_ }}).reads;\n\
         reads_: [r.lo for r in refs_];\n\
         defs_: [r.lo for r in (tool_references: {{ file: file_, def: at_k_ }}).defines];\n\
         at_w_: (tool_definition: {{ file: file_, at: {{ line: 1, col: 35 }} }}).value;\n\
         w_: [p.place.lo for p in at_w_.places];\n\
         none_: (tool_definition: {{ file: file_, at: {{ line: 1, col: 42 }} }}).value;\n",
        statements(text, "f.graph")
    );
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.show("k_").unwrap(), "{ col: 1, line: 2 }");
    assert_eq!(p.show("reads_").unwrap(), "[{ col: 4, line: 3 }, { col: 4, line: 4 }]");
    assert_eq!(p.show("defs_").unwrap(), "[{ col: 1, line: 2 }]");
    assert_eq!(p.show("w_").unwrap(), "[{ col: 9, line: 1 }]");
    assert_eq!(p.show("none_").unwrap(), "None");
}

// ---------------------------------------------------------------- the hover card

/// What the card says of a name: the sets it narrows, its definition on one line, its doc.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Card {
    sets: Vec<String>,
    definition: Option<String>,
    doc: Option<String>,
    /// The steps its value is narrowed through, the most general first, each with the fields
    /// it writes (in order of their names), the names it narrows as written (`from`) and the
    /// steps it narrows (`narrows`: the merged tree the Flow view draws).
    steps: Vec<(String, Vec<String>, Vec<String>, Vec<String>)>,
}

/// The names `text` writes at its top (each once, at its first statement), with where the
/// name is written (line, column from 1).
fn top_names(text: &str) -> Vec<(String, (usize, usize))> {
    let mut out: Vec<(String, (usize, usize))> = Vec::new();
    let Ok(p) = graph_syntax::book::parse_program_str(text) else { return out };
    for it in &p.items {
        if let graph_syntax::book::Item::Statement(st) = it {
            if let Some(n) = st.left.as_name() {
                if !out.iter().any(|(m, _)| *m == n.name) {
                    out.push((n.name.to_string(), (n.span.start().line, n.span.start().column + 1)));
                }
            }
        }
    }
    out
}

/// The right of the first statement of each name `text` writes at its top, as written.
fn rights_written(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let Ok(p) = graph_syntax::book::parse_program_str(text) else { return out };
    for it in &p.items {
        if let graph_syntax::book::Item::Statement(st) = it {
            if let (Some(n), Some(src)) = (st.left.as_name(), st.right.span.source_text()) {
                if !out.iter().any(|(m, _)| *m == n.name) {
                    out.push((n.name.to_string(), src));
                }
            }
        }
    }
    out
}

/// A shown `[Str; _]` as texts.
fn texts_of(shown: &str) -> Vec<String> {
    let inner = shown.trim().trim_start_matches('[').trim_end_matches(']').trim();
    if inner.is_empty() {
        return vec![];
    }
    inner.split(", ").map(unquote).collect()
}

/// A shown `Str | None`.
fn text_or_none(shown: &str) -> Option<String> {
    (shown != "None").then(|| unquote(shown))
}

/// What `tool_hover` says of each name `text` writes at its top, asked at the place it is
/// written, and the names the file's definitions give their values.
fn my_cards(text: &str, names: &[(String, (usize, usize))]) -> Result<Vec<Card>, String> {
    let mut src = format!(
        "outside_: [ToolEntry; _]: {};\nfile_: ToolFile: {{ path: \"f.graph\", statements: {}, outside: outside_ }};\ntext_: {text:?};\n\
",
        library_outline(),
        statements(text, "f.graph")
    );
    for (k, (_, (line, col))) in names.iter().enumerate() {
        src.push_str(&format!(
            "card{k}_: (tool_hover: {{ file: file_, text: text_, at: {{ line: {line}, col: {col} }} }}).value;\n\
             sets{k}_: card{k}_.sets;\ndefinition{k}_: card{k}_.definition;\ndoc{k}_: card{k}_.doc;\n\
             steps{k}_: [st.name for st in card{k}_.steps];\n\
             said{k}_: [(join: {{ parts: [x.name for x in st.said], by: \" \" }}).text for st in card{k}_.steps];\n\
             from{k}_: [(join: {{ parts: st.from, by: \" \" }}).text for st in card{k}_.steps];\n\
             narrows{k}_: [(join: {{ parts: st.narrows, by: \" \" }}).text for st in card{k}_.steps];\n"
        ));
    }
    let p = graph_compiler::Source::text(&src).evaluate().map_err(|e| format!("tool_hover does not build: {e}"))?;
    let show = |n: &str| p.show(n).map_err(|e| format!("tool_hover, {n}: {e}"));
    let mut cards = Vec::new();
    for k in 0..names.len() {
        let said = texts_of(&show(&format!("said{k}_"))?);
        let from = texts_of(&show(&format!("from{k}_"))?);
        let narrows = texts_of(&show(&format!("narrows{k}_"))?);
        let words = |t: &String| t.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        cards.push(Card {
            sets: texts_of(&show(&format!("sets{k}_"))?),
            definition: text_or_none(&show(&format!("definition{k}_"))?),
            doc: text_or_none(&show(&format!("doc{k}_"))?),
            steps: texts_of(&show(&format!("steps{k}_"))?)
                .into_iter()
                .zip(said)
                .zip(from.iter().zip(&narrows))
                .map(|((n, f), (a, b))| (n, sorted_words(&f), words(a), words(b)))
                .collect(),
        });
    }
    Ok(cards)
}

/// The words of `t` in order.
fn sorted_words(t: &str) -> Vec<String> {
    let mut w: Vec<String> = t.split_whitespace().map(str::to_string).collect();
    w.sort();
    w
}

/// What the compiler's card (`inspect.rs`: `narrowed_names`, `definition_text`, the flow of
/// the value) and the Docs view (`docs::file_docs`) say of each name.
fn their_cards(text: &str, names: &[(String, (usize, usize))]) -> Result<Vec<Card>, String> {
    let p = graph_compiler::Source::text(text).files(Files::Refused).evaluate().map_err(|e| format!("does not build: {e}"))?;
    let docs = graph_compiler::book::docs::file_docs(text)?;
    Ok(names
        .iter()
        .map(|(n, _)| Card {
            sets: p.narrowed_names(n),
            definition: p.definition_text(n),
            doc: docs.entries.iter().find(|e| e.name == *n).and_then(|e| e.doc.clone()),
            steps: p
                .inspect(n, &graph_compiler::book::inspect::Ask { level: 3, ..Default::default() })
                .map(|i| {
                    i.flow
                        .iter()
                        .map(|s| (s.place.owner.clone().unwrap_or_default(), sorted_words(&s.said.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" ")), s.from.clone(), s.narrows.clone()))
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect())
}

/// How `tool_hover` and the compiler's card say what each name of `text` is (its sets, its
/// definition, its doc, and the steps its value is narrowed through with the fields each
/// writes): the number of names compared, or each difference.
///
/// The definitions may differ in one way: where the compiler writes its tree (the text's chars
/// are not the tree's: `13..=19` is the tree `13..(19 + 1)`, a comment, a `,` before a closing
/// bracket), the card writes the text as written; it must then be the source's text.
fn cards_agree(text: &str) -> Result<usize, String> {
    let names = top_names(text);
    let mine = my_cards(text, &names)?;
    let theirs = their_cards(text, &names)?;
    let written = rights_written(text);
    let bare = |t: &str| -> String { t.trim_end_matches('…').chars().filter(|c| !c.is_whitespace() && *c != '(' && *c != ')').collect() };
    let as_written = |n: &str, m: &Card, t: &Card| -> bool {
        let Some(src) = written.iter().find(|(k, _)| k == n).map(|(_, w)| w) else { return false };
        let (Some(md), Some(td)) = (&m.definition, &t.definition) else { return false };
        m.sets == t.sets && m.doc == t.doc && m.steps == t.steps && bare(td) != bare(src) && (src.contains("//") || bare(src).starts_with(&bare(md)))
    };
    let differ: Vec<String> = names
        .iter()
        .zip(mine.iter().zip(&theirs))
        .filter(|((n, _), (m, t))| m != t && !as_written(n, m, t))
        .map(|((n, _), (m, t))| format!("`{n}`:\n    tool_hover: {m:?}\n    compiler:   {t:?}"))
        .collect();
    if differ.is_empty() {
        Ok(names.len())
    } else {
        Err(differ.join("\n"))
    }
}

#[test]
fn the_card_says_what_the_compilers_card_says() {
    let small = [
        "/// A room.\n///\n/// Two sides.\nRoom: { w: Int32, h: Int32, area: w * h };\n/// One more.\nRoom: { label: \"r\" };\nk: Room: { w: 3, h: 4 };\n",
        "Shape: { sides: Int32 };\nNamed: { name: Str };\nsq: Shape: Named: { sides: 4, name: \"square\" };\nhall: sq;\n",
        "Room: { w: Int32, h: Int32, area: self.w * self.h };\n/// the long one\nlong: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22];\n",
        "x: (1 + 2);  // three\ny: (1 + 2) * (3 + 4);\nz: {\n    a: 1,   // one\n    b: \"//\",\n};\n",
        MERGED,
    ];
    for text in small {
        if let Err(e) = cards_agree(text) {
            panic!("tool_hover and the compiler's card differ:\n{e}\n--- text ---\n{text}");
        }
    }
    for f in CARDS {
        let text = std::fs::read_to_string(root().join(f)).unwrap();
        if let Err(e) = cards_agree(&text) {
            panic!("{f}: tool_hover and the compiler's card differ:\n{e}");
        }
    }
}

/// Two lines of steps meeting in `sq`, one through a name that is no step (`Alias`).
const MERGED: &str = "Shape: { sides: Int32 };\nNamed: { name: Str };\nAlias: Shape;\nsq: Alias: Named: { sides: 4, name: \"square\" };\nbig: sq: { ..sq, label: \"big\" };\n";

/// The steps are a merged tree: each says the names it narrows as written (`from`) and the
/// steps it narrows (`narrows`), through a name that is no step.
#[test]
fn the_steps_are_a_merged_tree() {
    let names = top_names(MERGED);
    let cards = my_cards(MERGED, &names).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str| &cards[names.iter().position(|(m, _)| m == n).unwrap()];
    let steps = |n: &str| at(n).steps.iter().map(|(s, _, f, k)| format!("{s} from {} narrows {}", f.join(" "), k.join(" "))).collect::<Vec<_>>();
    assert_eq!(steps("sq"), ["Shape from  narrows ", "Named from  narrows ", "sq from Alias Named narrows Named Shape"]);
    assert_eq!(steps("big").last().map(String::as_str), Some("big from sq sq narrows sq"));
}

/// The programs of the repository whose cards are compared (`AGREE` as it was when the cards
/// were built: the cards of `notebook.graph`, read since by `tool_names` too, go past the
/// evaluator's 20,000,000 steps).
const CARDS: &[&str] = &[
    "examples/tour/01_hello.graph",
    "examples/tour/02_narrowing.graph",
    "examples/tour/03_structs.graph",
    "examples/tour/04_lists.graph",
    "examples/tour/05_for.graph",
    "crates/graph/tests/include_modules/held.graph",
    "crates/graph/tests/programs/events/counter.graph",
];

/// The card of a field, of a name of the library and of a set of the language.
#[test]
fn cards_of_fields_and_of_the_library() {
    let text = "Room: {\n    /// how wide\n    w: Int32,\n    h: Int32,\n    area: w * h,\n};\nn: (join: { parts: [\"a\"], by: \"\" }).text;\n";
    let src = format!(
        "file_: ToolFile: {{ path: \"f.graph\", statements: {}, outside: {} }};\ntext_: {text:?};\n\
         w_: (tool_hover: {{ file: file_, text: text_, at: {{ line: 5, col: 11 }} }}).value;\n\
         wdoc_: w_.doc;\nwdef_: w_.definition;\nwkind_: w_.def.kind;\n\
         j_: (tool_hover: {{ file: file_, text: text_, at: {{ line: 7, col: 6 }} }}).value;\n\
         jname_: j_.name;\njdoc_: j_.doc;\njplace_: j_.def.places[0].path;\n\
         i_: (tool_hover: {{ file: file_, text: text_, at: {{ line: 3, col: 9 }} }}).value;\n\
         ikind_: i_.def.kind;\nitests_: i_.tests;\n",
        statements(text, "f.graph"),
        library_outline()
    );
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.show("wdoc_").unwrap(), "\"how wide\"");
    assert_eq!(p.show("wdef_").unwrap(), "\"Int32\"");
    assert_eq!(p.show("wkind_").unwrap(), "ToolFieldName");
    assert_eq!(p.show("jname_").unwrap(), "\"join\"");
    assert!(p.show("jdoc_").unwrap().starts_with("\"The texts `parts`"), "{}", p.show("jdoc_").unwrap());
    assert_eq!(p.show("jplace_").unwrap(), "\"prelude/text.graph\"");
    assert_eq!(p.show("ikind_").unwrap(), "ToolTopName");
}

// ---------------------------------------------------------------- completion and the names of a file

#[test]
fn completion_and_symbols() {
    let text = "Room: { w: Int32, h: Int32, area: w * h };\nk: Room: { w: 3, h: 4 };\ntotal: k.area;\nn: tot + k.a;\n";
    let src = format!(
        "file_: ToolFile: {{ path: \"f.graph\", statements: {}, outside: {} }};\ntext_: {text:?};\n\
         after_dot_: [d.name for d in (tool_completion: {{ file: file_, text: text_, at: {{ line: 4, col: 13 }} }}).value];\n\
         begun_: [d.name for d in (tool_completion: {{ file: file_, text: text_, at: {{ line: 4, col: 7 }} }}).value];\n\
         none_: (tool_completion: {{ file: file_, text: text_, at: {{ line: 4, col: 4 }} }}).value;\n\
         int_: [d.name for d in (tool_completion: {{ file: file_, text: \"x: Int3\", at: {{ line: 1, col: 8 }} }}).value];\n\
         symbols_: [[y.name, y.tests, [f.name for f in y.field_defs]] for y in (tool_symbols: {{ file: file_ }}).value];\n\
         room_: (tool_symbols: {{ file: file_ }}).value[0].place;\n",
        statements(text, "f.graph"),
        library_outline()
    );
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.show("after_dot_").unwrap(), "[\"area\"]");
    assert_eq!(p.show("begun_").unwrap(), "[\"total\"]");
    assert_eq!(p.show("none_").unwrap(), "[]");
    assert_eq!(p.show("int_").unwrap(), "[\"Int32\"]");
    assert_eq!(
        p.show("symbols_").unwrap(),
        "[[\"Room\", false, [\"w\", \"h\", \"area\"]], [\"k\", false, [\"w\", \"h\"]], [\"total\", false, []], [\"n\", false, []]]"
    );
    assert_eq!(p.show("room_").unwrap(), "{ hi: { col: 42, line: 1 }, lo: { col: 1, line: 1 } }");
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

/// The repository's `.graph` files, each with where it is.
fn programs() -> Vec<(String, String)> {
    let mut gs = Vec::new();
    files(&root(), "graph", &mut gs);
    gs.into_iter()
        .map(|g| (g.strip_prefix(root()).unwrap_or(&g).display().to_string(), std::fs::read_to_string(&g).unwrap()))
        .collect()
}

mod slow {
    use super::*;

    /// Every `.graph` file of the repository the compiler builds alone: how many of the names
    /// its compile reads `tool_names` reads alike (printed), and every one of `AGREE` among
    /// them.
    #[test]
    #[ignore = "slow: the full tier"]
    fn names_coverage() {
        if !crate::support::in_own_process("tooling::slow::names_coverage") {
            return;
        }
        let only = std::env::var("TOOL_ONLY").ok();
        let (mut same, mut names, mut not_built, mut differ) = (0, 0, 0, Vec::new());
        for (name, text) in programs() {
            // (the library's own files are what every program sees around it)
            if only.as_deref().is_some_and(|o| !name.contains(o)) || name.starts_with("crates/graph-compiler/src/book/") {
                continue;
            }
            if theirs(&text).is_err() {
                not_built += 1;
                continue;
            }
            let t0 = std::time::Instant::now();
            match agree(&text) {
                Ok(n) => {
                    same += 1;
                    names += n;
                    println!("same    {name} ({n} names, {:?})", t0.elapsed());
                }
                Err(e) => {
                    println!("differ  {name}: {}", e.lines().next().unwrap_or(""));
                    differ.push((name, e));
                }
            }
        }
        println!(
            "tool_names reads {same} programs as the compiler does ({names} names); {} differ; {not_built} do not build alone",
            differ.len()
        );
        for f in AGREE {
            assert!(!differ.iter().any(|(n, _)| n == f), "{f} is in AGREE but differs");
        }
    }
}

#[test]
#[ignore]
fn scratch() {
    let text = std::env::var("TOOL_TEXT").unwrap_or_else(|_| {
        std::fs::read_to_string(root().join(std::env::var("TOOL_FILE").unwrap())).unwrap()
    });
    let _ = library_outline();
    let t0 = std::time::Instant::now();
    let m = mine(&text).map(|m| m.len());
    println!("tool_names: {m:?} uses, {:?}", t0.elapsed());
    if let Ok(n) = std::env::var("TOOL_PROFILE") {
        let (total, top) = graph_compiler::book::field_profile_take(n.parse().unwrap_or(40));
        println!("fields worked out: {total}");
        for (k, n) in top {
            println!("  {n:>9} {k}");
        }
    }
    if std::env::var("TOOL_ALL").is_ok() {
        println!("tool_names: {:#?}\ncompiler: {:#?}", mine(&text), theirs(&text));
    }
    let t0 = std::time::Instant::now();
    match agree(&text) {
        Ok(n) => println!("agree on {n}"),
        Err(e) => println!("{e}"),
    }
    println!("{:?}", t0.elapsed());
}

/// (while working on the tools) `TOOL_SRC`, with `st_` the statements of `TOOL_FILE`: the
/// time it takes and each name of `TOOL_SHOW`.
#[test]
#[ignore]
fn bench() {
    let text = std::fs::read_to_string(root().join(std::env::var("TOOL_FILE").unwrap())).unwrap();
    let src = format!(
        "outside_: [ToolEntry; _]: {};\nst_: {};\n{}\n",
        library_outline(),
        statements(&text, "f.graph"),
        std::env::var("TOOL_SRC").unwrap()
    );
    let t0 = std::time::Instant::now();
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}"));
    println!("built {:?}", t0.elapsed());
    for n in std::env::var("TOOL_SHOW").unwrap().split(',') {
        let t0 = std::time::Instant::now();
        let v = p.show(n).unwrap_or_else(|e| format!("{e}"));
        println!("{n} = {} ({:?})", v.chars().take(200).collect::<String>(), t0.elapsed());
        if std::env::var("TOOL_PROFILE").is_ok() {
            let (total, top) = graph_compiler::book::field_profile_take(8);
            println!("    fields worked out: {total}; {top:?}");
        }
    }
    if let Ok(n) = std::env::var("TOOL_PROFILE") {
        let (total, top) = graph_compiler::book::field_profile_take(n.parse().unwrap_or(40));
        println!("fields worked out: {total}");
        for (k, n) in top {
            println!("  {n:>9} {k}");
        }
    }
}

