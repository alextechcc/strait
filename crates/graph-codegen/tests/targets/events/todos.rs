//! Target: a todo list whose rows have their own identity (DESIGN_EVENTS.md, rewritten
//! 2026-11-27, case 8). Hand-written first; the generator is to be changed to match.
//!
//! - **Places are counted only because something reads them**: each row is keyed by its
//!   `Add`'s `place`, the event's place in the whole run, so the app counts every event that
//!   arrives (`next_place`): `Start` is place 0, and each run's handed-in event, then the
//!   `RunDone` the runtime adds to `runs` at the end of it, take the next two. (A program
//!   that reads no `place` counts nothing.)
//! - **Things made while the program runs are reached by their key**: a row's input is
//!   `todos.rows[k].steps`, so `In::TodosRows(k, RowEvent)` hands an event into the row keyed
//!   `k`. A key with no row is no input, and the event is dropped (DESIGN_EVENTS.md, open:
//!   "Events nobody takes").
//! - **An `OrderedMap` keyed by places in the order they came is a `BTreeMap`**: places only
//!   grow, so a new row's key is the greatest, and the map's order (`steps.reversed`, oldest
//!   first) is the keys' order. A new row is an `insert` at the end.
//! - **The keep policy, per row**: `done` is "an odd number of `Toggle`s", one `bool` flipped
//!   by each; `deleted` is "a `Delete` among them", one `bool` set once, and once it is
//!   `true` the row can change no output any more (it stays deleted, and the view filters it
//!   out), so it is **dropped**: a `Delete` removes the row, and `deleted` is never stored. A
//!   list running for months keeps only its live rows. The title is kept as the `Add` gave
//!   it, moved in; the `Add`s themselves are not kept.
//! - The view is a page part, read by no page here (the page is `page.rs`).

use std::collections::BTreeMap;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Add: { id, title: Str };
Toggle: { id };
Delete: { id };

Row: {
    steps:   [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in steps].len % 2 == 1,
    deleted: steps is [.., Delete, ..],
    view:    li: { body: [input: { type_: "checkbox", checked: done, onclick: Toggle },
                          title, button: { onclick: Delete, body: "×" }] },
};
Todos: {
    steps: [Add; _],
    rows:  OrderedMap: { pairs: [[a.place, Row: { id: id[a.place], title: a.title }] for a in steps.reversed] },
    view:  ul: { body: keyed_rows: { rows, shown: { deleted: false } } },
};
todos: Todos: { id };
"#;

/// An event's place in the whole run: how many events arrived before it.
pub type Place = u64;

/// `Add`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Add {
    pub title: String,
}

/// `Toggle | Delete`: what a row's input takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowEvent {
    Toggle,
    Delete,
}

/// An event handed in: one variant per input of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `todos`'s input.
    Todos(Add),
    /// Into the input of the row keyed by this place (`todos.rows.at[k]`).
    TodosRows(Place, RowEvent),
}

/// An event the program sends to the outside world: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// A row that can still be shown: its title, and whether it is done.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub title: String,
    /// An odd number of `Toggle`s.
    pub done: bool,
}

/// The program running.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// The place the next event to arrive takes.
    next_place: Place,
    /// `todos.rows`, less the rows deleted: by key, in the order they were added.
    todos_rows: BTreeMap<Place, Row>,
}

impl App {
    /// Hands in `Start` (place 0, its `RunDone` place 1): nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { next_place: 2, todos_rows: BTreeMap::new() }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let place = self.next_place;
        // this event, and the run's `RunDone`
        self.next_place += 2;
        match event {
            In::Todos(a) => {
                self.todos_rows.insert(place, Row { title: a.title, done: false });
            }
            In::TodosRows(k, RowEvent::Toggle) => {
                if let Some(row) = self.todos_rows.get_mut(&k) {
                    row.done = !row.done;
                }
            }
            // deleted: the row can no longer change anything, so it is dropped
            In::TodosRows(k, RowEvent::Delete) => {
                self.todos_rows.remove(&k);
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn add(title: &str) -> In {
        In::Todos(Add { title: title.into() })
    }

    fn shown(app: &App) -> Vec<(Place, &str, bool)> {
        app.todos_rows.iter().map(|(&k, r)| (k, r.title.as_str(), r.done)).collect()
    }

    /// Rows are keyed by their `Add`'s place, each hears its own events, and a deleted row is
    /// gone: an event to it is dropped.
    #[test]
    fn rows_are_keyed_by_place_and_deleted_rows_are_dropped() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        // places 2, 4, 6 (each run is its event and its `RunDone`)
        for t in ["milk", "eggs", "tea"] {
            assert!(app.handle(add(t)).is_empty());
        }
        assert_eq!(shown(&app), [(2, "milk", false), (4, "eggs", false), (6, "tea", false)]);
        app.handle(In::TodosRows(4, RowEvent::Toggle));
        app.handle(In::TodosRows(2, RowEvent::Delete));
        assert_eq!(shown(&app), [(4, "eggs", true), (6, "tea", false)]);
        // to a deleted row, and to a key that never was: nobody takes them
        app.handle(In::TodosRows(2, RowEvent::Toggle));
        app.handle(In::TodosRows(3, RowEvent::Toggle));
        app.handle(add("jam"));
        app.handle(In::TodosRows(4, RowEvent::Toggle));
        assert_eq!(shown(&app), [(4, "eggs", false), (6, "tea", false), (16, "jam", false)]);
    }

    /// A list that adds and deletes forever keeps only its live rows.
    #[test]
    fn only_live_rows_are_kept() {
        let (mut app, _) = App::new();
        for n in 0..1000 {
            app.handle(add(&format!("t{n}")));
            let k = *app.todos_rows.keys().next().unwrap();
            if n % 2 == 1 {
                app.handle(In::TodosRows(k, RowEvent::Delete));
            }
        }
        assert_eq!(app.todos_rows.len(), 500);
    }
}
