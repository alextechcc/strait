//! The page on events (DESIGN_EVENTS.md, case 11): `BrowserPage` watches each part of its `view`
//! (a thing on each that hears `Changed`), and once an event and all it caused are handled,
//! each part that changed sends the browser a `Patch` of the commands that turn the page it showed into the one it shows now. Each `Patch` is carried out on a page
//! (`graph_html::patch::Dom`), and the page after it is the program's `view`.

use graph_compiler::book::events::{App, Sent};
use graph_html::commands;
use graph_html::patch::{Dom, Node};

const HTML: &str = include_str!("../../html.graph");

// cases 1, 2 and 7 on one page (case 11); the panel's button says where its event goes
const PAGE: &str = r#"
OnClick: { id };
Increment: { id };
Counter: EventHandler: Component: { receive: None | OnClick | Increment, count: received.len, view: button: { onclick: OnClick, disabled: count >= 3, body: f"{count}" } };
counter: Counter: { id };
panel: Component: { view: button: { onclick: Increment: { to: counter }, body: "+1" } };
Load: { id, path: Str };
Read: { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
Viewer: EventHandler: Component: {
    receive: None | Load | ReadCompleted,
    send:    match receive { l: Load => Read: { to: files, path: l.path }, _ => None },
    view:    pre: { body: match receive {
        l: Load          => f"loading {l.path}",
        r: ReadCompleted => r.contents,
        None             => "",
    } },
};
viewer: Viewer: { id };
page: BrowserPage: { id, view: div: { body: [counter, panel, viewer] } };
"#;

/// The page as the program shows it now.
fn shown(app: &mut App) -> Vec<Node> {
    let p = app.program().unwrap_or_else(|e| panic!("{e}"));
    let h = p.eval_expr("page.view", &[]).unwrap_or_else(|e| panic!("{e}"));
    commands::nodes(p, &h).unwrap_or_else(|e| panic!("{e}"))
}

/// Carries out each `Patch` sent to the browser on `page`; the other events sent, by kind.
fn carry_out(app: &mut App, page: &mut Dom, sent: &[Sent]) -> Vec<String> {
    let mut others = Vec::new();
    for s in sent {
        if s.kind() == "Patch" {
            assert_eq!(s.to(), "browser");
            let changes = s.field("changes").unwrap().clone();
            let h = app.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
            let p = app.program().unwrap();
            let cmds = commands::read(p, &h).unwrap_or_else(|e| panic!("{e}"));
            page.apply(&cmds);
        } else {
            others.push(s.kind());
        }
    }
    others
}

#[test]
fn case_11_the_page_sends_what_changed() {
    let (mut app, first) = App::new(&format!("{HTML}\n{PAGE}")).unwrap_or_else(|e| panic!("{e}"));
    // the first page is one Patch: the whole page put in
    assert_eq!(first.len(), 1, "{first:?}");
    let mut page = Dom::page::<Node>(&[]);
    carry_out(&mut app, &mut page, &first);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // a click on the panel: its handler's event, to the counter: the counter's text changes,
    // one `TextChange`, and nothing else
    let out = app.handle("Increment: { to: counter }").unwrap();
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].to_string().contains("TextChange"), "{out:?}");
    assert!(carry_out(&mut app, &mut page, &out).is_empty());
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // opening a file: a Read for files, and the viewer's text
    let out = app.handle("Load: { to: viewer, path: \"a.txt\" }").unwrap();
    assert_eq!(carry_out(&mut app, &mut page, &out), vec!["Read"]);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());
    let read = out.iter().find(|s| s.kind() == "Read").unwrap().clone();
    let out = app.reply(&read, "ReadCompleted: { request, contents: \"hello\" }").unwrap();
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // an event that changes nothing shown sends nothing
    assert!(app.handle("ReadCompleted: { to: viewer, request: Read: { path: \"a.txt\" }, contents: \"hello\" }").unwrap().is_empty());

    // the third click: the button is now `disabled`, one `AttributeChange`, and its text
    app.handle("Increment: { to: counter }").unwrap();
    let out = app.handle("OnClick: { to: counter }").unwrap();
    let texts: Vec<String> = out.iter().map(|s| s.to_string()).collect();
    assert_eq!(out.len(), 2, "{texts:?}");
    assert!(texts[0].contains("AttributeChange") && texts[0].contains("disabled"), "{texts:?}");
    assert!(texts[1].contains("TextChange"), "{texts:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // the library's own patterns read nothing by accident
    let p = app.program().unwrap();
    let read: Vec<String> = p.warnings().iter().filter(|w| w.code == "W-PATTERN-READS").map(|w| w.to_string()).collect();
    assert!(read.is_empty(), "{read:?}");
}

// two counters side by side: the page's `div` holds two buttons of one kind known by no key,
// each holding a text, watched as one part (`inside_parts`' lines)
const COUNTERS_PAGE: &str = r#"
Inc: { id };
Counter: EventHandler: Component: { receive: None | Inc, count: received.len, view: button: { onclick: Inc, body: f"{count}" } };
apples: Counter: { id };
pears:  Counter: { id };
page: BrowserPage: { id, view: div: { body: [apples, pears] } };
"#;

/// A click on a counter is one `TextChange` of its text, the first click too, when both
/// counters showed `0` (the first look's buttons write the same HTML: neither is put in again).
#[test]
fn each_click_on_a_counter_is_one_text_change_the_first_one_too() {
    use graph_html::patch::{Command, Step};
    let (mut app, first) = App::new(&format!("{HTML}\n{COUNTERS_PAGE}")).unwrap_or_else(|e| panic!("{e}"));
    let mut page = Dom::page::<Node>(&[]);
    carry_out(&mut app, &mut page, &first);
    for (to, place, now) in [("apples", 0, "1"), ("apples", 0, "2"), ("pears", 1, "1"), ("pears", 1, "2"), ("apples", 0, "3")] {
        let out = app.handle(&format!("Inc: {{ to: {to} }}")).unwrap_or_else(|e| panic!("{e}"));
        let cmds = commands_sent(&mut app, &out);
        let at = vec![Step::Place(0), Step::Place(place), Step::Place(0)];
        assert_eq!(cmds, [Command::TextChange { at, text: now.into() }], "a click on {to}");
        carry_out(&mut app, &mut page, &out);
        assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled(), "after a click on {to}");
    }
}

/// A todo list on the page (DESIGN_EVENTS.md, case 8): its rows are a keyed list, which the
/// page watches as one part, so adding a row is one `Insertion` by key, and a row leaves by its
/// `on_removed`; a row that stays asks for its own commands.
const TODO_PAGE: &str = r#"
Add: { id, title: Str };
Toggle: { id };
Delete: { id };
Row: EventHandler: Component: {
    receive:   None | Toggle | Delete,
    title:   Str,
    done:    [t for t: Toggle in received].len % 2 == 1,
    deleted: received is [.., Delete, ..],
    view:    li: { on_removed: FadeOut: { ms: 200 }, body: [
        input: { type_: "checkbox", checked: done, onclick: Toggle },
        span: { body: title },
        button: { onclick: Delete, body: "x" },
    ] },
};
Todos: EventHandler: Component: {
    receive: None | Add,
    rows: OrderedMap: { pairs: [[added.place, Row: { id: id[added.place], title: added.title }] for added in received.reversed] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    left: [r for r: { done: false } in kept.values].len,
    view: div: { body: [
        h1: { body: f"{left} left" },
        ul: { body: [li: { class: "head", body: "To do" }, keyed_rows: { rows: kept }] },
    ] },
};
todos: Todos: { id };
page: BrowserPage: { id, view: div: { body: [todos] } };
"#;

/// The commands of each `Patch` sent, all together.
fn commands_sent(app: &mut App, sent: &[Sent]) -> Vec<graph_html::patch::Command> {
    let mut all = Vec::new();
    for s in sent.iter().filter(|s| s.kind() == "Patch") {
        let changes = s.field("changes").unwrap().clone();
        let h = app.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
        let p = app.program().unwrap();
        all.extend(commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")));
    }
    all
}

#[test]
fn a_keyed_list_on_the_page_is_changed_row_by_row() {
    use graph_html::patch::{Command, Step};
    let (mut app, first) = App::new(&format!("{HTML}\n{TODO_PAGE}")).unwrap_or_else(|e| panic!("{e}"));
    let mut page = Dom::page::<Node>(&[]);
    carry_out(&mut app, &mut page, &first);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());
    // the rows sit in the page's div, then the todo list's div, its second node, `ul`, after
    // the `ul`'s head
    let ul = vec![Step::Place(0), Step::Place(0), Step::Place(1)];
    let row = |k: &str| {
        let mut at = ul.clone();
        at.push(Step::Key(k.into()));
        at
    };

    // each row is keyed by its `Add`'s place
    let key = |app: &mut App, i: usize| app.show(&format!("todos.rows.keys[{i}]")).unwrap();
    // each add is one `Insertion`, by place after the head, of the row with its key
    for (n, title) in ["milk", "eggs", "tea"].iter().enumerate() {
        let out = app.handle(&format!("Add: {{ to: todos, title: \"{title}\" }}")).unwrap();
        let cmds = commands_sent(&mut app, &out);
        let inserts: Vec<&Command> = cmds.iter().filter(|c| matches!(c, Command::Insertion { .. })).collect();
        assert_eq!(inserts.len(), 1, "{cmds:?}");
        let Command::Insertion { at, html } = inserts[0] else { unreachable!() };
        let mut want = ul.clone();
        want.push(Step::Place(1 + n as u32));
        assert_eq!(at, &want, "{cmds:?}");
        let k = key(&mut app, n);
        assert!(html.contains(&format!("data-key=\"{k}\"")) && html.contains(title), "{html}");
        // and the count: nothing else
        assert_eq!(cmds.len(), 2, "{cmds:?}");
        carry_out(&mut app, &mut page, &out);
        assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled(), "after adding {title}");
    }

    let (k0, k1) = (key(&mut app, 0), key(&mut app, 1));
    // a toggle is the row's own part: its box, by key, and the count
    let out = app.handle(&format!("Toggle: {{ to: todos.rows.at[{k1}] }}")).unwrap();
    let cmds = commands_sent(&mut app, &out);
    let mut box_at = row(&k1);
    box_at.push(Step::Place(0));
    assert!(cmds.contains(&Command::AttributeChange { at: box_at, name: "checked".into(), value: graph_html::patch::Value::On }), "{cmds:?}");
    assert_eq!(cmds.len(), 2, "{cmds:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // a delete: the row leaves by its `on_removed`, found by its key
    let out = app.handle(&format!("Delete: {{ to: todos.rows.at[{k0}] }}")).unwrap();
    let cmds = commands_sent(&mut app, &out);
    assert!(cmds.contains(&Command::FadeOut { at: row(&k0), ms: 200 }), "{cmds:?}");
    assert!(!cmds.iter().any(|c| matches!(c, Command::Insertion { .. } | Command::Removal { .. })), "{cmds:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // a second `Delete` to the same row changes nothing shown; a row added after a delete
    // goes after the rows kept
    assert!(app.handle(&format!("Delete: {{ to: todos.rows.at[{k0}] }}")).unwrap().is_empty());
    let out = app.handle("Add: { to: todos, title: \"jam\" }").unwrap();
    let cmds = commands_sent(&mut app, &out);
    let mut want = ul.clone();
    want.push(Step::Place(3));
    assert!(cmds.iter().any(|c| matches!(c, Command::Insertion { at, .. } if at == &want)), "{cmds:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());
    // a row that stays and changed inside, after others moved: its own command, by key
    let k3 = key(&mut app, 3);
    let out = app.handle(&format!("Toggle: {{ to: todos.rows.at[{k3}] }}")).unwrap();
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());
}

// a component holding things (its two buttons) inside the page's `div`
const ROOM_PAGE: &str = r#"
room: Component: {
    warmer:      button: EventHandler: { id, receive: None | Click, body: "warmer" },
    cooler:      button: EventHandler: { id, receive: None | Click, body: "cooler" },
    temperature: 20 + warmer.received.len - cooler.received.len,
    view:        p: { body: [f"{temperature}° ", warmer, cooler] },
};
page: BrowserPage: { id, view: div: { body: [room] } };
"#;

/// A browser that connects is sent the page as it is now, also when a component in the page's
/// body holds things of its own (TODO.md, "Nested things on a page": a value narrowed, here
/// by `html_text`'s `of` and `plain_element`'s `el`, is that value at its place, so the
/// buttons inside it are the room's, not new ones with no events).
#[test]
fn a_browser_that_connects_gets_the_page_as_it_is_now_with_things_inside_a_component() {
    use graph_html::patch::Command;
    let (mut app, first) = App::new(&format!("{HTML}\n{ROOM_PAGE}")).unwrap_or_else(|e| panic!("{e}"));
    let mut page = Dom::page::<Node>(&[]);
    carry_out(&mut app, &mut page, &first);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled(), "the first page");
    const CLICK: &str = "Click: { target: { value: \"\", checked: false }, time_ms: 0 }";
    for (into, now) in [("room → warmer", "21° "), ("room → warmer", "22° "), ("room → cooler", "21° ")] {
        let out = app.handle_into(into, CLICK).unwrap_or_else(|e| panic!("{into}: {e}"));
        assert_eq!(commands_sent(&mut app, &out).len(), 1, "a click is one TextChange");
        carry_out(&mut app, &mut page, &out);
        assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled(), "after a click on {into}");
        let html = app.show("page.view.html").unwrap();
        assert!(html.contains(now), "page.view.html after a click on {into}: {html}");
        let out = app.handle_into("connected", "Connected: { conn: page.id }").unwrap_or_else(|e| panic!("{e}"));
        let cmds = commands_sent(&mut app, &out);
        assert!(
            matches!(&cmds[..], [Command::Insertion { html, .. }] if html.contains(now) && html.contains("data-at=\"room.warmer\"")),
            "a browser that connects after a click on {into} is sent {cmds:?}"
        );
    }
}
