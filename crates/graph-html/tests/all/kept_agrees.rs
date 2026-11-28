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
    let dir = path.parent().map(PathBuf::from);
    let (mut kept, first_k) = App::with_files(&src, dir.clone(), Files::Read).unwrap_or_else(|e| panic!("{e}"));
    let (mut again, first_a) = App::recompiling(&src, dir, Files::Read).unwrap_or_else(|e| panic!("{e}"));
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

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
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
    #[ignore = "slow: the full tier"]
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
}
