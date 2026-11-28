//! **Replaced** by `events/todos.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: a todo list whose rows are made while the program runs, each a thing of its own
//! (DESIGN_EVENTS.md, case 8; `TODOS` in `crates/graph-compiler/tests/events.rs`).
//! Hand-written first; the generator is to be changed to match.
//!
//! The rows are an `OrderedMap` keyed by `n`, the number of the row's `Add`, with
//! `id: id[n]`. Its keys are `0..adds.len` in order, so key `n` is the `n`-th value: the map
//! is a `Vec`, indexed by the key, and `at[k]` and `values[k]` are both `rows[k]`. An `Add` to
//! the list pushes a row (`adds[n].title` is kept in the row it made, and `adds` itself not at
//! all).
//!
//! A row is addressed by its key, which the host gives at run time:
//! `To::TodosRow(n)` is `todos.rows.at[n]`. The receiver is not known when compiling, so the
//! update goes through the key (`rows.get_mut(n)`); a key with no row is no receiver, and
//! the event is heard by nobody (DESIGN_EVENTS.md's open question "Events nobody takes").
//!
//! Each row keeps what its readers need of its events: `done` is "an odd number of
//! `Toggle`s", one `bool` flipped by each; `deleted` is "a `Delete` among them", one `bool`
//! set by the first. `shown` is worked out when read, from the rows.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Add: { id, title: Str };
Toggle: { id };
Delete: { id };

Row: Receiver: {
    title:   Str,
    done:    [t for t: Toggle in events_in].len % 2 == 1,
    deleted: events_in is [.._, Delete, .._],
};
Todos: Receiver: {
    adds: [a for a: Add in events_in],
    rows: OrderedMap: { pairs: [[n, Row: { id: id[n], title: adds[n].title }] for n in 0..adds.len] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
"#;

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Todos,
    /// `todos.rows.at[n]`: the row made by the `n`-th `Add`.
    TodosRow(usize),
    /// A channel: nothing here listens to one.
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Add { to: To, title: String },
    Toggle { to: To },
    Delete { to: To },
}

/// An event the program sends outside: none here.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// A `Row`: its title, and what it keeps of its events.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub title: String,
    /// An odd number of `Toggle`s heard.
    pub done: bool,
    /// A `Delete` heard.
    pub deleted: bool,
}

/// The program running: the list's rows, by key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `todos.rows`: row `n` has key `n`.
    todos_rows: Vec<Row>,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Add { to: To::Todos, title } => self.todos_rows.push(Row { title, done: false, deleted: false }),
            In::Toggle { to: To::TodosRow(n) } => {
                if let Some(row) = self.todos_rows.get_mut(n) {
                    row.done = !row.done;
                }
            }
            In::Delete { to: To::TodosRow(n) } => {
                if let Some(row) = self.todos_rows.get_mut(n) {
                    row.deleted = true;
                }
            }
            // heard and changing nothing (a row's title is fixed, the list counts only
            // `Add`s), or heard by nobody
            In::Add { .. } | In::Toggle { .. } | In::Delete { .. } => {}
        }
        Vec::new()
    }

    /// `todos.shown`: the titles of the rows not deleted, in order.
    fn todos_shown(&self) -> impl Iterator<Item = &str> {
        self.todos_rows.iter().filter(|r| !r.deleted).map(|r| r.title.as_str())
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn to_text(to: &To) -> String {
        match to {
            To::Todos => "todos".into(),
            To::TodosRow(n) => format!("todos.rows.at[{n}]"),
            To::Topic(t) => format!("{t:?}"),
        }
    }

    fn text(e: &In) -> String {
        match e {
            In::Add { to, title } => format!("Add: {{ to: {}, title: {title:?} }}", to_text(to)),
            In::Toggle { to } => format!("Toggle: {{ to: {} }}", to_text(to)),
            In::Delete { to } => format!("Delete: {{ to: {} }}", to_text(to)),
        }
    }

    fn shown(app: &App) -> String {
        let titles: Vec<String> = app.todos_shown().map(|t| format!("{t:?}")).collect();
        format!("[{}]", titles.join(", "))
    }

    /// The Rust and the evaluator agree, event by event: nothing is sent, and the list shows
    /// the same rows, each done or not, deleted or not.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            In::Add { to: To::Todos, title: "milk".into() },
            In::Add { to: To::Todos, title: "eggs".into() },
            In::Add { to: To::Todos, title: "tea".into() },
            In::Toggle { to: To::TodosRow(1) },
            In::Delete { to: To::TodosRow(0) },
            In::Add { to: To::Todos, title: "jam".into() },
            In::Toggle { to: To::TodosRow(3) },
            In::Toggle { to: To::TodosRow(3) },
            // a deleted row still hears, and an `Add` to a row or a `Toggle` to the list
            // changes nothing
            In::Toggle { to: To::TodosRow(0) },
            In::Add { to: To::TodosRow(2), title: "x".into() },
            In::Toggle { to: To::Todos },
            In::Delete { to: To::TodosRow(2) },
            // a second `Delete` to one row: still deleted (`Delete` is read, so the pattern
            // makes no name, and fitting in two ways is not ambiguous)
            In::Delete { to: To::TodosRow(0) },
            In::Delete { to: To::TodosRow(2) },
            In::Add { to: To::Topic("all".into()), title: "y".into() },
        ];
        for rust in script {
            let t = text(&rust);
            assert!(app.handle(rust).is_empty());
            assert!(ev.handle(&t).unwrap_or_else(|e| panic!("{t}: {e}")).is_empty());
            assert_eq!(shown(&app), ev.show("todos.shown").unwrap(), "{t}");
            assert_eq!(app.todos_rows.len().to_string(), ev.show("todos.rows.values.len").unwrap(), "{t}");
            for (n, row) in app.todos_rows.iter().enumerate() {
                assert_eq!(row.done.to_string(), ev.show(&format!("todos.rows.at[{n}].done")).unwrap(), "{t}: row {n}");
                assert_eq!(row.deleted.to_string(), ev.show(&format!("todos.rows.at[{n}].deleted")).unwrap(), "{t}: row {n}");
                assert_eq!(format!("{:?}", row.title), ev.show(&format!("todos.rows.values[{n}].title")).unwrap(), "{t}: row {n}");
            }
        }
        assert_eq!(shown(&app), r#"["eggs", "jam"]"#);
    }
}
