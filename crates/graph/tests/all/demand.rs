//! The Rust side is demand-driven (the designer, 2026-11-24; OPEN_QUESTIONS 81): nothing is
//! worked out until an output is read, reading one works out only the steps it needs, each
//! step is kept until an input it reads changes, and `update` changes the inputs at once and
//! forgets only what an input that changed reaches. Each step here is a Rust function that
//! counts its runs.

use std::cell::Cell;

thread_local! {
    static SLOW: Cell<u32> = const { Cell::new(0) };
    static FAST: Cell<u32> = const { Cell::new(0) };
}

pub fn slow(x: i32) -> i64 {
    SLOW.with(|c| c.set(c.get() + 1));
    x as i64 * 1000
}

pub fn fast(x: i32) -> i64 {
    FAST.with(|c| c.set(c.get() + 1));
    x as i64 + 1
}

fn runs() -> (u32, u32) {
    (SLOW.with(Cell::get), FAST.with(Cell::get))
}

mod two {
    graph::graph! {
        extern slow: fn (Int32) => Int64 = crate::demand::slow;
        extern fast: fn (Int32) => Int64 = crate::demand::fast;
        Two: {
            a: Int32, b: Int32,
            big:   (slow: { inputs: [a] }).value,
            small: (fast: { inputs: [b] }).value,
            both:  big + small,
        };
        Two.build.visible: true;
    }
}

#[test]
fn reading_one_output_works_out_only_its_steps() {
    use two::*;
    let start = runs();
    let g = Two::new(TwoInputs { a: 2, b: 3 });
    assert_eq!(runs(), start, "`new` works nothing out");
    assert_eq!(g.small(), 4);
    assert_eq!(runs(), (start.0, start.1 + 1), "only `small` is worked out");
    assert_eq!(g.small(), 4);
    assert_eq!(runs(), (start.0, start.1 + 1), "and kept");
    assert_eq!(g.both(), 2004);
    assert_eq!(runs(), (start.0 + 1, start.1 + 1), "`both` works out `big`, and reads the `small` kept");
}

#[test]
fn update_forgets_only_what_a_changed_input_reaches() {
    use two::*;
    let mut g = Two::new(TwoInputs { a: 2, b: 3 });
    assert_eq!(g.both(), 2004);
    let start = runs();
    g.update(|i| i.b = 5);
    assert_eq!(g.both(), 2006);
    assert_eq!(runs(), (start.0, start.1 + 1), "`big` reads only `a`: kept");
    // an update that changes nothing forgets nothing
    g.update(|i| {
        i.a = 2;
        i.b = 5;
    });
    assert_eq!(g.both(), 2006);
    assert_eq!(runs(), (start.0, start.1 + 1));
    // several inputs at once
    g.update(|i| {
        i.a = 1;
        i.b = 1;
    });
    assert_eq!(g.to_outputs(), TwoOutputs { big: 1000, small: 2, both: 1002 });
    assert_eq!(runs(), (start.0 + 1, start.1 + 2));
    assert_eq!(*g.inputs(), TwoInputs { a: 1, b: 1 });
}

mod span {
    graph::graph! {
        Count: Int32: >= 0: <= 999;
        Span: { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };
        Span.build.visible: true;
    }
}

const SPAN: &str = "Count: Int32: >= 0: <= 999;\nSpan: { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };";

/// The evaluator's `width` for these inputs, or `None` when it refuses them.
fn evaluated(lo: i32, hi: i32) -> Option<String> {
    let src = format!("{SPAN}\nasked: (Span: {{ lo: {lo}, hi: {hi} }}).width;");
    graph_compiler::Source::text(&src).evaluate().ok()?.show("asked").ok()
}

#[test]
fn inputs_valid_only_together_change_together_and_a_refused_update_changes_nothing() {
    use span::*;
    let c = |v| Count::new(v).unwrap();
    let mut g = Span::new(SpanInputs { lo: c(2), hi: c(9) }).unwrap();
    assert_eq!(g.width().to_string(), evaluated(2, 9).unwrap());
    // one at a time, the first is refused (20 > 9), and so is it by the evaluator
    assert!(g.set_lo(c(20)).is_err());
    assert_eq!(evaluated(20, 9), None);
    assert_eq!(*g.inputs(), SpanInputs { lo: c(2), hi: c(9) });
    // together they go through
    g.update(|i| {
        i.lo = c(20);
        i.hi = c(30);
    })
    .unwrap();
    assert_eq!(g.width().to_string(), evaluated(20, 30).unwrap());
    // refused as a whole: the inputs and the outputs stay as they were
    let e = g
        .update(|i| {
            i.lo = c(50);
            i.hi = c(40);
        })
        .unwrap_err();
    assert_eq!((e.set, e.inputs), ("Span", "lo, hi"));
    assert_eq!(evaluated(50, 40), None);
    assert_eq!(*g.inputs(), SpanInputs { lo: c(20), hi: c(30) });
    assert_eq!(g.width(), 10);
    // a value outside `Count` is not a `Count`, and the evaluator refuses it too
    assert!(Count::new(1000).is_err());
    assert_eq!(evaluated(0, 1000), None);
}
