//! The runtime that keeps state (`graph_html::App`): the counters of
//! `crates/graph/examples/state`, one for each contract, clicked as a browser clicks them.

use graph_html::app::{App, AppError, Event, State};
use graph_html::patch::{Command, Dom};
use std::path::PathBuf;

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../graph/examples/state").join(format!("{name}.graph"))
}

fn mount(name: &str) -> App {
    App::from_file(example(name), "page").unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A program of the test's own, with the HTML library.
fn program(src: &str, root: &str) -> App {
    let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("html.graph");
    let src = format!("include \"{}\";\n{src}", lib.display());
    App::new(&src, root).unwrap_or_else(|e| panic!("{e}"))
}

/// The number a counter shows: the text of the `span` after the element with this address.
fn shown(app: &App, at: &str) -> String {
    let html = app.html();
    let start = html.find(&format!("data-graph-key=\"{at}/inc\"")).unwrap_or_else(|| panic!("no `{at}` in {html}"));
    let before = &html[..start];
    let span = before.rfind("<span>").unwrap();
    before[span + 6..].split('<').next().unwrap().to_string()
}

fn click(app: &mut App, at: &str) -> Vec<Command> {
    app.handle(&Event::click(at)).unwrap_or_else(|e| panic!("{at}: {e}"))
}

fn clicks(app: &mut App, counter: &str, which: &[&str]) {
    for w in which {
        click(app, &format!("{counter}/{w}"));
    }
}

const RUN: &[&str] = &["inc", "inc", "reset", "inc"];

#[test]
fn each_counter_clicked_plus_plus_reset_plus_shows_one() {
    for style in ["fields", "reducer_local", "event_log"] {
        let mut app = mount(style);
        assert_eq!(shown(&app, "a"), "0", "{style}");
        clicks(&mut app, "a", RUN);
        assert_eq!(shown(&app, "a"), "1", "{style}: {}", app.html());
    }
    // one model for the page: the counters have no contract, so their clicks go to the page
    let mut app = mount("reducer_global");
    clicks(&mut app, "a", RUN);
    assert_eq!(shown(&app, "a"), "1");
    assert_eq!(app.state(""), Some(&State::Reducer { model: "{ a: 1, b: 0 }".into(), messages: None }));
}

#[test]
fn each_counter_keeps_its_own_state_by_key() {
    for style in ["fields", "reducer_local", "event_log", "reducer_global"] {
        let mut app = mount(style);
        clicks(&mut app, "a", &["inc", "inc", "inc"]);
        clicks(&mut app, "b", &["inc"]);
        assert_eq!((shown(&app, "a"), shown(&app, "b")), ("3".into(), "1".into()), "{style}");
    }
    let mut app = mount("fields");
    clicks(&mut app, "b", &["inc", "inc"]);
    assert_eq!(app.state("a"), Some(&State::Fields([("count".to_string(), "0".to_string())].into())));
    assert_eq!(app.state("b"), Some(&State::Fields([("count".to_string(), "2".to_string())].into())));
    let mut app = mount("event_log");
    clicks(&mut app, "a", &["inc", "reset"]);
    assert_eq!(app.state("a"), Some(&State::Log(vec!["Inc".into(), "Reset".into()])));
}

#[test]
fn a_click_answers_the_commands_that_change_the_page_and_they_do() {
    let mut app = mount("reducer_local");
    let before = app.render();
    let ops = click(&mut app, "a/inc");
    assert!(matches!(&ops[..], [Command::SetText { text, .. }] if text == "1"), "{ops:?}");
    // the commands turn the page as it was into the page as it is
    let mut dom = Dom::page(&before.nodes);
    dom.apply(&ops);
    assert_eq!(dom.settled(), Dom::page(app.nodes()).settled());
    // a handler is not written out; the element says where it is and what it listens to
    assert!(before.html.contains("<button data-graph-key=\"a/inc\" data-graph-on=\"click\">+1</button>"), "{}", before.html);
    assert!(!before.html.contains("onclick"));
}

#[test]
fn a_component_whose_key_leaves_the_page_leaves_its_state() {
    let src = r#"
Count: in 0..=999;
Inc: tag;
counter: Fields: { count: Count, start: { count: 0 }, view: div: { body: [
    span: { body: f"{count}" },
    button: { key: "inc", body: "+1", onclick: { count: [^count + 1, 999].min } } ] } };
page: Fields: { shown: [Str; _], start: { shown: ["x", "y"] }, view: div: { body: [
    button: { key: "drop-x", body: "drop x", onclick: { shown: [one for one: != "x" in ^shown] } },
    button: { key: "add-x",  body: "add x",  onclick: { shown: [..^shown, "x"] } },
    ..[counter: { key: one } for one in shown] ] } };
"#;
    let mut app = program(src, "page");
    clicks(&mut app, "x", &["inc", "inc"]);
    clicks(&mut app, "y", &["inc"]);
    assert_eq!(shown(&app, "x"), "2");
    click(&mut app, "drop-x");
    assert!(app.state("x").is_none());
    assert!(matches!(app.handle(&Event::click("x/inc")), Err(AppError::NoTarget(_))));
    click(&mut app, "add-x");
    // back, from its start; `y` kept its own
    assert_eq!((shown(&app, "x"), shown(&app, "y")), ("0".into(), "1".into()));
}

#[test]
fn a_fields_click_is_read_from_the_page_as_it_is_and_was_is_compare_and_set() {
    // two clicks before the browser has the page drawn after the first: each is the handler
    // of the page as the runtime last drew it, so neither is stale
    let mut app = mount("fields");
    let first = app.render();
    app.handle(&Event::click("a/inc")).unwrap();
    app.handle(&Event::click("a/inc")).unwrap();
    assert_eq!(shown(&app, "a"), "2");
    assert_ne!(first.html, app.html());
    // a handler that says what it was worked out from is refused when that is not so now
    let src = r#"
Count: in 0..=999;
counter: Fields: { count: Count, start: { count: 0 }, view: div: { body: [
    span: { body: f"{count}" },
    button: { key: "inc", body: "+1", onclick: { was: { count: ^^count }, count: [^count + 1, 999].min } },
    button: { key: "five", body: "from 5 to 0", onclick: { was: { count: 5 }, count: 0 } } ] } };
page: div: { body: counter: { key: "c" } };
"#;
    let mut app = program(src, "page");
    clicks(&mut app, "c", &["inc", "inc"]);
    let refused = app.handle(&Event::click("c/five")).unwrap_err();
    let AppError::Refused { refusals, .. } = &refused else { panic!("{refused}") };
    assert_eq!(refusals.len(), 1);
    assert!(refusals[0].1.contains("compare-and-set"), "{refused}");
    assert_eq!(shown(&app, "c"), "2");
    clicks(&mut app, "c", &["inc", "inc", "inc"]);
    click(&mut app, "c/five");
    assert_eq!(shown(&app, "c"), "0");
}

#[test]
fn a_click_nobody_takes_is_an_error_that_names_each_refusal() {
    // no contract anywhere around the element
    let mut app = program("Inc: tag;\npage: div: { body: button: { key: \"go\", onclick: Inc } };", "page");
    let e = app.handle(&Event::click("go")).unwrap_err();
    assert!(matches!(&e, AppError::Refused { refusals, .. } if refusals.is_empty()), "{e}");
    // a message the counter's update does not take, and a page that keeps none either
    let src = r#"
Inc: tag; Other: tag;
counter: Reducer: { model: Int32, start: 0,
    update: { was: Int32, message: Inc, now: match message { Inc => was + 1 } },
    view: div: { body: [span: { body: f"{model}" }, button: { key: "inc", onclick: Inc }, button: { key: "bad", onclick: Other }] } };
page: div: { body: counter: { key: "c" } };
"#;
    let mut app = program(src, "page");
    let e = app.handle(&Event::click("c/bad")).unwrap_err();
    let AppError::Refused { event, refusals } = &e else { panic!("{e}") };
    assert_eq!(event.target, "c/bad");
    assert_eq!(refusals.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["c"]);
    assert!(e.to_string().contains("no component took"), "{e}");
    assert!(matches!(app.handle(&Event::click("nowhere")), Err(AppError::NoTarget(_))));
    assert!(matches!(app.handle(&Event::input("c/inc", "x")), Err(AppError::NoHandler { .. })));
    // nothing changed
    assert_eq!(app.state("c"), Some(&State::Reducer { model: "0".into(), messages: None }));
    // a refused message goes out to the next component that takes it
    let src = r#"
Inc: tag; Shout: tag;
inner: Reducer: { model: Int32, start: 0,
    update: { was: Int32, message: Inc, now: match message { Inc => was + 1 } },
    view: div: { body: [button: { key: "inc", onclick: Inc }, button: { key: "shout", onclick: Shout }] } };
page: Reducer: { model: Int32, start: 0,
    update: { was: Int32, message: Shout, now: match message { Shout => was + 10 } },
    view: div: { body: [span: { body: f"{model}" }, inner: { key: "in" }] } };
"#;
    let mut app = program(src, "page");
    click(&mut app, "in/shout");
    click(&mut app, "in/inc");
    assert_eq!(app.state(""), Some(&State::Reducer { model: "10".into(), messages: None }));
    assert_eq!(app.state("in"), Some(&State::Reducer { model: "1".into(), messages: None }));
}

#[test]
fn a_handler_that_waits_for_value_is_given_the_text_typed() {
    let src = r#"
Typed: { kind: "typed", value: Str };
Clear: tag;
box: Fields: { draft: Str, start: { draft: "" }, view: div: { body: [
    input: { key: "in", value: draft, oninput: { value: Str, draft: value } },
    span: { body: draft.upper } ] } };
notes: Reducer: { model: [Str; _], start: [],
    update: { was: [Str; _], message: Typed | Clear,
              now: match message { typed: Typed => [..was, typed.value], Clear => [] } },
    view: div: { body: [
        input: { key: "in", onchange: Typed },
        button: { key: "clear", onclick: Clear },
        ul: { body: [li: { body: one } for one in model] } ] } };
page: div: { body: [box: { key: "box" }, notes: { key: "notes" }] };
"#;
    let mut app = program(src, "page");
    app.handle(&Event::input("box/in", "hi <b>")).unwrap();
    assert!(app.html().contains("<span>HI &lt;B&gt;</span>"), "{}", app.html());
    assert!(app.html().contains("value=\"hi &lt;b&gt;\""), "{}", app.html());
    app.handle(&Event::new("notes/in", "change", Some("one".into()))).unwrap();
    app.handle(&Event::new("notes/in", "change", Some("two \"quoted\"".into()))).unwrap();
    assert!(app.html().contains("<ul><li>one</li><li>two &quot;quoted&quot;</li></ul>"), "{}", app.html());
    click(&mut app, "notes/clear");
    assert!(app.html().contains("<ul></ul>"));
}

#[test]
fn kept_messages_can_be_undone_and_replayed() {
    let mut app = mount("reducer_local");
    clicks(&mut app, "k", RUN);
    assert_eq!(
        app.state("k"),
        Some(&State::Reducer { model: "1".into(), messages: Some(vec!["Inc".into(), "Inc".into(), "Reset".into(), "Inc".into()]) })
    );
    // the counters that do not keep them keep none
    clicks(&mut app, "a", RUN);
    assert_eq!(app.state("a"), Some(&State::Reducer { model: "1".into(), messages: None }));
    app.undo("k").unwrap();
    assert_eq!(shown(&app, "k"), "0");
    app.undo("k").unwrap();
    assert_eq!(shown(&app, "k"), "2");
    app.replay("k").unwrap();
    assert_eq!(shown(&app, "k"), "2");
    assert!(matches!(app.undo("a"), Err(AppError::NoComponent(_))));
}

#[test]
fn rust_gives_the_page_its_inputs_and_each_component_keeps_its_state() {
    let src = r#"
Count: in 0..=999;
counter: Fields: { count: Count, start: { count: 0 }, view: div: { body: [
    span: { body: f"{count}" },
    button: { key: "inc", body: "+1", onclick: { count: [^count + 1, 999].min } } ] } };
page: { title: Str, view: div: { body: [h1: { body: title }, counter: { key: "c" }] } };
"#;
    let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("html.graph");
    let src = format!("include \"{}\";\n{src}", lib.display());
    // a page that waits for an input cannot be drawn until Rust gives it
    assert!(matches!(App::new(&src, "page"), Err(AppError::Draw(_))));
    let mut app = App::with_inputs(&src, None, "page", &[("title", "\"Hi\"")]).unwrap();
    clicks(&mut app, "c", &["inc"]);
    let ops = app.give("title", "\"Hello\"").unwrap();
    assert!(matches!(&ops[..], [Command::SetText { text, .. }] if text == "Hello"), "{ops:?}");
    assert_eq!(shown(&app, "c"), "1");
}


#[test]
fn a_component_whose_view_is_a_match_of_two_elements() {
    // a row with no contract whose `view` is one element or another, chosen by a field
    let src = "row: Component: { open: Bool, view: match open {\n\
                   true  => p: { key: \"r\", body: \"open\" },\n\
                   false => span: { key: \"r\", body: \"shut\" },\n\
               } };\n\
               Flip: tag;\n\
               page: Reducer: { model: Bool, start: false,\n\
                   update: { was: Bool, message: Flip, now: Bool: not was },\n\
                   view: div: { body: [row: { open: model }, button: { key: \"flip\", onclick: Flip }] } };";
    let mut app = program(src, "page");
    assert!(app.html().contains("<span>shut</span>") && app.html().contains("data-graph-key=\"flip\""), "{}", app.html());
    click(&mut app, "flip");
    assert!(app.html().contains("<p>open</p>"), "{}", app.html());
}

#[test]
fn what_an_event_works_out_is_let_go_of_after_it() {
    // a page kept warm for long: the values each click worked out are freed after it (a
    // struct's fields are worked out in its own scope, so it holds itself), and the caches
    // keep only what can be met again, letting go of the rest as they grow: what is alive
    // stays bounded however many clicks there are
    let mut app = mount("reducer_global");
    clicks(&mut app, "a", &["inc"; 10]);
    let after_ten = app.values_alive();
    let mut most = 0;
    for _ in 0..10 {
        clicks(&mut app, "a", &["inc"; 25]);
        most = most.max(app.values_alive());
    }
    assert!(most <= 3 * after_ten, "{after_ten} values alive after 10 clicks, up to {most} after 260");
    assert_eq!(shown(&app, "a"), "260");
}
