//! Compile-time conformance: the worked examples of specification section 18, and errors.
use graph_compiler::*;

fn c(src: &str) -> Result<Compiled, Diag> {
    compile(src.parse().unwrap(), None)
}
fn code(src: &str) -> String {
    match c(src) {
        Ok(_) => "ok".to_string(),
        Err(d) => d.code.to_string(),
    }
}
fn ok(src: &str) -> Compiled {
    match c(src) {
        Ok(x) => x,
        Err(d) => panic!("{}: {}", d.code, d.msg),
    }
}
fn graph(c: &Compiled, i: usize) -> &GraphExport {
    match &c.exports[i] {
        Export::Graph(g) => g,
        _ => panic!("not a graph"),
    }
}

const FIB: &str = "fib: { n: Int32, is: Int, is: match n < 2 { true => n, false => { n: n - 1, ..fib }.is + { n: n - 2, ..fib }.is } };";

#[test]
fn s18_1_fib_is_known() {
    let c = ok(&format!("{FIB} k: {{ n: 30, ..fib }}.is; export k;"));
    match &c.exports[0] {
        Export::Const { rust_name, value, .. } => {
            assert_eq!(rust_name, "K");
            assert_eq!(value.to_string(), "832040");
        }
        _ => panic!(),
    }
}

#[test]
fn s18_1_fib_residual_is_unbounded() {
    // The residual compiles; its result is an exact whole number of no known size, which has
    // no Rust type.
    let src = format!("{FIB} f: {{ x: Int32, is: {{ n: x, ..fib }}.is }}; export f as F;");
    assert_eq!(code(&src), "ok");
    assert!(out_repr(&src).starts_with("E-UNBOUNDED"), "{}", out_repr(&src));
    // Stated in a sized set, and shown to fit by `wrap`, it does.
    assert_eq!(
        code("fib: { n: Int32, is: Int64, is: match n < 2 { true => n, false => { of: [Int64, { n: { of: [Int32, n - 1], ..wrap }.is, ..fib }.is + { n: { of: [Int32, n - 2], ..wrap }.is, ..fib }.is], ..wrap }.is } }; export fib as F;"),
        "ok"
    );
}

#[test]
fn s18_3_units() {
    let src = |m: &str| {
        format!(
            "Unit: {{ scale: NonZero, dim: Keyword }};
             Quantity: {{ value: Float64, unit: Unit }};
             km: {{ scale: 1000, dim: .length, ..Unit }};
             m: {{ scale: 1, dim: {m}, ..Unit }};
             to: {{ q: _, u: _,
                   from: q.unit,
                   from.dim == u.dim: true,
                   factor: from.scale / u.scale,
                   is: {{ value: q.value * factor, unit: {{ scale: u.scale, dim: u.dim, ..Unit }}, ..Quantity }} }};
             km_to_m: {{ d: Float64, is: {{ q: {{ value: d, unit: km, ..Quantity }}, u: m, ..to }}.is.value }};
             export km_to_m as KmToM;"
        )
    };
    let c = ok(&src(".length"));
    let g = graph(&c, 0);
    assert_eq!(g.outputs.len(), 1);
    let t = g.outputs[0].term;
    match &c.cx.terms[t as usize] {
        Term::Prim(Op::Mul, a) => {
            assert!(matches!(c.cx.terms[a[0] as usize], Term::Port(0)));
            assert!(matches!(&c.cx.terms[a[1] as usize], Term::Const(Value::F64(f)) if *f == 1000.0));
        }
        other => panic!("expected one multiplication, got {other:?}"),
    }
    assert_eq!(code(&src(".time")), "E-REFUTED");
}

#[test]
fn s18_4_independent_flows() {
    let c = ok("scale_both: { a: Float64, b: Float64, double: a * 2, triple: b * 3 }; export scale_both as ScaleBoth;");
    let g = graph(&c, 0);
    let names: Vec<_> = g.outputs.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["double", "triple"]);
    for (o, port, k) in [(0, 0, 2.0), (1, 1, 3.0)] {
        match &c.cx.terms[g.outputs[o].term as usize] {
            Term::Prim(Op::Mul, a) => {
                assert!(matches!(c.cx.terms[a[0] as usize], Term::Port(p) if p == port));
                assert!(matches!(&c.cx.terms[a[1] as usize], Term::Const(Value::F64(f)) if *f == k));
            }
            other => panic!("{other:?}"),
        }
    }
}

fn f(body: &str) -> String {
    format!("f: {{ a: Int32, b: Int32, {body} }}; export f as F;")
}
fn out_repr(src: &str) -> String {
    let mut c = ok(src);
    let d = graph(&c, 0).outputs[0].desc.clone();
    match c.cx.repr_of(&d, proc_macro2::Span::call_site()) {
        Ok(r) => format!("{r:?}"),
        Err(Stop::Diag(e)) => format!("{} {} [{}]", e.code, e.msg, d),
        _ => "exit".into(),
    }
}

#[test]
fn s18_5_numbers() {
    assert_eq!(out_repr(&f("is: a + b")), "Int(I64)");
    assert_eq!(code(&f("is: Int32, is: a + b")), "E-UNPROVEN");
    assert_eq!(out_repr(&f("is: { of: [Int32, a + b], ..check }.is")), "Result(Int(I32), Mismatch)");
    assert_eq!(out_repr(&f("is: { of: [Int32, a + b], ..wrap }.is")), "Int(I32)");
    assert_eq!(code(&f("is: a / b")), "E-UNPROVEN");
    assert_eq!(out_repr(&f("is: match b != 0 { true => { of: [a, b], ..quot }.is, false => 0 }")), "Int(I64)");
    assert_eq!(out_repr(&f("is: match b > 0 { true => { of: [a, b], ..quot }.is, false => 0 }")), "Int(I32)");
    // the same, narrowed by an arm that names the set
    assert_eq!(out_repr(&f("is: match b { Int32 & > 0 => { of: [a, b], ..quot }.is, _ => 0 }")), "Int(I32)");
    // what arrives wide does not fit a narrower set until a match has narrowed it
    assert_eq!(code(&f("is: Int8, is: a")), "E-UNPROVEN");
    assert_eq!(code(&f("is: Int8, is: match a { Int8 => a, > 127 => 127, _ => -128 }")), "ok");
}

#[test]
fn s18_6_refined_port() {
    let c = ok("Percent: Int & >= 0 & <= 100; tag High; tag Low; Grade: High | Low; grade: { p: Percent, is: Grade, is: match p >= 50 { true => High, false => Low } }; export grade as Grader;");
    let g = graph(&c, 0);
    assert_eq!(g.doors.len(), 1);
    assert!(matches!(c.cx.terms[g.outputs[0].term as usize], Term::Select(..)));
}

#[test]
fn errors() {
    assert_eq!(code("n: 30; n: 31;"), "E-NOT-NESTED");
    assert_eq!(code("b: a + 1; a: b + 1;"), "E-CYCLE");
    assert_eq!(code("b: nope + 1;"), "E-UNKNOWN-NAME");
    assert_eq!(code("m: { a: 1, a: 2 };"), "E-NOT-NESTED");
    assert_eq!(code("x: 3; y: x.is;"), "E-NOT-APPLICABLE");
    assert_eq!(code("x: { a: 1, ..3 };"), "E-NOT-A-MAP");
    assert_eq!(code("add2: { a: _, b: _, is: a + b }; x: { a: 1, b: 2, c: 3, ..add2 }.is;"), "E-UNKNOWN-FIELD");
    assert_eq!(code("v: { x: 1 }.y;"), "E-KEY-MAYBE-ABSENT");
    assert_eq!(code("v: [10, 20].1;"), "ok");
    assert_eq!(code("v: [10, 20].5;"), "E-INDEX-UNPROVEN");
    assert_eq!(code("f: { x: Int32, is: match x { 0 => 1, 1 => 2 } }; export f as F;"), "E-NONEXHAUSTIVE");
    assert_eq!(code("v: match 3 { 0 => 1, _ => 2 };"), "ok");
    assert_eq!(code("v: 1 + \"a\";"), "E-NO-BEHAVIOUR");
    assert_eq!(code("f: { x: Float64, is: x + 1 }; g: { n: Int32, is: { x: 2.5, ..f }.is + n }; export g as G;"), "E-NUMBER-MIX");
    assert_eq!(code("v: Str; v: 3;"), "E-REFUTED");
    assert_eq!(code("v: 3; v: Str;"), "E-REFUTED");
    assert_eq!(code("3 -> v"), "E-SYNTAX");
    assert_eq!(code("f: { x: Int, is: x }; export f as F;"), "E-EXPORT");
}

#[test]
fn errors_of_the_notation() {
    // nothing is called, and `=` gives no name a value
    assert_eq!(code("f: { x: Int32, is: x }; y: f(3);"), "E-SYNTAX");
    assert_eq!(code("x = 3;"), "E-SYNTAX");
    // match arms are apart, and there is one `_` at most
    assert_eq!(code("v: match 3 { > 0 => 1, > 2 => 2, _ => 3 };"), "E-OVERLAP");
    assert_eq!(code("f: { x: Int32, is: match x { > 0 => 1, > 5 => 2, _ => 3 } }; export f as F;"), "E-OVERLAP");
    assert_eq!(code("f: { x: Int32, is: match x { > 0 => 1, 0 => 2, _ => 3 } }; export f as F;"), "ok");
    assert_eq!(code("v: match 3 { 0 => 1, _ => 2, _ => 3 };"), "E-SYNTAX");
    // two statements about one name nest
    assert_eq!(code("a: Int8; a: > 100;"), "E-NOT-NESTED");
    assert_eq!(code("a: Int8 & > 100; a: 120;"), "ok");
    assert_eq!(code("a: Int32; a: 3; b: 7; b: Int8;"), "ok");
    // what is said about an included field lies inside what is already said
    assert_eq!(code("p: { x: 3, y: 4 }; q: { x: 4, ..p };"), "E-NOT-NESTED");
    assert_eq!(code("p: { x: 3, y: 4 }; q: { x: 3, ..p };"), "ok");
    assert_eq!(code("f: { x: Int32, is: x + 1 }; y: { z: 3, ..f }.is;"), "E-UNKNOWN-FIELD");
    // a condition among the fields holds for every value
    assert_eq!(code("S: { lo: Int32, hi: Int32, lo <= hi: true }; s: { lo: 2, hi: 9, ..S };"), "ok");
    assert_eq!(code("S: { lo: Int32, hi: Int32, lo <= hi: true }; s: { lo: 9, hi: 2, ..S };"), "E-REFUTED");
}

#[test]
fn values_and_types() {
    let c = ok("AboveTwo: Int & > 2; c: AboveTwo; c: 3; d: Int; d: c; p: { x: 1, y: 2 }; q: { z: 5, ..p }; qy: q.y; t: [10, 20, 30]; second: t.1; m31: { m: 30, is: m + 1 }.is; Box: { w: Int32, h: Int32, depth: Int32, volume: w * h * depth }; flat: { depth: 1, ..Box }; six: { w: 2, h: 3, ..flat }.volume; Percent: Int & >= 0 & <= 100; fifty: Percent; fifty: 50; ratio: 1000 / 3600; bad: { of: [AboveTwo, 2], ..check }.is; good: { of: [AboveTwo, 7], ..check }.is; four: match ({ of: 3, ..Some }.is) { { of: y, ..Some } => y + 1, None => 0 }; ten: { of: [{ of: 5, ..range }.is, 0, { acc: _, x: _, is: acc + x }], ..fold }.is; doubled: { of: [[1, 2, 3], { x: _, is: x * 2 }], ..map }.is;");
    let get = |n: &str| {
        let mut cx = Cx::new().0;
        let _ = &mut cx;
        match &*c.unit_env.vars.borrow().get(n).unwrap() {
            Slot::Lazy(l, _) => match &*l.state.borrow() {
                LazyState::Done(AV::Known(v)) => v.to_string(),
                _ => panic!("{n} is not known"),
            },
            _ => panic!(),
        }
    };
    assert_eq!(get("qy"), "2");
    assert_eq!(get("second"), "20");
    assert_eq!(get("m31"), "31");
    assert_eq!(get("d"), "3");
    assert_eq!(get("six"), "6");
    assert_eq!(get("fifty"), "50");
    assert_eq!(get("ratio"), "5/18");
    assert!(get("bad").starts_with("Mismatch("));
    assert_eq!(get("good"), "7");
    assert_eq!(get("four"), "4");
    assert_eq!(get("ten"), "10");
    assert_eq!(get("doubled"), "[2 4 6]");
}

#[test]
fn exact_constants_round_once() {
    for text in ["0.1", "2.5e-3", "1e300", "5e-324", "123456789.123456789", "0.30000000000000004", "9007199254740993", "1.7976931348623157e308"] {
        let c = ok(&format!("f: {{ x: Float64, is: x * {text} }}; export f as F;"));
        let t = graph(&c, 0).outputs[0].term;
        let Term::Prim(Op::Mul, a) = &c.cx.terms[t as usize] else { panic!() };
        let Term::Const(Value::F64(got)) = &c.cx.terms[a[1] as usize] else { panic!() };
        assert_eq!(got.to_bits(), text.parse::<f64>().unwrap().to_bits(), "{text}");
    }
    // a chain of constant arithmetic is exact and rounded once at the end
    let c = ok("f: { x: Float64, is: x * (1000 / 3600) }; export f as F;");
    let t = graph(&c, 0).outputs[0].term;
    let Term::Prim(Op::Mul, a) = &c.cx.terms[t as usize] else { panic!() };
    assert!(matches!(&c.cx.terms[a[1] as usize], Term::Const(Value::F64(f)) if *f == 5.0 / 18.0));
    assert_eq!(code("f: { x: Float64, is: x * 10000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000 }; export f as F;"), "E-LITERAL-RANGE");
}
