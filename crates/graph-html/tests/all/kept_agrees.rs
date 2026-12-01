//! The event runtime keeps one program for a whole run, the log growing in it
//! (`graph_compiler::book::vol`). Compiling the program again for each event, with the log so
//! far, is what that must give: these pages are run both ways, event by event, and every
//! command sent, the log and what the page shows are compared.

use graph_compiler::book::events::{App, Sent};
use graph_compiler::book::include::Files;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn text(s: &[Sent]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// Runs the program in `file` both ways, handing in `events` one at a time; after each, what
/// was sent, the log and each of `reads` are the same.
/// The program kept is given back.
fn agree(file: &str, events: &[&str], reads: &[&str]) -> App {
    let path = root().join(file);
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
    agree_src(file, &src, path.parent().map(PathBuf::from), events, reads)
}

/// `agree` for a program given as text, its `include`s read relative to `dir`.
fn agree_src(file: &str, src: &str, dir: Option<PathBuf>, events: &[&str], reads: &[&str]) -> App {
    let (mut kept, first_k) = App::with_files(src, dir.clone(), Files::Read).unwrap_or_else(|e| panic!("{e}"));
    let (mut again, first_a) = App::recompiling(src, dir, Files::Read).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(text(&first_k), text(&first_a), "{file}: what the start sends");
    for (i, e) in events.iter().enumerate() {
        let k = kept.handle(e).unwrap_or_else(|err| panic!("{file}, `{e}`: {err}"));
        let a = again.handle(e).unwrap_or_else(|err| panic!("{file}, `{e}`, compiled again: {err}"));
        assert_eq!(text(&k), text(&a), "{file}: what `{e}` (event {i}) sends");
        assert_eq!(kept.log(), again.log(), "{file}: the log after `{e}`");
        for r in reads {
            let (x, y) = (kept.show(r).map_err(|e| e.code), again.show(r).map_err(|e| e.code));
            // (a value both ways, not one error twice)
            assert!(x.is_ok(), "{file}: `{r}` after `{e}` (event {i}): {x:?}");
            assert_eq!(x, y, "{file}: `{r}` after `{e}` (event {i})");
        }
    }
    kept
}

mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn todomvc_kept_agrees_with_compiling_again() {
        // (each todo is a thing of its own, at its place in `added`, which only grows: a
        // row's events are sent to it there; `MarkAll` and `ClearCompleted` go to every todo
        // through the topic `every_todo`, and each todo answers itself)
        let first = "todomvc.added.values[0]";
        let second = "todomvc.added.values[1]";
        let third = "todomvc.added.values[2]";
        let mut kept = agree(
            "crates/graph-web/examples/todomvc.graph",
            &[
                "NewTodo: { to: todomvc, value: \" Buy milk \" }",
                "NewTodo: { to: todomvc, value: \"Walk the dog\" }",
                &format!("Toggle: {{ to: {first} }}"),
                &format!("StartEdit: {{ to: {second} }}"),
                &format!("EditKey: {{ to: {second}, value: \"Escape\" }}"),
                &format!("StartEdit: {{ to: {second} }}"),
                &format!("SaveEdit: {{ to: {second}, value: \"Walk the cat\" }}"),
                "ShowOnly: { to: todomvc, filter: \"active\" }",
                "NewTodo: { to: todomvc, value: \"   \" }",
                "MarkAll: { to: every_todo, done: true }",
                "SwitchTheme: { to: todomvc }",
                "ShowOnly: { to: todomvc, filter: \"all\" }",
                &format!("Toggle: {{ to: {second} }}"),
                "ClearCompleted: { to: every_todo }",
                "NewTodo: { to: todomvc, value: \"Read\" }",
                &format!("Destroy: {{ to: {third} }}"),
            ],
            &[
                "[[t.words, t.done, t.editing] for t in todomvc.todos.values]",
                "todomvc.todos.keys",
                "todomvc.filter",
                "todomvc.theme",
                "todomvc.left",
                "todomvc.completed",
                "todomvc.view.html",
            ],
        );
        // the milk ticked, all marked done, the cat ticked back, the done ones cleared, and
        // "Read" added and deleted
        let show = |a: &mut App, r: &str| a.show(r).unwrap_or_else(|e| panic!("{r}: {e}"));
        assert_eq!(show(&mut kept, "[[t.words, t.done, t.editing] for t in todomvc.todos.values]"), r#"[["Walk the cat", false, false]]"#);
        assert_eq!(show(&mut kept, "[todomvc.filter, todomvc.theme]"), r#"["all", "dark"]"#);
        assert_eq!(show(&mut kept, "todomvc.left"), "1");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_todos_example_kept_agrees_with_compiling_again() {
        // (rows are keyed by the place of their `Add`: 4 and 14 here: the page's `Changed`s go inside too)
        agree(
            "crates/graph/examples/state/todos.graph",
            &[
                "Add: { to: todos, value: \"milk\" }",
                "Add: { to: todos, value: \"eggs\" }",
                "Toggle: { to: todos.rows.at[14] }",
                "Delete: { to: todos.rows.at[4] }",
                "Add: { to: todos, value: \"tea\" }",
                "Toggle: { to: todos.rows.at[14] }",
            ],
            &["todos.left", "[r.done for r in todos.rows.values]", "todos.rows.keys", "page.view.view.html"],
        );
    }
}

#[test]
fn the_counter_example_kept_agrees_with_compiling_again() {
    agree(
        "crates/graph/examples/state/counter.graph",
        &["Inc: { to: apples }", "Inc: { to: pears }", "Inc: { to: apples }", "Reset: { to: apples }", "Inc: { to: apples }"],
        &["apples.count", "pears.count", "apples.history[1].count", "page.view.html"],
    );
}

/// The page of case 11 (a counter, a panel, a file viewer) and a keyed list of rows.
#[test]
fn the_page_cases_kept_agree_with_compiling_again() {
    let html = root().join("crates/graph-html/html.graph");
    let page = format!(
        r#"include "{}";
OnClick: {{ id }};
Increment: {{ id }};
Counter: EventHandler: Component: {{ receive: None | OnClick | Increment, count: received.len, view: button: {{ onclick: OnClick, disabled: count >= 2, body: f"{{count}}" }} }};
counter: Counter: {{ id }};
Load: {{ id, path: Str }};
Read: {{ id, path: Str }};
Viewer: EventHandler: Component: {{
    receive: None | Load,
    send:    match receive {{ l: Load => Read: {{ to: files, path: l.path }}, _ => None }},
    view:    pre: {{ body: match receive {{ l: Load => f"loading {{l.path}}", _ => "" }} }},
}};
viewer: Viewer: {{ id }};
page: BrowserPage: {{ id, view: div: {{ body: [counter, viewer] }} }};
"#,
        html.display()
    );
    agree_src(
        "case 11",
        &page,
        None,
        &["Increment: { to: counter }", "OnClick: { to: counter }", "Load: { to: viewer, path: \"a.txt\" }", "OnClick: { to: counter }"],
        &["counter.count", "page.view.html"],
    );
    let todos = format!(
        r#"include "{}";
Add: {{ id, title: Str }};
Toggle: {{ id }};
Row: EventHandler: Component: {{
    receive: None | Toggle,
    title: Str,
    done:  received.len % 2 == 1,
    view:  li: {{ body: [input: {{ type_: "checkbox", checked: done, onclick: Toggle }}, span: {{ body: title }}] }},
}};
Todos: EventHandler: Component: {{
    receive: None | Add,
    rows:  OrderedMap: {{ pairs: [[added.place, Row: {{ id: id[added.place], title: added.title }}] for added in received.reversed] }},
    view:  ul: {{ body: keyed_rows: {{ rows }} }},
}};
todos: Todos: {{ id }};
page: BrowserPage: {{ id, view: div: {{ body: [todos] }} }};
"#,
        html.display()
    );
    agree_src(
        "keyed rows",
        &todos,
        None,
        &["Add: { to: todos, title: \"milk\" }", "Add: { to: todos, title: \"eggs\" }", "Toggle: { to: todos.rows.values[1] }", "Add: { to: todos, title: \"tea\" }"],
        // (not `page.view.html`: read from the program compiled again, reading a field of the
        // page works every field of it out first, its whole `history` with it, each step's
        // page again; the kept program has it, and the patches sent are compared)
        &["[r.done for r in todos.rows.values]", "todos.view.html"],
    );
}
