//! Compile-time conformance (the book, `book/src`): the worked examples of the earlier
//! specification's section 18, and the errors, rewritten to what the book says now. Values are read with `Source::evaluate`; what is left for Rust (`book::lower`) is
//! read from the terms the code generator would get.

use graph_compiler::book::{lower, BookProgram};
use graph_compiler::*;

/// The units case study of section 11: `pace`, which includes the units library.
fn units_text() -> String {
    let pace = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../graph/examples/units_book/pace.graph"
    );
    format!("include {pace:?};\n")
}

fn lowered(src: &str) -> Result<Compiled, Error> {
    graph_compiler::Source::text(src).lower()
}
fn ok(src: &str) -> Compiled {
    match lowered(src) {
        Ok(x) => x,
        Err(d) => panic!("{}: {}\n{src}", d.code, d.message),
    }
}
fn graph<'a>(c: &'a Compiled, name: &str) -> &'a GraphExport {
    c.exports
        .iter()
        .find_map(|e| match e {
            Export::Graph(g) if g.rust_name == name => Some(g),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no struct Rust runs called {name}"))
}
fn output<'a>(g: &'a GraphExport, name: &str) -> &'a Output {
    g.outputs
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("no output {name}"))
}
/// The error code of a program, or "ok" when it builds.
fn code(src: &str) -> String {
    match graph_compiler::Source::text(src).evaluate() {
        Ok(_) => "ok".to_string(),
        Err(e) => e.code.to_string(),
    }
}
fn prog(src: &str) -> BookProgram {
    graph_compiler::Source::text(src)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}\n{src}"))
}
fn show(src: &str, path: &str) -> String {
    match prog(src).show(path) {
        Ok(v) => v,
        Err(e) => format!("ERR {}", e.code),
    }
}
/// Why the name `name` gets no Rust item, when it gets none: the code of the reason
/// (`E-NEVER`, …). A struct Rust runs whose output may be empty is left without an item.
fn refused(src: &str, name: &str) -> Option<String> {
    match lowered(src) {
        Err(d) => Some(d.code.to_string()),
        Ok(c) => {
            let b = &c.items;
            b.notes
                .iter()
                .find(|n| n.name == name)
                .map(|n| n.why.code.to_string())
        }
    }
}

/// Whether the struct `name` Rust runs tests its inputs where they are given (rule 4: a field
/// that may have no value for some inputs makes `new` and `set_…` test them).
fn door_tested(src: &str, name: &str) -> bool {
    let rust = lower::upper_camel(name);
    ok(src).exports.iter().any(|e| match e {
        Export::Graph(g) => (g.rust_name == rust || g.name == name) && !g.checks.is_empty(),
        _ => false,
    })
}

/// Whether a term is `port * constant` with this constant.
fn is_port_times(c: &Compiled, t: u32, port: u32, k: f64) -> bool {
    match &c.cx.terms[t as usize] {
        Term::Prim(Op::Mul, a) => {
            matches!(c.cx.terms[a[0] as usize], Term::Port(p) if p as u32 == port)
                && matches!(&c.cx.terms[a[1] as usize], Term::Const(Value::F64(f)) if *f == k)
        }
        _ => false,
    }
}

// Section 8: a struct that combines with itself. `{ n: n - 1 }` would be a field one less
// than itself, so the smaller value is made with `:` from a name an arm gives.
const FIB: &str = "fib: { n: Int32, value: Int: match n {
    m: < 2 => m,
    m       => (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value,
} };";

#[test]
fn s18_1_fib_is_known() {
    let c = ok(&format!("{FIB} k: (fib: {{ n: 20 }}).value;"));
    let k = c
        .exports
        .iter()
        .find_map(|e| match e {
            Export::Const {
                rust_name, value, ..
            } if rust_name == "k" => Some(value.to_string()),
            _ => None,
        })
        .expect("a constant k");
    assert_eq!(k, "6765");
}

#[test]
fn s18_1_fib_of_a_value_from_rust_has_no_rust_form() {
    // the result is an `Int`, which has no default Rust form (section 12)
    assert_eq!(
        refused(
            &format!("{FIB} f: {{ x: Int32, value: (fib: {{ n: x }}).value }};"),
            "f"
        )
        .as_deref(),
        Some("E-UNBOUNDED")
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #1: `wrap`'s `into` holds a set (the library's `wrap` is on hold), and a struct that combines with itself on values from Rust is not built"]
fn s18_1_fib_in_a_sized_set_runs() {
    ok("fib: { n: Int32, value: Int64: match n {
        m: < 2 => m,
        m => (wrap: { n: (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value, into: Int64 }).value,
    } };
    f: { x: Int32: >= 0: <= 40, value: (fib: { n: x }).value };");
}

/// Section 18.3 of the earlier specification, as the book writes it: units with a
/// dimension that must agree, checked while compiling.
fn units(dim: &str) -> String {
    format!(
        "Length: id; Time: id;
         Unit:     {{ scale: Rational: > 0, dim: Length | Time }};
         Quantity: {{ value: F64, unit: Unit }};
         km: Unit: {{ scale: 1000, dim: Length }};
         m:  Unit: {{ scale: 1, dim: {dim} }};
         to: {{ q: Quantity, u: Unit,
               from: q.unit,
               from.dim == u.dim: true,
               factor: from.scale / u.scale,
               value: Quantity: {{ value: q.value * factor, unit: u }} }};
         km_to_m: {{ d: F64, value: (to: {{ q: Quantity: {{ value: d, unit: km }}, u: m }}).value.value }};"
    )
}

#[test]
fn s18_3_units_converts_while_compiling() {
    let src = format!(
        "{} two: (km_to_m: {{ d: 2.5f64 }}).value;",
        units("Length")
    );
    assert_eq!(show(&src, "two"), "2500f64");
}

#[test]
fn s18_3_units_is_one_multiplication() {
    let c = ok(&units("Length"));
    let g = graph(&c, "KmToM");
    assert_eq!(g.outputs.len(), 1);
    assert!(is_port_times(&c, output(g, "value").term, 0, 1000.0));
}

#[test]
fn s18_3_units_of_other_dimensions_do_not_build() {
    // the condition of `to` does not hold, so `to: { … }` is empty (OPEN_QUESTIONS #2,
    // decided), and so is `km_to_m` given a `d`: `two` does not build
    let src = format!(
        "{} two: (km_to_m: {{ d: 2.5f64 }}).value;",
        units("Time")
    );
    assert_eq!(code(&src), "E-NEVER");
}

#[test]
fn s18_4_independent_flows() {
    let c = ok("scale_both: { a: F64, b: F64, double: a * 2, triple: b * 3 };");
    let g = graph(&c, "ScaleBoth");
    let mut names: Vec<_> = g.outputs.iter().map(|o| o.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["double", "triple"]);
    let pa = g.ports.iter().position(|p| p.name == "a").unwrap() as u32;
    let pb = g.ports.iter().position(|p| p.name == "b").unwrap() as u32;
    assert!(is_port_times(&c, output(g, "double").term, pa, 2.0));
    assert!(is_port_times(&c, output(g, "triple").term, pb, 3.0));
}

fn f(body: &str) -> String {
    format!("f: {{ a: Int32, b: Int32, {body} }};")
}

#[test]
fn s18_5_numbers() {
    // An output is where Rust needs a value (section 12), so each of these is lowered.
    // A wide value does not fit a narrower set: `value` may be empty, so Rust's inputs are
    // tested where they are given (rule 4).
    assert!(door_tested(&f("value: Int32: a + b"), "f"));
    // `/` needs the divisor known not to be 0 (section 2)
    // (it may have no value for `b` = 0, and the compiler does not build the test for it yet)
    assert!(refused(&f("value: Int32: (a / b).floor"), "f").is_some());
    // what arrives wide does not fit a narrower set until a match has narrowed it: Rust's
    // `a` is tested where it is given (rule 4)
    assert!(door_tested(&f("value: Int8: a"), "f"));
    assert_eq!(
        refused(
            &f("value: Int8: match a { m: Int8 => m, > 127 => 127, _ => -128 }"),
            "f"
        ),
        None
    );
}

#[test]
#[ignore = "not built: `floor` of an exact number not known when compiling, as an output"]
fn s18_5_division_after_a_match_on_the_divisor() {
    assert_eq!(
        refused(
            &f("value: Int32: match b { 0 => 0, d => (a / d).floor }"),
            "f"
        ),
        None
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #11: may an output be an `Int` whose size the compiler can show? (the sum of two Int32s is given an i64 today)"]
fn s18_5_sum_of_two_int32s_has_no_rust_form() {
    assert!(refused(&f("value: a + b"), "f").is_some());
}

#[test]
#[ignore = "OPEN_QUESTIONS #1: `wrap`'s `into` holds a set"]
fn s18_5_wrap_into_a_sized_set() {
    ok(&f("value: (wrap: { n: a + b, into: Int32 }).value"));
}

#[test]
fn s18_6_an_input_with_a_condition_is_tested_at_the_door() {
    let c = ok("Percent: Int32: >= 0: <= 100;
        High: id; Low: id;
        Grade: High | Low;
        grader: { p: Percent, value: Grade: match p >= 50 { true => High, _ => Low } };");
    // (the struct is `grader`: a struct `grade` would be the Rust type `Grade`, the name of
    // the set of tags)
    let g = graph(&c, "Grader");
    assert_eq!(g.doors.len(), 1);
}

#[test]
fn errors() {
    // two statements that leave nothing make an empty value, which does not build, read or
    // not (section 3)
    assert_eq!(code("n: 30; n: 31;"), "E-NEVER");
    // a value that needs itself has none
    assert_ne!(code("b: a + 1; a: b + 1;"), "ok");
    assert_eq!(code("b: nope + 1;"), "E-NAME");
    // a field said twice with different values is empty, and so is the struct: it does not
    // build
    assert_eq!(code("m: { a: 1, a: 2 };"), "E-NEVER");
    assert_eq!(code("x: 3; y: x.value;"), "E-NO-FIELD");
    // a struct says only what is known, so giving a field it does not use is fine
    assert_eq!(show("add2: { a: Rational, b: Rational, value: a + b }; x: (add2: { a: 1, b: 2, c: 3 }).value;", "x"), "3");
    assert_eq!(code("v: { x: 1 }.y;"), "E-NO-FIELD");
    assert_eq!(show("v: [10, 20][1];", "v"), "20");
    // a position past either end is `None` (section 4, Lists)
    assert_eq!(show("v: [10, 20][5];", "v"), "None");
    assert_eq!(show("v: [10, 20][-1];", "v"), "20");
    // the arms must cover everything the value could be (section 5)
    assert_eq!(
        code("f: { x: Int32, value: match x { 0 => 1, 1 => 2 } };"),
        "E-MATCH"
    );
    assert_eq!(
        code("f: { x: Int32, value: match x { 0 => 1, 1 => 2, _ => never } };"),
        "ok"
    );
    assert_eq!(code("v: match 3 { 0 => 1, _ => 2 };"), "ok");
    // a text has no `add` (section 9)
    assert_eq!(code("v: 1 + \"a\";"), "E-NO-FIELD");
    // a plain number is never a float: `x: 2.5` leaves nothing of `f`'s `x`
    assert_eq!(
        refused(
            "f: { x: F64, value: x + 1 }; g: { n: Int32, value: (f: { x: 2.5 }).value + n };",
            "g"
        )
        .as_deref(),
        Some("E-NARROW")
    );
    // a text and a number leave nothing: `v` is never, which builds while unused
    assert_eq!(code("v: Str; v: 3;"), "E-NEVER");
    assert_eq!(code("v: 3; v: Str;"), "E-NEVER");
    assert_eq!(code("3 -> v"), "E-SYNTAX");
    // an `Int` has no Rust form (section 12)
    assert!(refused("f: { x: Int, value: x * 2 };", "f").is_some());
    // `a + b` on values that may be anything: `_` is not known to have `add` (section 9)
    assert_eq!(code("add2: { a: _, b: _, value: a + b };"), "E-NO-FIELD");
}

#[test]
fn copying_a_number_does_not_build() {
    // was E-NOT-A-MAP: a number is not a struct, so it has no fields to copy
    assert_eq!(code("x: { a: 1, ..3 };"), "E-NO-FIELD");
}

#[test]
fn errors_of_the_notation() {
    // nothing is called, and `=` gives no name a value
    assert_eq!(code("f: { x: Int32, value: x }; y: f(3);"), "E-SYNTAX");
    assert_eq!(code("x = 3;"), "E-SYNTAX");
    // a value may fit two arms: the first is taken (section 5)
    assert_eq!(show("v: match 3 { > 0 => 1, > 2 => 2, _ => 3 };", "v"), "1");
    assert_eq!(
        code("f: { x: Int32, value: match x { > 0 => 1, > 5 => 2, _ => 3 } };"),
        "ok"
    );
    assert_eq!(
        code("f: { x: Int32, value: match x { > 0 => 1, 0 => 2, _ => 3 } };"),
        "ok"
    );
    // a second arm that is only a name is never taken: a warning, not an error
    assert_eq!(show("v: match 3 { 0 => 1, _ => 2, _ => 3 };", "v"), "2");
    // statements about one name all hold; what leaves nothing is never
    assert_eq!(code("a: Int8; a: > 200;"), "E-NEVER");
    assert_eq!(show("a: Int16: > 100; a: 120;", "a"), "120");
    assert_eq!(show("a: Int32; a: 3; b: 7; b: Int8; c: a + b;", "c"), "10");
    // a field written beside `..` replaces the copied one (section 3)
    assert_eq!(show("p: { x: 3, y: 4 }; q: { ..p, x: 4 };", "q.x"), "4");
    // a field nothing uses may be given; what is not given is not known
    assert_eq!(
        show(
            "f: { x: Int32, value: x + 1 }; y: (f: { z: 3 }).value;",
            "y"
        ),
        "ERR E-MANY-VALUES"
    );
    // a condition among the fields holds for every value
    assert_eq!(
        show(
            "S: { lo: Int32, hi: Int32, lo <= hi: true }; s: S: { lo: 2, hi: 9 };",
            "s.hi"
        ),
        "9"
    );
    assert_eq!(
        code("S: { lo: Int32, hi: Int32, lo <= hi: true }; s: S: { lo: 9, hi: 2 };"),
        "E-NEVER"
    );
}

#[test]
fn values_and_types() {
    let src = "AboveTwo: Int: > 2; c: AboveTwo; c: 3; d: Int; d: c;
        p: { x: 1, y: 2 }; q: { ..p, z: 5 }; qy: q.y;
        t: [10, 20, 30]; second: t[1];
        m31: { m: 30, value: m + 1 }.value;
        Box: { w: Int32, h: Int32, depth: Int32, volume: w * h * depth };
        flat: Box: { depth: 1 }; six: (flat: { w: 2, h: 3 }).volume;
        Percent: Int: >= 0: <= 100; fifty: Percent; fifty: 50;
        ratio: 1000 / 3600;
        bad: match 2 { v: AboveTwo => v, _ => Missing };
        good: match 7 { v: AboveTwo => v, _ => Missing };
        maybe: Int32 | None; maybe: 3;
        four: match maybe { None => 0, y => y + 1 };
        ten: [i for i in 0..5].sum;
        doubled: [x * 2 for x in [1, 2, 3]];";
    let p = prog(src);
    let get = |n: &str| p.show(n).unwrap_or_else(|e| format!("ERR {e}"));
    assert_eq!(get("qy"), "2");
    assert_eq!(get("second"), "20");
    assert_eq!(get("m31"), "31");
    assert_eq!(get("d"), "3");
    assert_eq!(get("six"), "6");
    assert_eq!(get("fifty"), "50");
    assert_eq!(get("ratio"), "5 / 18");
    assert_eq!(get("bad"), "Missing");
    assert_eq!(get("good"), "7");
    assert_eq!(get("four"), "4");
    assert_eq!(get("ten"), "10");
    assert_eq!(get("doubled"), "[2, 4, 6]");
}

#[test]
fn exact_constants_round_once() {
    for text in [
        "0.1",
        "123456789.123456789",
        "0.30000000000000004",
        "9007199254740993",
    ] {
        let c = ok(&format!("f: {{ x: F64, value: x * {text} }};"));
        let t = output(graph(&c, "F"), "value").term;
        let Term::Prim(Op::Mul, a) = &c.cx.terms[t as usize] else {
            panic!("{text}")
        };
        let Term::Const(Value::F64(got)) = &c.cx.terms[a[1] as usize] else {
            panic!("{text}")
        };
        assert_eq!(
            got.to_bits(),
            text.parse::<f64>().unwrap().to_bits(),
            "{text}"
        );
    }
    // a chain of exact arithmetic is exact, and made a float once at the end
    let c = ok("f: { x: F64, value: x * (1000 / 3600) };");
    let t = output(graph(&c, "F"), "value").term;
    assert!(is_port_times(&c, t, 0, 5.0 / 18.0));
}

#[test]
#[ignore = "unclear: the book does not say how a number is written with an exponent (`2.5e-3`), nor what an exact number too large for a float becomes"]
fn exponents_and_numbers_too_large_for_a_float() {
    for text in ["2.5e-3", "1e300", "5e-324", "1.7976931348623157e308"] {
        ok(&format!("f: {{ x: F64, value: x * {text} }};"));
    }
}

/// A guard on the compiler's speed: the units case study (section 11) is worked out in well
/// under a second. (A slip once made it take 15 to 35 seconds: an error message that wrote
/// out a struct, working out every field, on a path where the error is passed over.)
#[test]
fn the_units_library_compiles_quickly() {
    let units = units_text();
    let t = std::time::Instant::now();
    graph_compiler::Source::text(&units)
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    let book = t.elapsed();
    let t = std::time::Instant::now();
    lowered(&units).unwrap_or_else(|d| panic!("{}: {}", d.code, d.message));
    let lower = t.elapsed();
    assert!(book.as_secs_f64() < 2.0, "compile_book took {book:?}");
    assert!(lower.as_secs_f64() < 2.0, "lowering took {lower:?}");
}

// ---------------------------------------------------------------- review 1: regression tests

/// The type of a field, written out (`type_of`).
fn type_of(src: &str, path: &str) -> String {
    prog(src).type_of(path).unwrap_or_else(|e| panic!("{e}"))
}

/// `(name: { given }).field` of `src`, shown.
fn shows_given(src: &str, name: &str, given: &str, field: &str) -> String {
    show(&format!("{src}r: ({name}: {{ {given} }}).{field};"), "r")
}

#[test]
fn a_field_nobody_narrows_is_its_set_and_given_one_value_is_that_value() {
    // `x: b` asks whether `a` is in what `b` holds: nobody narrows them, so they are their
    // sets, and `Int8` is inside `Int32` (OPEN_QUESTIONS 95); given values, the values
    let src = "k: { a: Int8, b: Int32, v: match a { x: b => 1, _ => 2 } };\n";
    assert_eq!(type_of(src, "k.v"), "1");
    assert_eq!(
        show(&format!("{src}r: (k: {{ a: 1, b: 2 }}).v;"), "r"),
        "2"
    );
    assert_eq!(
        show(&format!("{src}r: (k: {{ a: 2, b: 2 }}).v;"), "r"),
        "1"
    );
    // two statements about a field must both hold: not a sum alone
    let src = "t: { a: Int32, b: Int32, s: Int64: a + b, s: a * b };\n";
    assert_eq!(
        show(&format!("{src}r: (t: {{ a: 2, b: 2 }}).s;"), "r"),
        "4"
    );
    assert_eq!(
        code(&format!("{src}r: (t: {{ a: 1, b: 2 }}).s;")),
        "E-NEVER"
    );
    // Rust's inputs are tested where they are given (rule 4): `a + b` must be `a * b`
    assert!(door_tested(src, "t"));
}

#[test]
fn two_operator_answers_from_two_types_are_either() {
    // section 9: "If both sides have a value and they differ, the result is either of them."
    let src = "A: { kind: \"a\", x: F64, add: { left: _, right: _, value: match [left, right] { [p: A, q: B] => { v: p.x + q.x }, _ => never } } };
B: { kind: \"b\", x: F64, add: { left: _, right: _, value: match [left, right] { [p: A, q: B] => { v: p.x * q.x }, _ => never } } };
a: A: { x: 2f64 };\nb: B: { x: 3f64 };\nr: a + b;";
    assert_eq!(prog(src).type_of("r").unwrap(), "{ v: 5f64 } | { v: 6f64 }");
}

#[test]
fn the_default_arm_of_a_whole_number_after_a_fractional_bound() {
    // `m` is an Int32 above 5/2: 3 is one of them
    // (`n` nobody narrows is its set, and each arm takes its part, OPEN_QUESTIONS 95, 123)
    let src = "Small: Rational: <= 5/2;\nf: { n: Int32, w: match n { Small => 0, m => match m { 3 => 1, _ => 2 } } };\n";
    assert_eq!(type_of(src, "f.w"), "0 | 1 | 2");
    assert_eq!(shows_given(src, "f", "n: 3", "w"), "1");
    assert_eq!(shows_given(src, "f", "n: 2", "w"), "0");
    let src = "Big: Rational: >= 5/2;\nf: { n: Int32, w: match n { Big => 0, m => match m { 2 => 1, _ => 2 } } };\n";
    assert_eq!(type_of(src, "f.w"), "0 | 1 | 2");
    assert_eq!(shows_given(src, "f", "n: 2", "w"), "1");
    assert_eq!(shows_given(src, "f", "n: 3", "w"), "0");
}

#[test]
fn an_int64_and_an_f64_given_while_running_are_compared_as_the_program_runs() {
    let src = "g: { a: Int64, f: F64, e: a == f };\n";
    assert_eq!(type_of(src, "g.e"), "true | false");
    assert_eq!(
        show(&format!("{src}r: (g: {{ a: 2, f: 2f64 }}).e;"), "r"),
        "true"
    );
}

#[test]
fn a_list_pattern_and_a_struct_pattern_on_its_fields_may_both_fit() {
    // both may fit: the first written is taken
    assert_eq!(
        code("f: { v: _, w: match v { [x] => 1, { first: Int32 } => 2, _ => 3 } };"),
        "ok"
    );
    assert_eq!(show("r: match [5] { [x] => 1, { first: Int32 } => 2, _ => 3 };", "r"), "1");
}

#[test]
fn a_name_said_twice_in_a_pattern_is_one_value() {
    assert_eq!(show("a: [1, 2] is [x, x];", "a"), "false");
    assert_eq!(show("a: [2, 2] is [x, x];", "a"), "true");
    assert_eq!(show("c: match [1, 2] { [x, x] => 1, _ => 0 };", "c"), "0");
    // (`p` nobody narrows is its set, OPEN_QUESTIONS 95: part of it is two equal members, and
    // part is not, #123)
    assert_eq!(type_of("f: { p: [Int32, Int32], w: p is [x, x] };", "f.w"), "true | false");
}

#[test]
fn arms_that_cover_every_case_are_enough() {
    let src = "f: { b: Bool, w: match b { true => 1, false => 2 } };\n\
               Fast: id; Slow: id; Mode: Fast | Slow; g: { m: Mode, w: match m { Fast => 1, Slow => 2 } };\n\
               h: { v: Int32 | Str, w: match v { Int32 => 1, Str => 2 } };\n";
    assert_eq!(show(&format!("{src}r: (f: {{ b: false }}).w;"), "r"), "2");
    assert_eq!(show(&format!("{src}r: (g: {{ m: Slow }}).w;"), "r"), "2");
    assert_eq!(show(&format!("{src}r: (h: {{ v: \"x\" }}).w;"), "r"), "2");
}

#[test]
fn a_lists_eq_and_cmp_read_by_name() {
    assert_eq!(
        show(
            "a: ([1, 2].eq: { left: [1, 2], right: [1, 2] }).value;",
            "a"
        ),
        "true"
    );
    assert_eq!(
        show(
            "b: ([1, 2].cmp: { left: [1, 2], right: [1, 3] }).value;",
            "b"
        ),
        "Less"
    );
    assert_eq!(
        code("c: ([1].eq: { left: [1], right: 3 }).value;"),
        "E-NEVER"
    );
    // a provided field is not caught by a top-level name of the program
    assert_eq!(
        show("x: 7;\nd: (2.mul: { left: 2, right: 3 }).value;", "d"),
        "6"
    );
}

// ---------------------------------------------------------------- review 2: regression tests

#[test]
fn equality_on_a_value_of_several_kinds_is_split_by_kind() {
    // numbers and tags both have `eq` (section 9): which kind the value is, as the program runs
    let src = "o: { a: Int32 | None, b: Int32 | None, e: a == b };\n";
    assert_eq!(type_of(src, "o.e"), "true | false");
    assert_eq!(
        show(&format!("{src}r: (o: {{ a: 3, b: 3 }}).e;"), "r"),
        "true"
    );
    assert_eq!(
        show(&format!("{src}r: (o: {{ a: 3, b: None }}).e;"), "r"),
        "false"
    );
    assert_eq!(
        show(&format!("{src}r: (o: {{ a: None, b: None }}).e;"), "r"),
        "true"
    );
    assert_eq!(refused(src, "o"), None);
    let src = "A: id; o: { a: Int32 | A, e: a == A };\n";
    assert_eq!(show(&format!("{src}r: (o: {{ a: A }}).e;"), "r"), "true");
    assert_eq!(show(&format!("{src}r: (o: {{ a: 4 }}).e;"), "r"), "false");
}

#[test]
fn a_bound_asks_only_about_values_with_cmp_at_compile_time_and_run_time_alike() {
    // a bound reads `cmp` (section 9); a tag has none. Arms are not tried in order, so the
    // `k: > 5` arm is asked of a value that may be `None`: it does not build, whether `o` is
    // known or arrives from Rust
    let src = "m: { o: Int32 | None, d: Int32: match o { None => 0, k: > 5 => 1, _ => 2 } };\n";
    assert_eq!(code(src), "E-NO-FIELD");
    assert_eq!(lowered(src).err().map(|d| d.code), Some("E-NO-FIELD"));
    assert_eq!(code("x: None is > 5;"), "E-NO-FIELD");
    // narrowed first, it builds
    let src =
        "m: { o: Int32 | None, d: Int32: match o { None => 0, k: Int32: > 5 => 1, _ => 2 } };\n";
    assert_eq!(show(&format!("{src}r: (m: {{ o: 9 }}).d;"), "r"), "1");
    assert_eq!(show(&format!("{src}r: (m: {{ o: None }}).d;"), "r"), "0");
    // a regex likewise asks only about a text (section 2)
    assert_eq!(code("x: None is r\"a\";"), "E-NOT-TEXT");
}

#[test]
fn the_library_tags_and_operator_fields_are_written_in_the_library() {
    // `None: id;` … and `number_operators` in prelude.graph
    assert_eq!(show("x: Missing;", "x"), "Missing");
    assert_eq!(show("x: (2.mul: { left: 2, right: 3 }).value;", "x"), "6");
    assert_eq!(
        show("x: (2.cmp: { left: 2, right: 3 }).value;", "x"),
        "Less"
    );
    assert_eq!(
        code("x: (\"a\".eq: { left: \"a\", right: 3 }).value;"),
        "E-NEVER"
    );
    // the program's own names do not reach the library's: a top-level `x` is not a test there
    assert_eq!(
        show("x: 7;\ny: (2.add: { left: 2, right: 3 }).value;", "y"),
        "5"
    );
}

// ---------------------------------------------------------------- OPEN_QUESTIONS #2, full checking

#[test]
fn a_struct_inside_a_struct_with_an_empty_computed_field_makes_both_empty() {
    // the inner struct's computed `b` is `never` given 300, so `inner` is empty, and so is `u`:
    // its `x` cannot be read either
    let src =
        "t: { inner: { a: Int32, b: Int8: a }, x: 1 };\nu: t: { inner: { a: 300 } };\nr: u.x;\n";
    assert_eq!(code(src), "E-NEVER");
    let src =
        "t: { inner: { a: Int32, b: Int8: a }, x: 1 };\nu: t: { inner: { a: 5 } };\nr: u.x;\n";
    assert_eq!(show(src, "r"), "1");
}

#[test]
fn a_list_with_an_empty_struct_member_is_empty() {
    let s = "S: { n: Int32, small: Int8: n };\n";
    assert_eq!(
        code(&format!(
            "{s}xs: [S: {{ n: 300 }}, S: {{ n: 5 }}];\nr: xs.len;"
        )),
        "E-NEVER"
    );
    assert_eq!(
        show(&format!("{s}xs: [S: {{ n: 5 }}];\nr: xs.len;"), "r"),
        "1"
    );
}

#[test]
fn two_sides_with_one_operator_definition_answer_once() {
    // both quantities give `div` with one definition (section 11): one answer, so the
    // compiler need not see that two run-time answers are equal
    let units = units_text();
    let src = format!("{units}\nok: pace.speed.dims.m == 1 and pace.speed.dims.s == -1;\n");
    assert_eq!(show(&src, "ok"), "true");
}
