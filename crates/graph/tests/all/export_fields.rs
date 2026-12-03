//! What a struct Rust sees (`build.visible: true`) takes and gives (OPEN_QUESTIONS 78 and 79, the designer,
//! 2026-11-24): Rust reads exactly the fields it lists that the program works out, a field
//! that holds a struct as one value of a struct type; its inputs are implied (its fields
//! nothing decides and the names of the file nothing decides that it reads), and may be
//! listed; `App: { …, build: { visible: true } };` is `App: { … }; App.build.visible: true;`. Each answer Rust gives is the
//! evaluator's.

use crate::book_support as support;

// ---------------------------------------------------------------- a listed struct

const NESTED: &str = "Foo: { n: Int32, a: n * 2, junk: n + 100 };
Out: { n: Int32, f: Foo: { n }, a: f.a };";

mod nested {
    graph::graph! {
        Foo: { n: Int32, a: n * 2, junk: n + 100 };
        Out: { n: Int32, f: Foo: { n }, a: f.a };
        Out.build.visible: true;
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
        Out.build.visible: true;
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
    let code = expand(&format!("{FILE}\nOut.build.visible: true;"));
    assert!(!code.contains("100"), "{code}");
    assert!(!code.contains("format"), "{code}");
}

mod struct_of_the_file {
    graph::graph! {
        foo: { n: Int32, a: n * 2, junk: n + 100 };
        Out: { foo, a: foo.a };
        Out.build.visible: true;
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

// ---------------------------------------------------------------- `App.build.visible: true;`

mod shorthand {
    graph::graph! {
        n: Int32;  m: Int32;
        foo: { a: n * 2, junk: n + 100 };
        baz: { r: m - 1, other: f "{m}" };
        /// The two outputs.
        Out: { n, m, a: foo.a, b: baz.r };
        Out.build.visible: true;
    }
}

#[test]
fn a_visible_struct_written_on_one_line_or_two_is_the_same() {
    use shorthand::*;
    let g = Out::new(OutInputs { n: 2, m: 3 });
    assert_eq!(g.to_outputs(), OutOutputs { a: 4, b: 2 });
    let written = expand("n: Int32;\nOut: { n, a: n + 1 }; Out.build.visible: true;");
    let apart = expand("n: Int32;\nOut: { n, a: n + 1 };\nOut.build.visible: true;");
    assert_eq!(written, apart);
}

// ---------------------------------------------------------------- two visible structs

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
        A.build.visible: true;
        B.build.visible: true;
    }
}

#[test]
fn two_visible_structs_keep_their_own_inputs_and_share_what_they_make() {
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
    let code = expand(&format!("{PAIRS}\nA.build.visible: true;\nB.build.visible: true;"));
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
        Out.build.visible: true;
    }
}

mod unlisted_struct {
    graph::graph! {
        foo: { n: Int32, a: n * 2 };
        Out: { b: 1, a: foo.a };
        Out.build.visible: true;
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
        Out.build.visible: true;
    }
}

mod unused_own {
    graph::graph! {
        Out: { n: Int32, k: Int32, a: n * 2 };
        Out.build.visible: true;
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
    let (e, at) = refused("n: Int32;\nfoo: { a: n * 2 };\nOut: { n: Int32, a: foo.a, b: n + 1 };\nOut.build.visible: true;");
    assert_eq!(e.code, "E-TWO-NAMES", "{}", e.text());
    for says in ["`Out` has a field `n` of its own (at line 3, column 8)", "the name of the file `n` (written at line 1, column 1", "through `a`", "two values"] {
        assert!(e.message.contains(says), "`{says}` not in: {}", e.message);
    }
    assert!(e.help.as_deref().unwrap().contains("rename one of the two, or make the field list the file's: `n` (short for `n: ^n`)"));
    let fix = e.fix.clone().unwrap();
    assert!(!fix.insert && fix.text == "n");
    assert_eq!(at, Some((3, 7)));
    // listed, it is one input, as before
    assert!(graph_compiler::Source::text("n: Int32;\nfoo: { a: n * 2 };\nOut: { n, a: foo.a, b: n + 1 };\nOut.build.visible: true;").lower().is_ok());
}

// ------------------------------------------------- implied inputs that are not plain sets

// A name of the file read as a value is an input whatever its set: a list, a range, a choice
// of structs, a map given by pairs. Each is the input it would be if the visible struct listed it,
// and a template (`f"…"`) or a walk (`for`) over one reads that one value.

const SHAPES: &str = "Circle: { kind: \"circle\", r: Int32 };
Square: { kind: \"square\", side: Int32 };
samples: [UInt16; <= 8];
level:   in 1..=5;
shape:   Circle | Square;
prices[k for [k, v] in [[Str, Int32]; _]]: v;
prices:  {};
code:    Str;
Out: {
    n:     samples.len,
    some:  match [s * 2 for s in samples] { [] => 0, xs => xs.sum },
    heat:  level * 10,
    area:  match shape { c: Circle => c.r * c.r, s: Square => s.side * s.side },
    price: match (get: { from: prices, at: code }).value { Missing => 0, p => p },
    label: f\"{code}: {level}\",
};";

mod shapes {
    graph::graph! {
        Circle: { kind: "circle", r: Int32 };
        Square: { kind: "square", side: Int32 };
        samples: [UInt16; <= 8];
        level:   in 1..=5;
        shape:   Circle | Square;
        prices[k for [k, v] in [[Str, Int32]; _]]: v;
        prices:  {};
        code:    Str;
        Out: {
            n:     samples.len,
            some:  match [s * 2 for s in samples] { [] => 0, xs => xs.sum },
            heat:  level * 10,
            area:  match shape { c: Circle => c.r * c.r, s: Square => s.side * s.side },
            price: match (get: { from: prices, at: code }).value { Missing => 0, p => p },
            label: f "{code}: {level}",
        };
        Out.build.visible: true;
    }
}

#[test]
fn implied_inputs_of_every_shape_agree_with_the_evaluator() {
    use shapes::*;
    let cases: &[(&[u16], i32, (&str, i32), &[(&str, i32)], &str)] = &[
        (&[3, 5], 3, ("circle", 2), &[("a", 7), ("b", 2)], "a"),
        (&[], 1, ("square", 3), &[("a", 7)], "zz"),
        (&[1, 2, 3, 4, 5, 6, 7, 8], 5, ("square", -4), &[("x", -1)], "x"),
    ];
    for &(samples, level, (kind, size), prices, code) in cases {
        let shape = match kind {
            "circle" => Shape::Circle(Circle { r: size }),
            _ => Shape::Square(Square { side: size }),
        };
        let g = Out::new(OutInputs {
            samples: Samples::new(samples.to_vec().into()).unwrap(),
            level: Level::new(level).unwrap(),
            shape,
            prices: prices.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            code: code.to_string(),
        });
        let list = samples.iter().map(u16::to_string).collect::<Vec<_>>().join(", ");
        let field = if kind == "circle" { "r" } else { "side" };
        let map = prices.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", ");
        let src = format!(
            "{SHAPES}\nsamples: [{list}];\nlevel: {level};\nshape: {{ kind: \"{kind}\", {field}: {size} }};\nprices: {{ {map} }};\ncode: \"{code}\";"
        );
        let at = format!("{samples:?} {level} {kind} {prices:?} {code}");
        assert_eq!(g.n().to_string(), support::value(&src, "Out.n"), "{at}");
        assert_eq!(g.some().to_string(), support::value(&src, "Out.some"), "{at}");
        assert_eq!(g.heat().to_string(), support::value(&src, "Out.heat"), "{at}");
        assert_eq!(g.area().to_string(), support::value(&src, "Out.area"), "{at}");
        assert_eq!(g.price().to_string(), support::value(&src, "Out.price"), "{at}");
        assert_eq!(format!("{:?}", g.label()), support::value(&src, "Out.label"), "{at}");
    }
}

#[test]
fn an_implied_input_is_the_input_a_listed_one_is() {
    // the inputs Rust gives are the same whether the visible struct lists them or not
    let inputs = |src: &str| -> String {
        let text = expand(src);
        let at = text.find("pub struct OutInputs").expect("an inputs struct");
        text[at..at + text[at..].find('}').unwrap()].to_string()
    };
    let defs = "Circle: { kind: \"circle\", r: Int32 }; Square: { kind: \"square\", side: Int32 }; \
                samples: [UInt16; <= 8]; level: in 1..=5; shape: Circle | Square; \
                prices[k for [k, v] in [[Str, Int32]; _]]: v; prices: {};";
    let fields = "n: samples.len, heat: level * 10, \
                  area: match shape { c: Circle => c.r, s: Square => s.side }, \
                  price: match (get: { from: prices, at: \"a\" }).value { Missing => 0, p => p }";
    let implied = inputs(&format!("{defs} Out: {{ {fields} }}; Out.build.visible: true;"));
    let listed = inputs(&format!("{defs} Out: {{ samples, level, shape, prices, {fields} }}; Out.build.visible: true;"));
    let mut a: Vec<&str> = implied.split(',').map(str::trim).collect();
    let mut b: Vec<&str> = listed.split(',').map(str::trim).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b, "\n{implied}\n{listed}");
}

// ------------------------------------------- conditions of a struct with nothing to work out

// A visible struct whose fields Rust gives and which has a condition, and no field the
// program works out, is still a struct Rust runs: its `new` and `update` test the condition,
// so Rust cannot make a `Span` the evaluator says has no value.

const SPAN: &str = "Span: { lo: Int32, hi: Int32, lo <= hi: true };";

mod span {
    graph::graph! {
        Span: { lo: Int32, hi: Int32, lo <= hi: true };
        Span.build.visible: true;
    }
}

#[test]
fn a_struct_with_only_conditions_refuses_what_the_evaluator_refuses() {
    use span::*;
    for (lo, hi) in [(0, 0), (2, 1), (-5, 7), (7, -5), (i32::MIN, i32::MAX), (i32::MAX, i32::MIN)] {
        let src = format!("{SPAN}\nr: Span: {{ lo: {lo}, hi: {hi} }};");
        let rust = Span::new(SpanInputs { lo, hi });
        if lo <= hi {
            assert_eq!(support::value(&src, "r.lo"), lo.to_string());
            let g = rust.unwrap_or_else(|e| panic!("{lo} {hi}: {e:?}"));
            assert_eq!(*g.inputs(), SpanInputs { lo, hi });
        } else {
            support::fails(&src, "r");
            assert!(rust.is_err(), "{lo} {hi}");
        }
    }
    // an update that breaks the condition is refused, and changes nothing
    let refused = Span::new(SpanInputs { lo: 4, hi: 3 }).err().unwrap();
    let mut g = Span::new(SpanInputs { lo: 1, hi: 3 }).unwrap();
    assert_eq!(g.set_lo(4), Err(refused));
    assert_eq!(*g.inputs(), SpanInputs { lo: 1, hi: 3 });
    g.update(|i| {
        i.lo = 10;
        i.hi = 20;
    })
    .unwrap();
    assert_eq!(*g.inputs(), SpanInputs { lo: 10, hi: 20 });
}

// ---------------------------------------------------------------- names that are Rust's keywords

const KEYWORDS: &str = "Field: { type: Str, for: Str, match: Int32, crate: Int32,
    label: f\"{type} for {self.for}\", total: self.match + crate };";

mod keyword_names {
    graph::graph! {
        Field: { type: Str, for: Str, match: Int32, crate: Int32,
            label: f "{type} for {self.for}", total: self.match + crate };
        Field.build.visible: true;
    }
}

/// A program's name that is a keyword of Rust is written as Rust writes such a name: raw
/// (`r#type`), or with a `_` after it where `r#` cannot be (`crate_`); the program is never
/// written around Rust's words (CLAUDE.md, "Generated Rust"). (`self` is no field a struct
/// writes: every struct has it, the struct itself, and in Rust it is `self`.)
#[test]
fn a_name_that_is_a_rust_keyword_is_written_raw() {
    use keyword_names::*;
    let g = Field::new(FieldInputs { r#type: "email".into(), r#for: "q".into(), r#match: 2, crate_: 3 });
    let src = format!("{KEYWORDS}\nr: Field: {{ type: \"email\", for: \"q\", match: 2, crate: 3 }};");
    assert_eq!(format!("{:?}", g.label().to_string()), support::value(&src, "r.label"));
    assert_eq!(g.total().to_string(), support::value(&src, "r.total"));
    assert_eq!(g.inputs().r#type, "email");
}
