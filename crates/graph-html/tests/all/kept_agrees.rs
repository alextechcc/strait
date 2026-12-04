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
        // (each todo is a thing of its own, at its key in `added`, which only grows: a
        // row's events are sent to it there, as its elements send them; the list takes the
        // form's `Submit`, the browser's; `MarkAll` and `ClearCompleted` go to every todo
        // through the topic `every_todo`, and each todo answers itself; the theme's switch
        // takes its own `Click`s)
        let first = "todomvc.added.values[0]";
        let second = "todomvc.added.values[1]";
        let third = "todomvc.added.values[2]";
        let mut kept = agree(
            "crates/graph-web/examples/todomvc.graph",
            &[
                "Submit: { to: todomvc, target: { value: \" Buy milk \", checked: false }, time_ms: 0 }",
                "Submit: { to: todomvc, target: { value: \"Walk the dog\", checked: false }, time_ms: 0 }",
                &format!("Toggle: {{ to: {first} }}"),
                &format!("StartEdit: {{ to: {second} }}"),
                &format!("EditKey: {{ to: {second}, value: \"Escape\" }}"),
                &format!("StartEdit: {{ to: {second} }}"),
                &format!("SaveEdit: {{ to: {second}, value: \"Walk the cat\" }}"),
                "ShowOnly: { to: todomvc, filter: \"active\" }",
                "Submit: { to: todomvc, target: { value: \"   \", checked: false }, time_ms: 0 }",
                "MarkAll: { to: every_todo, done: true }",
                "Click: { to: todomvc.theme_box, target: { value: \"\", checked: true }, time_ms: 0 }",
                "ShowOnly: { to: todomvc, filter: \"all\" }",
                &format!("Toggle: {{ to: {second} }}"),
                "ClearCompleted: { to: every_todo }",
                "Submit: { to: todomvc, target: { value: \"Read\", checked: false }, time_ms: 0 }",
                &format!("Destroy: {{ to: {third} }}"),
            ],
            &[
                "[[t.words, t.done, t.editing] for t in todomvc.todos.values]",
                "todomvc.todos.keys",
                "todomvc.filter",
                "todomvc.theme",
                "todomvc.left",
                "todomvc.completed",
                "todomvc.html",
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
        // (rows are keyed by the place of their `Submit`: 3 and 11 here: the page's `Changed`s
        // go inside too; a row's box and button each take their own clicks)
        let click = |to: &str| format!("Click: {{ to: {to}, target: {{ value: \"\", checked: false }}, time_ms: 0 }}");
        let submit = |words: &str| format!("Submit: {{ to: todos, target: {{ value: {words:?}, checked: false }}, time_ms: 0 }}");
        agree(
            "crates/graph/examples/state/todos.graph",
            &[
                &submit("milk"),
                &submit("eggs"),
                &click("todos.rows.at[11].box"),
                &click("todos.rows.at[3].remove"),
                &submit("tea"),
                &click("todos.rows.at[11].box"),
            ],
            // (not `page.inner.html`: compiled again, its keyed list is written from rows whose
            // `events` the runtime works out from what they take (`event: Init | Click`), and in
            // that `format` of a list made a member at a time it is a set of lists (E-UNSUPPORTED,
            // TODO); written as the set of their `events`, before question 154, it was read; the
            // commands sent, which carry the page, are compared)
            &["todos.left", "[r.done for r in todos.rows.values]", "todos.rows.keys", "[r.html for r in todos.rows.values]"],
        );
    }
}

#[test]
fn the_counter_example_kept_agrees_with_compiling_again() {
    agree(
        "crates/graph/examples/state/counter.graph",
        &["Inc: { to: apples }", "Inc: { to: pears }", "Inc: { to: apples }", "Reset: { to: apples }", "Inc: { to: apples }"],
        &["apples.count", "pears.count", "apples.state.count", "page.inner.html"],
    );
}

/// The page of case 11 (a counter, a panel, a file viewer) and a keyed list of rows.
#[test]
fn the_page_cases_kept_agree_with_compiling_again() {
    let html = root().join("crates/graph-html/html.graph");
    let page = format!(
        r#"include "{}";
Increment: {{ id }};
Counter: EventHandler: Button: {{ event: Init | Click | Increment, count: events.len, disabled: count >= 2, inner: f"{{count}}" }};
counter: Counter: {{ id }};
Load: {{ id, path: Str }};
Read: {{ id, path: Str }};
Viewer: EventHandler: Pre: {{
    event:   Init | Load,
    send:    match event {{ l: Load => Read: {{ to: files, path: l.path }}, _ => None }},
    inner:   match event {{ l: Load => f"loading {{l.path}}", _ => "" }},
}};
viewer: Viewer: {{ id }};
page: BrowserPage: {{ id, inner: Div: {{ inner: [counter, viewer] }} }};
"#,
        html.display()
    );
    agree_src(
        "case 11",
        &page,
        None,
        &[
            "Increment: { to: counter }",
            "Click: { to: counter, target: { value: \"\", checked: false }, time_ms: 0 }",
            "Load: { to: viewer, path: \"a.txt\" }",
            "Click: { to: counter, target: { value: \"\", checked: false }, time_ms: 0 }",
        ],
        &["counter.count", "page.inner.html"],
    );
    let todos = format!(
        r#"include "{}";
Add: {{ id, words: Str }};
Toggle: {{ id }};
Row: EventHandler: Li: {{
    event: Init | Toggle,
    words:  Str,
    done:   events.len % 2 == 1,
    inner:  [Input: {{ type: "checkbox", checked: done }}, Span: {{ inner: words }}],
}};
Todos: EventHandler: Ul: {{
    event: Init | Add,
    rows:   OrderedMap: {{ pairs: [[added.place, Row: {{ id: id[added.place], words: added.words }}] for added in events.reversed] }},
    inner:  KeyedRows: {{ rows }},
}};
todos: Todos: {{ id }};
page: BrowserPage: {{ id, inner: Div: {{ inner: [todos] }} }};
"#,
        html.display()
    );
    agree_src(
        "keyed rows",
        &todos,
        None,
        &["Add: { to: todos, words: \"milk\" }", "Add: { to: todos, words: \"eggs\" }", "Toggle: { to: todos.rows.values[1] }", "Add: { to: todos, words: \"tea\" }"],
        // (not `page.inner.html`: read from the program compiled again, reading a field of the
        // page works every field of it out first, its whole `history` with it, each step's
        // page again; the kept program has it, and the patches sent are compared)
        &["[r.done for r in todos.rows.values]", "todos.html"],
    );
}

