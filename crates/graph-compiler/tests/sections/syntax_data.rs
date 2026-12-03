//! The program's text as data (the prelude's `Syntax…` forms; DESIGN_TYPES §6): a file's text
//! as values of those forms, made by the converter from the parser's tree
//! (`graph_syntax::book::data`), and the `program` such a file means, which is what including
//! the file gives.

use crate::support::*;
use graph_compiler::book::include::Files;
use graph_syntax::book::data::text_data;

/// The value at `path`, or the error's code: what both ways of reading a file are compared by.
fn outcome(p: &graph_compiler::book::BookProgram, path: &str) -> String {
    match p.show(path) {
        Ok(v) => v,
        Err(e) => format!("error {}: {}", e.code, e.message),
    }
}

/// The names a file defines at its top, in order.
fn names(text: &str) -> Vec<String> {
    let p = graph_syntax::book::parse_program_str(text).unwrap();
    let mut out = Vec::new();
    for s in p.statements() {
        if let Some(n) = s.left.as_name() {
            if !out.iter().any(|q: &String| *q == n.name) {
                out.push(n.name.to_string());
            }
        }
    }
    out
}

/// A program that holds `text` as data (`f`), and its `program` read by the names of the
/// file, against the same file included (`m`): the same value for each name.
fn program_is_the_included_file(text: &'static str) {
    let data = text_data(text, "f.graph").unwrap().text();
    let files: &'static [(&'static str, &'static str)] = Box::leak(Box::new([("f.graph", text)]));
    let mut src = format!("include \"f.graph\" as included_;\nas_data_: {data};\n");
    let asked = names(text);
    for (i, n) in asked.iter().enumerate() {
        src.push_str(&format!("by_data{i}: as_data_.program.{n};\nincluded{i}: included_.{n};\n"));
    }
    let p = graph_compiler::Source::text(&src)
        .files(Files::Given(files))
        .evaluate()
        .unwrap_or_else(|e| panic!("does not build: {e}\n--- file ---\n{text}"));
    for (i, n) in asked.iter().enumerate() {
        let (a, b) = (outcome(&p, &format!("by_data{i}")), outcome(&p, &format!("included{i}")));
        assert_eq!(a, b, "`{n}` of the file's `program` and of the file included\n--- file ---\n{text}");
    }
}

/// Each of `asked` (an expression) of the program `src`, as the language writes it.
fn values(src: &str, asked: &[&str]) -> Vec<String> {
    let mut full = src.to_string();
    for (i, q) in asked.iter().enumerate() {
        full.push_str(&format!("q{i}: {q};\n"));
    }
    let p = program(&full);
    (0..asked.len()).map(|i| p.show(&format!("q{i}")).unwrap_or_else(|e| panic!("{}: {e}", asked[i]))).collect()
}

#[test]
fn a_file_as_data() {
    let src = format!("f: {};\n", text_data("area: w * h;\nw: 3;\nh: 4;\n", "f.graph").unwrap().text());
    let asked = [
        ("f.path", "\"f.graph\""),
        ("f.statements.len", "3"),
        ("f.statements[0] is SyntaxStatement", "true"),
        ("f.statements[0].left.name", "\"area\""),
        ("f.statements[0].right.op", "\"*\""),
        ("f.statements[0].right is SyntaxOp", "true"),
        ("f.statements[0].right is SyntaxExpr", "true"),
        ("f.statements[0].right is SyntaxName", "false"),
        ("f.statements[0].right.left.name", "\"w\""),
        ("f.statements[0].right.id == SyntaxOp.id", "true"),
        ("match f.statements[0].right { n: SyntaxName => n.name, o: SyntaxOp => o.op }", "\"*\""),
        // places counted from the statement's `at`, and in the file through `from`
        ("f.statements[1].at", "{ col: 1, line: 2 }"),
        ("f.statements[0].right.right.place.lo", "{ col: 10, line: 0 }"),
        ("(place_from: { place: f.statements[2].right.place, at: f.statements[2].at }).value", "{ hi: { col: 5, line: 3 }, lo: { col: 4, line: 3 } }"),
        ("f.errors", "[]"),
    ];
    let got = values(&src, &asked.map(|(q, _)| q));
    for ((q, want), got) in asked.iter().zip(got) {
        assert_eq!(&got, want, "{q}");
    }
}

#[test]
fn a_text_the_parser_refuses_is_a_file_with_its_error() {
    let src = format!("f: {};\n", text_data("a: (1 + ;\n", "f.graph").unwrap().text());
    let asked = [
        ("f.statements", "[]"),
        ("f.errors.len", "1"),
        ("f.errors[0].code", "\"E-SYNTAX\""),
        ("f.errors[0].severity", "SyntaxError"),
    ];
    let got = values(&src, &asked.map(|(q, _)| q));
    for ((q, want), got) in asked.iter().zip(got) {
        assert_eq!(&got, want, "{q}");
    }
}

#[test]
fn the_program_of_a_file_is_the_file_included() {
    program_is_the_included_file("area: w * h;\nw: 3;\nh: 4;\n");
    program_is_the_included_file(
        "Point: { x: Int32, y: Int32 };\np: Point: { x: 1, y: 2 };\ntotal: p.x + p.y;\nxs: [n * 2 for n in 0..4];\n\
         big: match total { > 2 => \"big\", _ => \"small\" };\nTag: id;\nt: Tag;\n",
    );
}

/// The examples of the tour that include no other file, each as data, mean what they mean
/// included.
#[test]
fn the_tour_as_data_means_the_tour() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tour");
    let mut n = 0;
    for f in ["01_hello.graph", "02_narrowing.graph", "03_structs.graph", "05_for.graph", "06_match.graph"] {
        let text: &'static str = Box::leak(std::fs::read_to_string(dir.join(f)).unwrap().into_boxed_str());
        if text.contains("include ") || text.contains("extern ") {
            continue;
        }
        program_is_the_included_file(text);
        n += 1;
    }
    assert_eq!(n, 5);
}

/// The same statements mean one program, whatever the file's path.
#[test]
fn two_files_with_the_same_statements_are_one_program() {
    let d = text_data("x: 1 + 1;\n", "a.graph").unwrap().text();
    let e = text_data("x: 1 + 1;\n", "b.graph").unwrap().text();
    let src = format!("a: {d};\nb: {e};\nsame: a.program.x == b.program.x;\nx: a.program.x;\n");
    shows(&src, "x", "2");
    shows(&src, "same", "true");
}


/// The page "The program's text as data" (the library chapter): its blocks, with the values
/// their comments give.
#[test]
fn the_book_page() {
    let page = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../book/src/library/the-programs-text-as-data.md"),
    )
    .unwrap();
    let blocks: Vec<&str> = page.split("```graph\n").skip(1).map(|b| b.split("```").next().unwrap()).collect();
    assert_eq!(blocks.len(), 7);
    for (block, checks) in [
        (blocks[1], &[("shown", "\"+\""), ("kind", "true")][..]),
        (blocks[2], &[("in_file", "{ col: 9, line: 3 }")][..]),
        (blocks[3], &[("n", "2"), ("op", "\"*\""), ("at", "{ col: 1, line: 2 }"), ("kept", "1")][..]),
        // "Reading names" (`tooling.graph`)
        (blocks[4], &[("first", "\"w\""), ("there", "{ col: 1, line: 2 }"), ("none", "None")][..]),
        // the hover card (`tool_hover`)
        (blocks[5], &[("doc", "\"The room's sides.\""), ("def", "\"{ w: Int32, h: Int32 }\"")][..]),
        (blocks[6], &[("w", "3")][..]),
    ] {
        for (name, want) in checks {
            shows(block, name, want);
        }
    }
}

/// The forms gathered under one name, `syntax` (each set held as one value, `== SyntaxOp`):
/// `syntax.Op` is `SyntaxOp`, `syntax.Expr` the union of the kinds of expression.
#[test]
fn the_forms_gathered_as_syntax() {
    let e = "e: syntax.Name: { name: \"w\", place: { lo: { line: 0, col: 0 }, hi: { line: 0, col: 1 } } };\n";
    let asked = [
        ("[k.id for k in syntax.Expr.any_of].len", "25"),
        ("[k.id for k in syntax.Expr.any_of] == [k.id for k in SyntaxExpr.any_of]", "true"),
        ("syntax.Op.id == SyntaxOp.id", "true"),
        ("e is syntax.Expr", "true"),
        ("e is SyntaxName", "true"),
        ("e is syntax.Op", "false"),
        ("match e { n_: syntax.Name => n_.name, o_: syntax.Op => o_.op }", "\"w\""),
        ("syntax.Error == SyntaxError", "true"),
    ];
    let qs: Vec<&str> = asked.iter().map(|(q, _)| *q).collect();
    let got = values(e, &qs);
    for ((q, want), g) in asked.iter().zip(got) {
        assert_eq!(&g, want, "{q}");
    }
}

/// A value of a form that holds forms of its own kind (`SyntaxField`'s `base: SyntaxExpr`),
/// many deep: made in as many steps as it is deep (each level was met with every alternative
/// of `SyntaxExpr` again, as many times as there are paths through them).
#[test]
fn forms_inside_forms_many_deep() {
    let pl = "{ lo: { line: 0, col: 0 }, hi: { line: 0, col: 1 } }";
    let mut e = format!("SyntaxName: {{ name: \"a\", place: {pl} }}");
    for _ in 0..40 {
        e = format!("SyntaxField: {{ base: {e}, name: SyntaxName: {{ name: \"b\", place: {pl} }}, place: {pl} }}");
    }
    let src = format!("e: {e};\nd: e is SyntaxExpr;\nn: e.base.base.name.name;\n");
    shows(&src, "d", "true");
    shows(&src, "n", "\"b\"");
}
