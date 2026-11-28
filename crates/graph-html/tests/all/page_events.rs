//! The page on events (DESIGN_EVENTS.md, case 11): `BrowserPage` watches each part of its `view`
//! (an `EventOnChange` on each), and at the end of each run that changed one, sends the browser a
//! `Patch` of the commands that turn the page it showed into the one it shows now. Each `Patch` is carried out on a page
//! (`graph_html::patch::Dom`), and the page after it is the program's `view`.

use graph_compiler::book::events::{App, Sent};
use graph_html::commands;
use graph_html::patch::{Dom, Node};

const HTML: &str = include_str!("../../html.graph");

// cases 1, 2 and 7 on one page (case 11); the panel's button says where its event goes
const PAGE: &str = r#"
OnClick: { id };
Increment: { id };
Counter: Component: { steps: [OnClick | Increment; _], count: steps.len, view: button: { onclick: OnClick, disabled: count >= 3, body: f"{count}" } };
counter: Counter: { id };
panel: Component: { view: button: { onclick: Increment: { to: counter }, body: "+1" } };
Load: { id, path: Str };
Read: { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
Viewer: Component: {
    steps: [Event; _],
    read:  EventMapping: { each: steps, send: match event { l: Load => Read: { to: files, path: l.path }, _ => None } },
    view:  pre: { body: match steps {
        [l: Load, ..]          => f"loading {l.path}",
        [r: ReadCompleted, ..] => r.contents,
        _                       => "",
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
    // one `SetText`, and nothing else
    let out = app.handle("Increment: { to: counter }").unwrap();
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].to_string().contains("SetText"), "{out:?}");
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

    // the third click: the button is now `disabled`, one `SetAttribute`, and its text
    app.handle("Increment: { to: counter }").unwrap();
    let out = app.handle("OnClick: { to: counter }").unwrap();
    let texts: Vec<String> = out.iter().map(|s| s.to_string()).collect();
    assert_eq!(out.len(), 2, "{texts:?}");
    assert!(texts[0].contains("SetAttribute") && texts[0].contains("disabled"), "{texts:?}");
    assert!(texts[1].contains("SetText"), "{texts:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // the library's own patterns read nothing by accident
    let p = app.program().unwrap();
    let read: Vec<String> = p.warnings().iter().filter(|w| w.code == "W-PATTERN-READS").map(|w| w.to_string()).collect();
    assert!(read.is_empty(), "{read:?}");
}

/// A todo list on the page (DESIGN_EVENTS.md, case 8): its rows are a keyed list, which the
/// page watches as one part, so adding a row is one `Insert` by key, and a row leaves by its
/// `on_removed`; a row that stays asks for its own commands.
const TODO_PAGE: &str = r#"
Add: { id, title: Str };
Toggle: { id };
Delete: { id };
Row: Component: {
    steps:   [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in steps].len % 2 == 1,
    deleted: steps is [.., Delete, ..],
    view:    li: { on_removed: FadeOut: { ms: 200 }, body: [
        input: { type_: "checkbox", checked: done, onclick: Toggle },
        span: { body: title },
        button: { onclick: Delete, body: "x" },
    ] },
};
Todos: Component: {
    steps: [Add; _],
    rows: OrderedMap: { pairs: [[added.place, Row: { id: id[added.place], title: added.title }] for added in steps.reversed] },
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
#[ignore = "past the budget since numbers stage 1 (0227946): each request of the kept program works the escaping of every element out again (`esc`, `replace`, `split` char by char), thousands of times, so a request costs some 3.5 million steps a row (TODO.md)"]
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
    // each add is one `Insert`, by place after the head, of the row with its key
    for (n, title) in ["milk", "eggs", "tea"].iter().enumerate() {
        let out = app.handle(&format!("Add: {{ to: todos, title: \"{title}\" }}")).unwrap();
        let cmds = commands_sent(&mut app, &out);
        let inserts: Vec<&Command> = cmds.iter().filter(|c| matches!(c, Command::Insert { .. })).collect();
        assert_eq!(inserts.len(), 1, "{cmds:?}");
        let Command::Insert { at, html } = inserts[0] else { unreachable!() };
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
    assert!(cmds.contains(&Command::SetAttribute { at: box_at, name: "checked".into(), value: graph_html::patch::Value::On }), "{cmds:?}");
    assert_eq!(cmds.len(), 2, "{cmds:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // a delete: the row leaves by its `on_removed`, found by its key
    let out = app.handle(&format!("Delete: {{ to: todos.rows.at[{k0}] }}")).unwrap();
    let cmds = commands_sent(&mut app, &out);
    assert!(cmds.contains(&Command::FadeOut { at: row(&k0), ms: 200 }), "{cmds:?}");
    assert!(!cmds.iter().any(|c| matches!(c, Command::Insert { .. } | Command::Remove { .. })), "{cmds:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // a second `Delete` to the same row changes nothing shown; a row added after a delete
    // goes after the rows kept
    assert!(app.handle(&format!("Delete: {{ to: todos.rows.at[{k0}] }}")).unwrap().is_empty());
    let out = app.handle("Add: { to: todos, title: \"jam\" }").unwrap();
    let cmds = commands_sent(&mut app, &out);
    let mut want = ul.clone();
    want.push(Step::Place(3));
    assert!(cmds.iter().any(|c| matches!(c, Command::Insert { at, .. } if at == &want)), "{cmds:?}");
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());
    // a row that stays and changed inside, after others moved: its own command, by key
    let k3 = key(&mut app, 3);
    let out = app.handle(&format!("Toggle: {{ to: todos.rows.at[{k3}] }}")).unwrap();
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());
}
