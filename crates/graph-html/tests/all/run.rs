//! A program on events with its page (`graph_html::run`): what a browser reports is found in
//! the page as it is now and handed in, and what comes back for the browser is commands that
//! turn the page it shows into the program's `view`.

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

/// The page the browser shows is the program's `view`.
fn check(run: &mut Running, page: &Dom) {
    let html = run.page_html("page").unwrap_or_else(|e| panic!("{e}"));
    let want = Dom::page(&graph_html::patch::parse(&html)).settled();
    assert_eq!(page.clone().settled(), want, "the page shown is not the view");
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
OnClick: { id };
Increment: { id };
Counter: EventHandler: Component: { events: [OnClick | Increment; _], count: events.len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
panel: EventHandler: Component: {
    id,
    events:  [OnClick; _],
    send:    match event { _: OnClick => Increment: { to: counter }, _ => None },
    view:    button: { onclick: OnClick, body: "+1" },
};
Typed: { id, value: Str };
Field: EventHandler: Component: { events: [Typed; _], typed: match events[0] { None => "", t => t.value }, view: p: { body: [input: { oninput: Typed, value: typed }, f"<{typed}>"] } };
name: Field: { id };
page: BrowserPage: { id, view: div: { body: [counter, panel, name] } };
"#;

#[test]
fn a_click_goes_to_the_thing_around_the_element_and_is_one_set_text() {
    let (mut run, mut page) = start(COUNTER);
    // the handler is written alone: the browser knows the button listens
    assert!(run.page_html("page").unwrap().contains("<button onclick>0</button>"));
    // a click on the panel's button: the panel hears it, the counter's text changes
    let (text, cs, others) = report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), Step::Place(1)])));
    assert_eq!(text, "(page.view.body[1].view.onclick): { to: page.view.body[1] }");
    assert!(others.is_empty());
    assert_eq!(cs.len(), 1, "{cs:?}");
    assert!(matches!(&cs[0], Command::TextChange { text, .. } if text == "1"), "{cs:?}");
    assert_eq!(run.show("counter.count").unwrap(), "1");
    // a click on the counter itself
    report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), Step::Place(0)])));
    assert_eq!(run.show("counter.count").unwrap(), "2");
}

#[test]
fn what_is_typed_is_given_as_value() {
    let (mut run, mut page) = start(COUNTER);
    let (text, _, _) = report(&mut run, &mut page, BrowserEvent::input(at(&[Step::Place(0), Step::Place(2), Step::Place(0)]), "Ann \"A\""));
    assert_eq!(text, "(page.view.body[2].view.body[0].oninput): { to: page.view.body[2], value: \"Ann \\\"A\\\"\" }");
    assert_eq!(run.show("name.typed").unwrap(), "\"Ann \\\"A\\\"\"");
}

#[test]
fn an_element_with_no_handler_or_not_there_hands_nothing_in() {
    let (mut run, _) = start(COUNTER);
    let n = run.log().len();
    assert!(run.interact("page", &BrowserEvent::click(at(&[Step::Place(0)]))).is_err());
    assert!(run.interact("page", &BrowserEvent::click(at(&[Step::Place(0), Step::Place(9)]))).is_err());
    assert_eq!(run.log().len(), n);
}

const TODOS: &str = r#"
Add:    { id, value: Str };
Toggle: { id };
Delete: { id };

Row: EventHandler: Component: {
    events:  [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in events].len % 2 == 1,
    deleted: events is [.., _: Delete, ..],
    view:    li: { on_removed: FadeOut: { ms: 200 }, body: [
        input: { type: "checkbox", checked: done, onclick: Toggle },
        span: { body: title },
        button: { onclick: Delete, body: "x" },
    ] },
};
Todos: EventHandler: Component: {
    events:  [Add; _],
    // (not `a`: with html.graph, `a` is the link element, and a pattern naming it tests for it)
    rows: OrderedMap: { pairs: [[added.place, Row: { id: id[added.place], title: added.value }] for added in events.reversed] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    view: div: { body: [
        form: { onsubmit: Add, body: input: { name: "title" } },
        ul: { body: keyed_rows: { rows: kept } },
    ] },
};
todos: Todos: { id };
page: BrowserPage: { id, view: todos };
"#;

#[test]
fn a_todo_added_is_one_insert_by_key_and_a_delete_fades() {
    let (mut run, mut page) = start(TODOS);
    let form = || at(&[Step::Place(0), Step::Place(0)]);
    let submit = |v: &str| BrowserEvent { at: form(), name: "submit".into(), value: Some(v.into()), time_ms: None };
    let (text, cs, _) = report(&mut run, &mut page, submit("milk"));
    assert_eq!(text, "(page.view.view.body[0].onsubmit): { to: page.view, value: \"milk\" }");
    assert_eq!(cs.len(), 1, "{cs:?}");
    // each row is keyed by the place of its `Add`
    let key = |run: &mut Running, i: usize| run.show(&format!("todos.rows.keys[{i}]")).unwrap();
    let first = key(&mut run, 0);
    assert!(matches!(&cs[0], Command::Insertion { html, .. } if html.contains(&format!("data-key=\"{first}\""))), "{cs:?}");
    let (_, cs, _) = report(&mut run, &mut page, submit("eggs"));
    assert_eq!(cs.len(), 1, "{cs:?}");
    let second = key(&mut run, 1);
    // a click on the second row's checkbox goes to that row, found by its key
    let (text, cs, _) =
        report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), Step::Place(1), Step::Key(second.clone()), Step::Place(0)])));
    assert_eq!(text, "(page.view.view.body[1].body.shown[1].view.body[0].onclick): { to: page.view.view.body[1].body.shown[1] }");
    assert_eq!(run.show(&format!("todos.rows.at[{second}].done")).unwrap(), "true");
    assert_eq!(run.show(&format!("todos.rows.at[{first}].done")).unwrap(), "false");
    assert!(matches!(&cs[..], [Command::AttributeChange { name, .. }] if name == "checked"), "{cs:?}");
    // the first row deleted: it fades out, by its key
    let (_, cs, _) =
        report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), Step::Place(1), Step::Key(first.clone()), Step::Place(2)])));
    assert_eq!(cs, vec![Command::FadeOut { at: vec![Step::Place(0), Step::Place(1), Step::Key(first.clone())], ms: 200 }]);
    assert_eq!(run.show("[t.title for t in todos.kept.values]").unwrap(), "[\"eggs\"]");
    // what the page shows is the rows kept, and what is typed goes on into new rows
    report(&mut run, &mut page, submit("tea"));
    assert_eq!(run.show("[t.title for t in todos.kept.values]").unwrap(), "[\"eggs\", \"tea\"]");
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

/// The page's HTML, as `commands::nodes` reads the view, is what the host sends.
#[test]
fn the_page_html_is_the_view_with_its_keys() {
    let (mut run, _) = start(TODOS);
    run.handle("Add: { to: todos, value: \"milk\" }").unwrap();
    let html = run.page_html("page").unwrap();
    let key = run.show("todos.rows.keys[0]").unwrap();
    assert!(html.contains(&format!("<li data-key=\"{key}\">")), "{html}");
    assert!(html.contains("<form onsubmit>"), "{html}");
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
plus: button: EventHandler: { id, events: [Click; _], body: "+" };
counter: { count: plus.events.len };
title_box: input: EventHandler: { id, events: [KeyDown: { key: "Enter" }; _] };
named: [k.target.value for k in title_box.events][0] or "untitled";
page: BrowserPage: { id, view: div: { body: [plus, span: { body: f"{counter.count}" }, title_box] } };
"#,
    );
    let (text, cs, _) = report(&mut run, &mut page, BrowserEvent::click(at(&[Step::Place(0), Step::Place(0)])));
    assert!(text.starts_with("Click: { to: "), "{text}");
    assert_eq!(cs.len(), 1, "{cs:?}");
    assert_eq!(run.show("counter.count").unwrap(), "1");
    // another key: nothing hears it
    let key = |k: &str| BrowserEvent { at: at(&[Step::Place(0), Step::Place(2)]), name: "keydown".into(), value: Some(k.into()), time_ms: None };
    let refused = run.interact("page", &key("a")).unwrap_err();
    assert!(refused.contains("E-EVENTS-REFUSED"), "{refused}");
    let (text, _, _) = report(&mut run, &mut page, key("Enter"));
    assert!(text.starts_with("KeyDown: { to: ") && text.contains("key: \"Enter\""), "{text}");
    assert_eq!(run.show("named").unwrap(), "\"Enter\"");
}
