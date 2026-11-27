//! The page on events (DESIGN_EVENTS.md, case 11): `BrowserPage` watches its `view`, and after each
//! event handed in that changed it, sends the browser a `Patch` of the commands that turn the
//! page it showed into the one it shows now. Each `Patch` is carried out on a page
//! (`graph_html::patch::Dom`), and the page after it is the program's `view`.

use graph_compiler::book::events::{App, Sent};
use graph_html::commands;
use graph_html::patch::{Dom, Node};

const HTML: &str = include_str!("../html.graph");

const PAGE: &str = r#"
OnClick: { id };
Increment: { id };
Counter: Receiver: Component: { count: events_in.len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
Panel: Receiver: Sender: Component: {
    target:     Address,
    events_out: match events_in[-1] { _: OnClick => [Increment: { to: target }], _ => [] },
    view:       button: { onclick: OnClick, body: "+1" },
};
panel: Panel: { id, target: counter };
Open: { id, path: Str };
Read: { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
Viewer: Receiver: Sender: Component: {
    events_out: match events_in[-1] { o: Open => [Read: { to: files, path: o.path }], _ => [] },
    view: pre: { body: match events_in[-1] {
        o: Open          => f"loading {o.path}",
        r: ReadCompleted => r.contents,
        _                => "",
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

    // a click on the panel: the counter's text changes, one `SetText`, and nothing else
    let out = app.handle("OnClick: { to: panel }").unwrap();
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].to_string().contains("SetText"), "{out:?}");
    assert!(carry_out(&mut app, &mut page, &out).is_empty());
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // opening a file: a Read for files, and the viewer's text
    let out = app.handle("Open: { to: viewer, path: \"a.txt\" }").unwrap();
    assert_eq!(carry_out(&mut app, &mut page, &out), vec!["Read"]);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());
    let read = out.iter().find(|s| s.kind() == "Read").unwrap().clone();
    let out = app.reply(&read, "ReadCompleted: { request, contents: \"hello\" }").unwrap();
    carry_out(&mut app, &mut page, &out);
    assert_eq!(page.clone().settled(), Dom::page(&shown(&mut app)).settled());

    // an event that changes nothing shown sends nothing
    assert!(app.handle("OnClick: { to: \"nowhere\" }").unwrap().is_empty());
}
