//! The library's `run` (a run of messages folded into a state), and the data a host reads
//! from a program (`book::data`).

use graph_compiler::book::data::Look;
use graph_compiler::Source;

const COUNTER: &str = r#"
Count: in 0..=99;
tag Inc; tag Reset;
counter: { model: Count, start: 0,
    update: { was: Count, message: Inc | Reset,
              now: Count & match message { Inc => (was + 1) % 100, Reset => 0 } } };
"#;

fn show(src: &str, expr: &str) -> String {
    let p = Source::text(&format!("{src}\nasked: {expr};")).evaluate().unwrap_or_else(|e| panic!("{e}"));
    p.show("asked").unwrap_or_else(|e| panic!("{expr}: {e}"))
}

#[test]
fn a_run_folds_its_messages_in_order() {
    assert_eq!(show(COUNTER, "(run & { update: counter.update, start: 0, messages: [Inc, Inc, Reset, Inc] }).now"), "1");
    assert_eq!(show(COUNTER, "(run & { update: counter.update, start: 7, messages: [] }).now"), "7");
    assert_eq!(show(COUNTER, "(run & { update: counter.update, start: 98, messages: [Inc, Inc, Inc] }).now"), "1");
}

#[test]
fn a_run_is_checked_when_compiling() {
    // two statements about one name: the run, and what it must be
    let ok = format!("{COUNTER}\ncheck: (run & {{ update: counter.update, start: 0, messages: [Inc, Inc, Reset, Inc] }}).now;\ncheck: 1;");
    assert!(Source::text(&ok).evaluate().is_ok());
    let wrong = format!("{COUNTER}\ncheck: (run & {{ update: counter.update, start: 0, messages: [Inc, Inc, Reset, Inc] }}).now;\ncheck: 2;");
    assert!(Source::text(&wrong).evaluate().is_err(), "a run that gives 1 is also 2");
    // an update that leaves its set has no `now`, and a run through it has no value
    let leaves = "Small: in 0..=2; tag Inc;\nup: { was: Small, message: Inc, now: Small & was + 1 };\n\
                  check: (run & { update: up, start: 0, messages: [Inc, Inc, Inc] }).now;";
    assert!(Source::text(leaves).evaluate().is_err(), "a run past the end of `Small` builds");
    // a message the update does not take
    let foreign = format!("{COUNTER}\ntag Other;\ncheck: (run & {{ update: counter.update, start: 0, messages: [Inc, Other] }}).now;");
    assert!(Source::text(&foreign).evaluate().is_err());
}

#[test]
fn a_host_reads_values_as_data_and_gives_values_back() {
    let p = Source::text(COUNTER).evaluate().unwrap();
    let c = p.eval_expr("counter", &[]).unwrap();
    // the counter waits for its model: its `model` is not known
    let model = p.field_of(&c, "model").unwrap().unwrap();
    assert!(matches!(p.look(&model).unwrap(), Look::NotKnown));
    assert!(p.field_of(&c, "nope").unwrap().is_none());
    // give it, with a name bound to the handle
    let now = p.eval_expr("(c.update & { was: 4, message: Inc }).now", &[("c", &c)]).unwrap();
    assert!(matches!(p.look(&now).unwrap(), Look::Number(n) if n == "5"));
    assert_eq!(p.literal(&now).unwrap(), "5");
    let tag = p.eval_expr("[Inc, Reset]", &[]).unwrap();
    let Look::List(items) = p.look(&tag).unwrap() else { panic!() };
    assert!(matches!(p.look(&items[1]).unwrap(), Look::Tag(t) if t == "Reset"));
    let s = p.eval_expr("{ b: true, a: \"x\" }", &[]).unwrap();
    assert!(matches!(p.look(&s).unwrap(), Look::Struct(f) if f == ["a", "b"]));
    assert_eq!(p.literal(&s).unwrap(), "{ a: \"x\", b: true }");
    // a value outside its set has none
    assert!(p.eval_expr("(c.update & { was: 4, message: 3 }).now", &[("c", &c)]).is_err());
    assert!(p.eval_expr("counter & { model: 100 }", &[]).is_err());
}

#[test]
fn a_field_may_read_itself_by_position() {
    // section 8's `sums`, as a field of a struct: what `run` is made of
    let src = "acc: { xs: List, sums: [0, ..[sums[at] + xs[at] for at in 0..xs.len]], total: sums[xs.len] };";
    assert_eq!(show(src, "(acc & { xs: [1, 2, 3] }).sums"), "[0, 1, 3, 6]");
    assert_eq!(show(src, "(acc & { xs: [1, 2, 3] }).total"), "6");
    assert_eq!(show("t: { v: [1, ..[v[at] * 2 for at in 0..4]] };", "t.v"), "[1, 2, 4, 8, 16]");
    // a field that needs itself with nowhere to start still has no value
    assert!(Source::text("t: { n: n - 1 };\nasked: t.n;").evaluate().is_err());
}

