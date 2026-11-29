//! Target: a todo list whose rows are things made while running (the events design of
//! 2026-11-28). Hand-written first; the generator writes it (README, rules R1–R4).
//!
//! - **A thing made in a keyed collection is reached by its path**: `todos → rows → k`, so
//!   `In::TodosRows(k, RowEvent)`; the key is the place of the `Add` that made the row.
//! - **Places are counted only when read**: each event handed in takes the next (`Start` and
//!   `RunDone` are gone, so the first is 0). An `OrderedMap` keyed by places in the order they
//!   came is a `BTreeMap`: a new key is the greatest, a walk is in the list's order, and a
//!   row is found, put in and taken out by its key in `O(log n)`.
//! - **What is kept per row**: its title, and `done`, `[t for t: Toggle in received].len % 2
//!   == 1`, a flipped `bool` (a count read only as whether it is odd); `deleted` is never
//!   stored: it is read by nothing, so a deleted row can no longer change anything that is
//!   read, and it is dropped; an event to it (or to a key that never was) is taken by nobody.
//! - **One arm per kind a row hears** (`Toggle`, `Delete`: kinds with no fields), so what each
//!   does is known when compiling.

use std::collections::BTreeMap;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Add: { id, title: Str };
Toggle: { id };
Delete: { id };

Row: EventHandler: {
    receive: None | Toggle | Delete,
    title:   Str,
    done:    [t for t: Toggle in received].len % 2 == 1,
    deleted: received is [.., Delete, ..],
};
Todos: EventHandler: {
    receive: None | Add,
    rows:    OrderedMap: { pairs: [[a.place, Row: { id: id[a.place], title: a.title }] for a in received.reversed] },
};
todos: Todos: { id };
"#;

/// An event's place: how many events arrived before it.
pub type Place = u64;

/// `Add`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Add {
    pub title: String,
}

/// `Toggle | Delete`: what a row hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowEvent {
    Toggle,
    Delete,
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `todos`.
    Todos(Add),
    /// Into the row keyed `k`: `todos → rows → k`.
    TodosRows(Place, RowEvent),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// A row that can still be shown: its title, and whether it is done.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub title: String,
    /// An odd number of `Toggle`s.
    pub done: bool,
}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `todos.rows`, less the rows deleted: by key, in the order they were made.
    todos_rows: BTreeMap<Place, Row>,
    /// The place the next event to arrive takes.
    next_place: Place,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { todos_rows: BTreeMap::new(), next_place: 0 }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        let place = self.next_place;
        self.next_place += 1;
        match e {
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
        let mut app = App::new();
        for t in ["milk", "eggs", "tea"] {
            app.handle(add(t), &mut ());
        }
        assert_eq!(shown(&app), [(0, "milk", false), (1, "eggs", false), (2, "tea", false)]);
        app.handle(In::TodosRows(1, RowEvent::Toggle), &mut ());
        app.handle(In::TodosRows(0, RowEvent::Delete), &mut ());
        assert_eq!(shown(&app), [(1, "eggs", true), (2, "tea", false)]);
        // to a deleted row, and to a key that never was: nobody takes them
        app.handle(In::TodosRows(0, RowEvent::Toggle), &mut ());
        app.handle(In::TodosRows(9, RowEvent::Toggle), &mut ());
        app.handle(add("jam"), &mut ());
        app.handle(In::TodosRows(1, RowEvent::Toggle), &mut ());
        assert_eq!(shown(&app), [(1, "eggs", false), (2, "tea", false), (7, "jam", false)]);
    }

    /// A list that adds and deletes forever keeps only its live rows.
    #[test]
    fn only_live_rows_are_kept() {
        let mut app = App::new();
        for n in 0..1000 {
            app.handle(add(&format!("t{n}")), &mut ());
            let k = *app.todos_rows.keys().next().unwrap();
            if n % 2 == 1 {
                app.handle(In::TodosRows(k, RowEvent::Delete), &mut ());
            }
        }
        assert_eq!(app.todos_rows.len(), 500);
    }
}
