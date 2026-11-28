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
fn agree(file: &str, events: &[&str], reads: &[&str]) {
    let path = root().join(file);
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
    agree_src(file, &src, path.parent().map(PathBuf::from), events, reads);
}

/// `agree` for a program given as text, its `include`s read relative to `dir`.
fn agree_src(file: &str, src: &str, dir: Option<PathBuf>, events: &[&str], reads: &[&str]) {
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
            assert_eq!(x, y, "{file}: `{r}` after `{e}` (event {i})");
        }
    }
}

#[test]
#[ignore = "waits for the examples to move to the new events design (inputs, On, Series): todomvc.graph writes Machine and Receiver"]
fn todomvc_kept_agrees_with_compiling_again() {
    agree(
        "crates/graph-web/examples/todomvc.graph",
        &[
            "NewTodo: { to: todomvc, value: \" Buy milk \" }",
            "NewTodo: { to: todomvc, value: \"Walk the dog\" }",
            "Toggle: { to: todomvc, which: 1 }",
            "StartEdit: { to: todomvc, which: 2 }",
            "EditKey: { to: todomvc, which: 2, value: \"Escape\" }",
            "StartEdit: { to: todomvc, which: 2 }",
            "SaveEdit: { to: todomvc, which: 2, value: \"Walk the cat\" }",
            "ShowOnly: { to: todomvc, filter: \"active\" }",
            "NewTodo: { to: todomvc, value: \"   \" }",
            "ToggleAll: { to: todomvc }",
            "SwitchTheme: { to: todomvc }",
            "ShowOnly: { to: todomvc, filter: \"all\" }",
            "Destroy: { to: todomvc, which: 1 }",
            "ClearCompleted: { to: todomvc }",
            "NewTodo: { to: todomvc, value: \"Read\" }",
        ],
        &["todomvc.todos", "todomvc.filter", "todomvc.edited", "todomvc.theme", "todomvc.left", "todomvc.before.todos", "todomvc.states.len", "page.view.view.html"],
    );
}

#[test]
#[ignore = "waits: the counter is a Series on a page, which overflows when checked, and the todos are a keyed list on the page, whose watch gives no event (TODO.md); its events name rows by place now (todos.rows.at[4], not at[1]) and `apples.before.count` is `apples.history[1].count`"]
fn the_state_examples_kept_agree_with_compiling_again() {
    agree(
        "crates/graph/examples/state/counter.graph",
        &["Inc: { to: apples }", "Inc: { to: pears }", "Inc: { to: apples }", "Reset: { to: apples }", "Inc: { to: apples }"],
        &["apples.count", "pears.count", "apples.before.count", "page.view.html"],
    );
    agree(
        "crates/graph/examples/state/todos.graph",
        &[
            "Add: { to: todos, value: \"milk\" }",
            "Add: { to: todos, value: \"eggs\" }",
            "Toggle: { to: todos.rows.at[1] }",
            "Delete: { to: todos.rows.at[0] }",
            "Add: { to: todos, value: \"tea\" }",
            "Toggle: { to: todos.rows.at[1] }",
        ],
        &["todos.left", "todos.rows.at[1].done", "page.view.view.html"],
    );
}

/// The page of case 11 (a counter, a panel, a file viewer) and a keyed list of rows.
#[test]
#[ignore = "past the budget since numbers stage 1 (0227946): each request of the kept program works the escaping of every element out again (`esc`, `replace`, `split` char by char), thousands of times, so a request costs some 3.5 million steps a row (TODO.md)"]
fn the_page_cases_kept_agree_with_compiling_again() {
    let html = root().join("crates/graph-html/html.graph");
    let page = format!(
        r#"include "{}";
OnClick: {{ id }};
Increment: {{ id }};
Counter: Component: {{ steps: [OnClick | Increment; _], count: steps.len, view: button: {{ onclick: OnClick, disabled: count >= 2, body: f"{{count}}" }} }};
counter: Counter: {{ id }};
Load: {{ id, path: Str }};
Read: {{ id, path: Str }};
Viewer: Component: {{
    steps: [Event; _],
    read:  On: {{ steps, send: match steps {{ [l: Load, ..] => Read: {{ to: files, path: l.path }}, _ => None }} }},
    view:  pre: {{ body: match steps {{ [l: Load, ..] => f"loading {{l.path}}", _ => "" }} }},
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
Row: Component: {{
    steps: [Toggle; _],
    title: Str,
    done:  steps.len % 2 == 1,
    view:  li: {{ body: [input: {{ type_: "checkbox", checked: done, onclick: Toggle }}, span: {{ body: title }}] }},
}};
Todos: Component: {{
    steps: [Add; _],
    rows:  OrderedMap: {{ pairs: [[added.place, Row: {{ id: id[added.place], title: added.title }}] for added in steps.reversed] }},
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
        &["[r.done for r in todos.rows.values]", "page.view.html"],
    );
}
