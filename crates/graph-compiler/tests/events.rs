//! The event runtime (`book::events`): the cases of `DESIGN_EVENTS.md`, handed events one at
//! a time and checked against what the program shows and sends.

use graph_compiler::book::events::App;

fn app(src: &str) -> App {
    match App::new(src) {
        Ok((a, _)) => a,
        Err(e) => panic!("{e}"),
    }
}

fn show(app: &mut App, path: &str) -> String {
    app.show(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const COUNTER: &str = r#"
OnClick: { id };
Counter: Receiver: { count: events_in.len };
counter: Counter: { id };
"#;

#[test]
fn a_click_counter_counts_what_it_receives() {
    let mut a = app(COUNTER);
    assert_eq!(show(&mut a, "counter.count"), "0");
    let out = a.handle("OnClick: { to: counter }").unwrap();
    assert!(out.is_empty(), "{out:?}");
    assert_eq!(show(&mut a, "counter.count"), "1");
    a.handle("OnClick: { to: counter }").unwrap();
    assert_eq!(show(&mut a, "counter.count"), "2");
}
