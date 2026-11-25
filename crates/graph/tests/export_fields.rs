//! What an exported struct takes and gives (OPEN_QUESTIONS 78 and 79, the designer,
//! 2026-11-24): Rust reads exactly the fields it lists that the program works out, a field
//! that holds a struct as one value of a struct type; its inputs are implied (its fields
//! nothing decides and the names of the file nothing decides that it reads), and may be
//! listed; `export App: { … };` is `App: { … }; export App;`. Each answer Rust gives is the
//! evaluator's.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod support;

// ---------------------------------------------------------------- a listed struct

const NESTED: &str = "Foo: { n: Int32, a: n * 2, junk: n + 100 };
Out: { n: Int32, f: Foo: { n }, a: f.a };";

mod nested {
    graph::graph! {
        Foo: { n: Int32, a: n * 2, junk: n + 100 };
        Out: { n: Int32, f: Foo: { n }, a: f.a };
        export Out;
    }
}

#[test]
fn a_listed_struct_is_one_output_and_agrees_with_the_evaluator() {
    use nested::*;
    for n in [0, 5, -7, i32::MAX, i32::MIN] {
        let g = Out::new(OutInputs { n });
        let src = format!("{NESTED}\nr: Out: {{ n: {n} }};");
        assert_eq!(g.f().a.to_string(), support::value(&src, "r.f.a"));
        assert_eq!(g.f().junk.to_string(), support::value(&src, "r.f.junk"));
        assert_eq!(g.a().to_string(), support::value(&src, "r.a"));
        assert_eq!(g.to_outputs(), OutOutputs { f: Foo { a: g.a(), junk: n as i64 + 100 }, a: g.a() });
    }
}

// ---------------------------------------------------------------- names of the file

const FILE: &str = "n: Int32;  m: Int32;
foo: { a: n * 2, junk: n + 100 };
baz: { r: m - 1, other: f\"{m}\" };
Out: { n, m, a: foo.a, b: baz.r };";

mod file_inputs {
    graph::graph! {
        n: Int32;  m: Int32;
        foo: { a: n * 2, junk: n + 100 };
        baz: { r: m - 1, other: f "{m}" };
        Out: { n, m, a: foo.a, b: baz.r };
        export Out;
    }
}

#[test]
fn the_names_of_the_file_it_reads_are_its_inputs_and_agree_with_the_evaluator() {
    use file_inputs::*;
    for (n, m) in [(0, 0), (3, 10), (-4, i32::MIN), (i32::MAX, 1)] {
        let g = Out::new(OutInputs { n, m });
        let src = format!("{FILE}\nn: {n};\nm: {m};");
        assert_eq!(g.a().to_string(), support::value(&src, "Out.a"), "{n} {m}");
        assert_eq!(g.b().to_string(), support::value(&src, "Out.b"), "{n} {m}");
    }
    // `foo.junk` and `baz.other` are read by nothing listed: nothing works them out
    let code = expand(&format!("{FILE}\nexport Out;"));
    assert!(!code.contains("100"), "{code}");
    assert!(!code.contains("format"), "{code}");
}

mod struct_of_the_file {
    graph::graph! {
        foo: { n: Int32, a: n * 2, junk: n + 100 };
        Out: { foo, a: foo.a };
        export Out;
    }
}

#[test]
fn an_input_in_a_struct_of_the_file_is_named_by_its_path() {
    use struct_of_the_file::*;
    let mut g = Out::new(OutInputs { foo_n: 4 });
    assert_eq!((g.a(), g.foo()), (8, &Foo { a: 8, junk: 104 }));
    g.set_foo_n(5);
    assert_eq!(g.a(), 10);
}

// ---------------------------------------------------------------- `export App: { … };`

mod shorthand {
    graph::graph! {
        n: Int32;  m: Int32;
        foo: { a: n * 2, junk: n + 100 };
        baz: { r: m - 1, other: f "{m}" };
        /// The two outputs.
        export Out: { n, m, a: foo.a, b: baz.r };
    }
}

#[test]
fn an_export_written_with_its_definition_is_the_two_statements() {
    use shorthand::*;
    let g = Out::new(OutInputs { n: 2, m: 3 });
    assert_eq!(g.to_outputs(), OutOutputs { a: 4, b: 2 });
    let written = expand("n: Int32;\nexport Out: { n, a: n + 1 };");
    let apart = expand("n: Int32;\nOut: { n, a: n + 1 };\nexport Out;");
    assert_eq!(written, apart);
}

// ---------------------------------------------------------------- two exports

const PAIRS: &str = "Pair: { x: Int32, d: x * 2, s: f\"x is {x}\" };
n: Int32;
A: { n, p: Pair: { x: n }, twice: p.d };
B: { n, q: Pair: { x: n } };";

mod overlap {
    graph::graph! {
        Pair: { x: Int32, d: x * 2, s: f "x is {x}" };
        n: Int32;
        A: { n, p: Pair: { x: n }, twice: p.d };
        B: { n, q: Pair: { x: n } };
        export A;
        export B;
    }
}

#[test]
fn two_exports_keep_their_own_inputs_and_share_what_they_make() {
    use overlap::*;
    let mut a = A::new(AInputs { n: 1 });
    let b = B::new(BInputs { n: 1 });
    a.set_n(4);
    let (sa, sb) = (a.to_outputs(), b.to_outputs());
    // setting `A`'s `n` left `B`'s as it was; one `Pair` type for both
    let q: Pair = sb.q;
    assert_eq!(q, Pair { d: 2, s: "x is 1".into() });
    assert_eq!(sa.p, Pair { d: 8, s: "x is 4".into() });
    for n in [0, 4, -9] {
        let src = format!("{PAIRS}\nn: {n};");
        let a = A::new(AInputs { n });
        let p = a.p();
        assert_eq!(format!("{:?}", p.s), support::value(&src, "A.p.s"));
        assert_eq!(p.d.to_string(), support::value(&src, "B.q.d"));
    }
    // the type and the step that makes the text are written once
    let code = expand(&format!("{PAIRS}\nexport A;\nexport B;"));
    assert_eq!(code.matches("struct Pair").count(), 1, "{code}");
    assert_eq!(code.matches("format !").count(), 1, "{code}");
}

// ---------------------------------------------------------------- what it must list

fn expand(src: &str) -> String {
    let ts: proc_macro2::TokenStream = src.parse().unwrap();
    graph_codegen::expand(graph_compiler::Source::tokens(ts), graph_codegen::Tooling::Without).to_string()
}

/// The error the program is (it must be one), and the line and column (from 0) its fix is
/// at, if it has one.
fn refused(src: &str) -> (graph_compiler::Error, Option<(usize, usize)>) {
    let mut c = graph_compiler::Source::tokens(src.parse().unwrap())
        .relative_to(None)
        .lower()
        .unwrap_or_else(|e| panic!("does not even lower: {e}\n{src}"));
    let e = graph_codegen::generate(&mut c, graph_codegen::Tooling::With)
        .err()
        .unwrap_or_else(|| panic!("builds:\n{src}"));
    let at = e.fix.as_ref().map(|f| (f.at.start().line, f.at.start().column));
    (e, at)
}

// The inputs are implied: a name of the file the struct reads and does not list, and a
// listed one or a field nothing decides that nothing reads, are inputs (once `E-UNLISTED`
// and `E-UNUSED-INPUT`).

const UNLISTED: &str = "n: Int32;  m: Int32;
foo: { a: n * 2 };
baz: { r: m - 1 };
Out: { n, a: foo.a, b: baz.r };";

mod unlisted {
    graph::graph! {
        n: Int32;  m: Int32;
        foo: { a: n * 2 };
        baz: { r: m - 1 };
        Out: { n, a: foo.a, b: baz.r };
        export Out;
    }
}

mod unlisted_struct {
    graph::graph! {
        foo: { n: Int32, a: n * 2 };
        Out: { b: 1, a: foo.a };
        export Out;
    }
}

#[test]
fn an_input_it_does_not_list_is_an_input_all_the_same() {
    // `m` is read through `b`, and not listed: it is an input
    for (n, m) in [(0, 0), (3, 10), (-4, i32::MIN)] {
        let g = unlisted::Out::new(unlisted::OutInputs { n, m });
        let src = format!("{UNLISTED}\nn: {n};\nm: {m};");
        assert_eq!(g.a().to_string(), support::value(&src, "Out.a"), "{n} {m}");
        assert_eq!(g.b().to_string(), support::value(&src, "Out.b"), "{n} {m}");
    }
    // `foo`, a struct of the file with a field nothing decides, gives its `n` by its path
    let mut g = unlisted_struct::Out::new(unlisted_struct::OutInputs { foo_n: 4 });
    assert_eq!((g.a(), unlisted_struct::Out::B), (8, 1));
    g.set_foo_n(-3);
    assert_eq!(g.a(), -6);
}

mod unused {
    graph::graph! {
        n: Int32;  m: Int32;
        foo: { a: n * 2 };
        Out: { n, m, a: foo.a };
        export Out;
    }
}

mod unused_own {
    graph::graph! {
        Out: { n: Int32, k: Int32, a: n * 2 };
        export Out;
    }
}

#[test]
fn an_input_nothing_reads_is_an_input_all_the_same() {
    // `m` is listed and nothing reads it: Rust gives it, and it changes nothing
    let mut g = unused::Out::new(unused::OutInputs { n: 3, m: 7 });
    assert_eq!(g.a(), 6);
    g.set_m(100);
    assert_eq!(g.a(), 6);
    assert_eq!(*g.inputs(), unused::OutInputs { n: 3, m: 100 });
    // a field nothing decides is an input too
    let mut g = unused_own::Out::new(unused_own::OutInputs { n: 5, k: 1 });
    assert_eq!(g.a(), 10);
    g.set_k(2);
    assert_eq!(g.a(), 10);
    assert_eq!(g.inputs().k, 2);
}

/// A field of its own named as a name of the file the struct also reads (through another
/// definition) is one name read two ways: an error naming both, where each is written, and
/// the fix (list the file's) or the other way out (rename one).
#[test]
fn one_name_read_two_ways_is_an_error_naming_both() {
    let (e, at) = refused("n: Int32;\nfoo: { a: n * 2 };\nOut: { n: Int32, a: foo.a, b: n + 1 };\nexport Out;");
    assert_eq!(e.code, "E-TWO-NAMES", "{}", e.text());
    for says in ["`Out` has a field `n` of its own (at line 3, column 8)", "the name of the file `n` (written at line 1, column 1", "through `a`", "two values"] {
        assert!(e.message.contains(says), "`{says}` not in: {}", e.message);
    }
    assert!(e.help.as_deref().unwrap().contains("rename one of the two, or make the field list the file's: `n` (short for `n: ^n`)"));
    let fix = e.fix.clone().unwrap();
    assert!(!fix.insert && fix.text == "n");
    assert_eq!(at, Some((3, 7)));
    // listed, it is one input, as before
    assert!(graph_compiler::Source::text("n: Int32;\nfoo: { a: n * 2 };\nOut: { n, a: foo.a, b: n + 1 };\nexport Out;").lower().is_ok());
}
