//! Temporary: the generated code of the demand-driven round builds (each program's module).
#![allow(dead_code, unused_imports)]
mod sensor { graph::graph! { include "examples/sensor/sensor.graph"; } }
mod page { graph::graph! { include "examples/reactive_page/page.graph"; } }
mod card { graph::graph! { include "examples/components/card.graph"; } }
mod pace { graph::graph! { include "examples/units_book/pace.graph"; } }
mod clamp { graph::graph! {
    clamp: { n: Int32, value: Int8: n };
    room:  { w: Int32, h: Int32, left: w % h };
    s:     { n: Int32, n > 0: true, small: Int8: n };
    clamped: { n: Int32, value: Int8: match n { m: Int8 => m, > 127 => 127, _ => -128 } };
    export clamp; export room; export s; export clamped;
} }
mod typed { graph::graph! {
    Count: Int32: >= 0: <= 999;
    Age:   Count;
    Small: Count: < 10;
    Span:  { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };
    Ages:  { a: Age, b: Small, total: a + b };
    export Span; export Ages;
} }
mod counter { graph::graph! {
    Count: 0..=999;
    tag Inc;
    tag Reset;
    step: { was: Count, message: Inc | Reset,
        now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };
    export step;
} }
mod sc { graph::graph! {
    scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
    acc:   { step: Int32, total: Int64, grown: total + step,
             next: { total: Int64: match grown { t: Int64 => t, _ => 0 } },
             big: next.total > 5 };
    export scale; export acc;
} }
mod lists { graph::graph! {
    tagged: { p: [Str, Int32: > 0], label: p[0], after: p[1] + 1 };
    pairs:  { xs: [Int32: > 0, Str; <= 3], n: xs.len };
    shapes: { xs: [Int32; _], alternating: xs is [Int32: > 0, Int32: < 0; _],
              has_zero: xs is [.._, 0, .._] };
    ends:   { xs: [Int32; _], both: match xs { [a, ..m, b] => a + b + m.len, _ => 0 } };
    export tagged; export pairs; export shapes; export ends;
} }
mod choices { graph::graph! {
    one:    { x: (Int32: > 0) | Str, n: match x { i: Int32 => i + 1, s: Str => s.len } };
    maybe:  { x: Int32 | Str | None, n: match x { i: Int32 => i, s: Str => s.len, None => -1 } };
    Flag:   Int32 | Bool;
    flags:  { xs: [Flag; _], n: xs.len, first: match xs { [x, .._] => x, _ => false } };
    column: { xs: [Float64; <= 3] | [Str; _], n: xs.len, first: match xs { [x, .._] => x, _ => "none" } };
    export one; export maybe; export flags; export column;
} }
mod shares { graph::graph! {
    THIRD:  1 / 3;
    split:  { cents: Int32: >= 0, people: Int32: >= 1: <= 12, each: cents / people, over: each > 100 };
    scaled: { amount: Rational: >= 0, by: Int32: >= 1: <= 8, out: amount * by / 3 };
    export THIRD; export split; export scaled;
} }
mod overlap { graph::graph! {
    n: Int32;
    Pair: { x: Int32, d: x * 2, t: f "{x}" };
    A: { n, p: Pair: { x: n }, twice: p.d };
    B: { n, q: Pair: { x: n } };
    export A; export B;
} }

#[test]
fn smoke() {
    let mut s = typed::Span::new(typed::SpanInputs { lo: typed::Count::new(2).unwrap(), hi: typed::Count::new(9).unwrap() }).unwrap();
    assert_eq!(s.width(), 7);
    s.update(|i| { i.lo = typed::Count::new(20).unwrap(); i.hi = typed::Count::new(30).unwrap(); }).unwrap();
    assert_eq!(s.width(), 10);
}
