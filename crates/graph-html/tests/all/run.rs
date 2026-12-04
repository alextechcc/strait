//! A program on events with its page (`graph_html::run`): what a browser reports is found in
//! the page as it is now and handed in, and what comes back for the browser is commands that
//! turn the page it shows into the program's `inner`.

use graph_html::commands;
use graph_html::patch::{Command, Dom, Node, Step};
use graph_html::run::{parse_path, BrowserEvent, Out, Running};
use graph_compiler::book::include::Files;
use std::path::PathBuf;

/// A program of the test's own, with the HTML library.
fn start(src: &str) -> (Running, Dom) {
    let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("html.graph");
    let src = format!("include \"{}\";\n{src}", lib.display());
    let (mut run, first) = Running::new(&src, None, Files::Read).unwrap_or_else(|e| panic!("{e}"));
    let mut page = Dom::page::<Node>(&[]);
    carry_out(&mut page, &first);
    check(&mut run, &page);
    (run, page)
}

/// Carries out each `Patch` on `page`; gives the commands, and the kinds of the rest.
fn carry_out(page: &mut Dom, out: &[Out]) -> (Vec<Command>, Vec<String>) {
    let mut commands = Vec::new();
    let mut others = Vec::new();
    for o in out {
        match o {
            Out::Patch { page: from, commands: cs } => {
                assert_eq!(from, "page");
                page.apply(cs);
                commands.extend(cs.iter().cloned());
            }
            Out::Other(s) => others.push(s.kind()),
        }
    }
    (commands, others)
}

/// The page the browser shows is the program's `inner`.
fn check(run: &mut Running, page: &Dom) {
    let html = run.page_html("page").unwrap_or_else(|e| panic!("{e}"));
    let want = Dom::page(&graph_html::patch::parse(&html)).settled();
    assert_eq!(page.clone().settled(), want, "the page shown is not the page's `inner`");
}

fn at(steps: &[Step]) -> Vec<Step> {
    steps.to_vec()
}

fn report(run: &mut Running, page: &mut Dom, e: BrowserEvent) -> (String, Vec<Command>, Vec<String>) {
    let (text, out) = run.interact("page", &e).unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let (cs, others) = carry_out(page, &out);
    check(run, page);
    (text, cs, others)
}

const COUNTER: &str = r#"
Increment: { id };
Counter: EventHandler: Button: { event: Init | Click | Increment, count: events.len, inner: f"{count}" };
counter: Counter: { id };
panel: EventHandler: Button: { id, send: match event { Click => Increment: { to: counter }, Init => None }, inner: "+1" };
Field: EventHandler: P: {
    event: Init | InputEvent,
    typed:  match events { [] => "", [t, ..] => t.target.value },
    inner:  [Input: { value: typed }, f"<{typed}>"],
};
name: Field: { id };
page: BrowserPage: { id, inner: Div: { inner: [counter, panel, name] } };
"#;

/// The step to an element that takes events: its address (`data-at`).
fn key(k: &str) -> Step {
    Step::Key(k.into())
}

#[test]
fn a_click_goes_to_the_nearest_thing_around_the_element_that_takes_it() {
    let (mut run, mut page) = start(COUNTER);
    // an element that takes events is written with its address: the browser knows it listens
    assert!(run.page_html("page").unwrap().contains("data-at=\"counter\""));
    // a click on the panel: the panel takes it and sends the counter an `Increment`; the
    // counter's text changes
    let (text, cs, others) = report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), key("panel")])));
    assert!(text.starts_with("Click: { to: page.inner.inner[1], "), "{text}");
    assert!(others.is_empty());
    assert_eq!(cs.len(), 1, "{cs:?}");
    assert!(matches!(&cs[0], Command::TextChange { text, .. } if text == "1"), "{cs:?}");
    assert_eq!(run.show("counter.count").unwrap(), "1");
    // a click on the counter itself
    report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), key("counter")])));
    assert_eq!(run.show("counter.count").unwrap(), "2");
}

#[test]
fn what_is_typed_is_the_events_target_value() {
    let (mut run, mut page) = start(COUNTER);
    // typed into the box inside the field: the field around it takes the `InputEvent`
    let (text, _, _) = report(&mut run, &mut page, BrowserEvent::input(at(&[Step::Place(0), key("name"), Step::Place(0)]), "Ann \"A\""));
    assert!(text.starts_with("InputEvent: { to: page.inner.inner[2], target: { value: \"Ann \\\"A\\\"\""), "{text}");
    assert_eq!(run.show("name.typed").unwrap(), "\"Ann \\\"A\\\"\"");
}

#[test]
fn an_element_with_nothing_around_that_takes_events_or_not_there_hands_nothing_in() {
    let (mut run, _) = start(COUNTER);
    let n = run.log().len();
    assert!(run.interact("page", &BrowserEvent::click(at(&[Step::Place(0)]))).is_err());
    assert!(run.interact("page", &BrowserEvent::click(at(&[Step::Place(0), Step::Place(9)]))).is_err());
    assert_eq!(run.log().len(), n);
}

// a todo list: the list takes the form's `Submit` as it passes up from the form; each row's box
// and button take their own clicks and send the row its own kinds, which go to the nearest
// thing around them that takes them, the row
const TODOS: &str = r#"
Toggle: { id };
Delete: { id };

Row: EventHandler: Li: {
    event:      Init | Toggle | Delete,
    words:      Str,
    done:       [t for t: Toggle in events].len % 2 == 1,
    deleted:    events is [.., _: Delete, ..],
    on_removed: FadeOut: { ms: 200 },
    box:        Input: EventHandler: { id, type: "checkbox", checked: done, send: match event { Click => Toggle, Init => None } },
    remove:     Button: EventHandler: { id, send: match event { Click => Delete, Init => None }, inner: "x" },
    inner:      [box, Span: { inner: words }, remove],
};
Todos: EventHandler: Div: {
    event: Init | Submit,
    // (not `a`: with html.graph, `a` is the link element, and a pattern naming it tests for it)
    rows: OrderedMap: { pairs: [[added.place, Row: { id: id[added.place], words: added.target.value }] for added in events.reversed] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    inner: [
        Form: { inner: Input: { name: "title" } },
        Ul: { inner: KeyedRows: { rows: kept } },
    ],
};
todos: Todos: { id };
page: BrowserPage: { id, inner: todos };
"#;

#[test]
fn a_todo_added_is_one_insert_by_key_and_a_delete_fades() {
    let (mut run, mut page) = start(TODOS);
    let form = || at(&[key("todos"), Step::Place(0)]);
    let submit = |v: &str| BrowserEvent { at: form(), name: "submit".into(), value: Some(v.into()), time_ms: None };
    let (text, cs, _) = report(&mut run, &mut page, submit("milk"));
    assert!(text.starts_with("Submit: { to: page.inner, target: { value: \"milk\""), "{text}");
    assert_eq!(cs.len(), 1, "{cs:?}");
    // each row is keyed by the place of its `Submit`
    let row_key = |run: &mut Running, i: usize| run.show(&format!("todos.rows.keys[{i}]")).unwrap();
    let first = row_key(&mut run, 0);
    assert!(matches!(&cs[0], Command::Insertion { html, .. } if html.contains(&format!("data-key=\"{first}\""))), "{cs:?}");
    let (_, cs, _) = report(&mut run, &mut page, submit("eggs"));
    assert_eq!(cs.len(), 1, "{cs:?}");
    let second = row_key(&mut run, 1);
    // a click on the second row's box: the box sends `Toggle`, which goes to that row
    let rows = |k: &str, rest: &str| at(&[key("todos"), Step::Place(1), key(k), key(&format!("todos.rows.{k}.{rest}"))]);
    let (text, cs, _) = report(&mut run, &mut page, BrowserEvent::click(rows(&second, "box")));
    assert!(text.starts_with("Click: { to: "), "{text}");
    assert_eq!(run.show(&format!("todos.rows.at[{second}].done")).unwrap(), "true");
    assert_eq!(run.show(&format!("todos.rows.at[{first}].done")).unwrap(), "false");
    assert!(matches!(&cs[..], [Command::AttributeChange { name, .. }] if name == "checked"), "{cs:?}");
    // the first row deleted: it fades out, by its key
    let (_, cs, _) = report(&mut run, &mut page, BrowserEvent::click(rows(&first, "remove")));
    assert_eq!(cs, vec![Command::FadeOut { at: vec![key("todos"), Step::Place(1), key(&first)], ms: 200 }]);
    assert_eq!(run.show("[t.words for t in todos.kept.values]").unwrap(), "[\"eggs\"]");
    // what the page shows is the rows kept, and what is typed goes on into new rows
    report(&mut run, &mut page, submit("tea"));
    assert_eq!(run.show("[t.words for t in todos.kept.values]").unwrap(), "[\"eggs\", \"tea\"]");
}

#[test]
fn a_path_is_read_as_a_browser_writes_it() {
    assert_eq!(
        parse_path(r#"[{"place":0},{"key":"a\"b"},{"key":3}]"#),
        Some(vec![Step::Place(0), Step::Key("a\"b".into()), Step::Key("3".into())])
    );
    assert_eq!(parse_path("[]"), Some(vec![]));
    assert_eq!(parse_path("[{\"x\":1}]"), None);
}

/// The page's HTML, as `commands::nodes` reads the page's `inner`, is what the host sends.
#[test]
fn the_page_html_is_the_inner_with_its_keys() {
    let (mut run, _) = start(TODOS);
    run.handle("Submit: { to: todos, target: { value: \"milk\", checked: false }, time_ms: 0 }").unwrap();
    let html = run.page_html("page").unwrap();
    let key = run.show("todos.rows.keys[0]").unwrap();
    assert!(html.contains(&format!("data-key=\"{key}\"")), "{html}");
    assert!(html.contains("<form><input name=\"title\"></form>"), "{html}");
    let _ = commands::nodes;
}

/// An element that hears is an `EventHandler` taking the browser's kinds (here, the set of its
/// `events`): what the browser reports on it, or on an element inside it, goes to the nearest
/// one around that takes it
/// (an `id` alone makes nothing hear), as the library's event (`Click`, `KeyDown` with its
/// `key`, the element's `target.value`).
#[test]
fn an_element_that_is_an_event_handler_hears_the_browser() {
    let (mut run, mut page) = start(
        r#"
plus: Button: EventHandler: { id, event: Init | Click, inner: "+" };
counter: { count: plus.events.len };
title_box: Input: EventHandler: { id, event: Init | (KeyDown: { key: "Enter" }) };
named: [k.target.value for k in title_box.events][0] or "untitled";
page: BrowserPage: { id, inner: Div: { inner: [plus, Span: { inner: f"{counter.count}" }, title_box] } };
"#,
    );
    let (text, cs, _) = report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), key("plus")])));
    assert!(text.starts_with("Click: { to: "), "{text}");
    assert_eq!(cs.len(), 1, "{cs:?}");
    assert_eq!(run.show("counter.count").unwrap(), "1");
    // another key: nothing hears it
    let key = |k: &str| BrowserEvent { at: at(&[Step::Place(0), key("title_box")]), name: "keydown".into(), value: Some(k.into()), time_ms: None };
    let refused = run.interact("page", &key("a")).unwrap_err();
    assert!(refused.contains("E-EVENTS-REFUSED"), "{refused}");
    let (text, _, _) = report(&mut run, &mut page, key("Enter"));
    assert!(text.starts_with("KeyDown: { to: ") && text.contains("key: \"Enter\""), "{text}");
    assert_eq!(run.show("named").unwrap(), "\"Enter\"");
}
