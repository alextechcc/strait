# In Rust

`graph!` writes a program on events as one Rust type, `App`, with `App::new()` and
`app.handle(e)`, one `enum In` of what can be handed in and one `enum Out` of what is sent
outside. Rust never reads the program's fields: it hands events in and carries out what comes
out. (The Rust on this page is the hand-written targets the generator matches,
`crates/graph-codegen/tests/targets/events/`; what it does not write yet is in [Not built
yet](../limits/not-built-yet.md).)

```rust
let (mut app, sent) = App::new();                  // hands in `Start`
let sent = app.handle(In::FrontDoor(Event::Push)); // one event, and what it caused
```

## The interface

- **`In`** has one variant per input of the program: per thing with an input
  (`front_door: Door: { id }` is `In::FrontDoor`), per topic (`kitchen: [Reading; _]` is
  `In::Kitchen`), and per collection of things made while the program runs, with the key
  (`todos.rows.at[k]` is `In::TodosRows(k, …)`). A variant carries what its input takes: one
  kind's fields, or an `enum` of the kinds when it takes several (`[Event; _]` takes every
  kind of the program).
- **`Out`** has one variant per kind that reaches a thing outside (`files`, `clock`,
  `browser`, an `Entity` of the program with no input). Where it goes is not in it when that
  is known when compiling; a reply to a client the request named carries it.
- **`handle`** returns `Vec<Out>`, and a `Result` only where something can fail as the program
  runs: a whole number past the `Int64` it is kept in, or a run that does not end past the
  host's limit (`graph_runtime::Cascade`).

## What it keeps

Only what can still matter, updated in place: how a field reads its input says how much
([Recurrence](machines.md), "What is kept").

| The field | What `App` keeps |
| --- | --- |
| `steps.len` | a count, `+= 1` |
| `[t for t: Toggle in steps].len % 2 == 1` | a `bool`, flipped by each |
| `steps is [.., Delete, ..]` | a `bool`, set by the first, or nothing when the thing is dropped once it is true |
| `match steps { [t, ..] => t.text, [] => "" }` | the newest event's field |
| `notices[0..100]` | a window of the newest hundred (a `VecDeque`) |
| a `Recurrence` that reads `history[1]` | its value, stepped |
| an `EventOnChange` | what it saw at the end of the run before, or nothing when that is the state before the run |

A `Recurrence` is a fold, and the compiler writes it as one: a type with a start and a step,
shared by every thing made from one definition. For the doors of [Recurrence](machines.md):

```rust
pub enum State { Closed, Open, Locked }        // `Default` is `Closed`: `[] => Closed`

impl State {
    /// `Door`'s step: the state after `e`, from the state one step ago.
    const fn step(self, e: Event) -> State {
        match (self, e) {
            (State::Closed, Event::Push) => State::Open,
            (State::Open, Event::Push) => State::Closed,
            (State::Closed, Event::Lock) => State::Locked,
            (State::Locked, Event::Unlock) => State::Closed,
            (was, _) => was,
        }
    }
}

pub struct App { front_door: State, back_door: State }

impl App {
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::FrontDoor(e) => self.front_door = self.front_door.step(e),
            In::BackDoor(e) => self.back_door = self.back_door.step(e),
        }
        Vec::new()
    }
}
```

The recursion is never worked out again, and no history is stored: the deepest `history`
read is `history[1]`, so one value is kept. An instance's values known when compiling
(`smoothing: 0.2`) are folded into the step as `const`s.

## Watching after a run

An `EventOnChange` sends as its value changes. When the value is one that changes only
inside a run, what it saw last is that value as the run began: a local, and nothing stored. For the garage of [The outside world](the-outside-world.md):

```rust
pub fn new() -> (Self, Vec<Out>) {
    // the first look: the garage is closed, so `stop_timer` sends
    (Self::default(), vec![Out::StopTimer])
}

pub fn handle(&mut self, event: In) -> Vec<Out> {
    let In::Garage(e) = event;
    let before = self.garage;
    self.garage = before.step(e);
    if self.garage == before {
        return Vec::new();
    }
    match self.garage {
        State::Open => vec![Out::StartTimer(START_TIMER)],   // `every_ms: 1000`, a `const`
        State::Closed => vec![Out::StopTimer],
        State::Locked => Vec::new(),
    }
}
```

## Things made while the program runs

Rows keyed by their `Add`'s place are a `BTreeMap` by place: places only grow, so a new row
is an `insert` at the end, and an event to a row comes with its key. A row whose `deleted`
became true can change nothing any more, so a `Delete` removes it. For the todo list of
[Things in a list](things-in-a-list.md):

```rust
pub enum In { Todos(Add), TodosRows(Place, RowEvent) }
pub struct Row { pub title: String, pub done: bool }
pub struct App { next_place: Place, todos_rows: BTreeMap<Place, Row> }

pub fn handle(&mut self, event: In) -> Vec<Out> {
    let place = self.next_place;
    self.next_place += 2;                      // this event, and the run's `RunDone`
    match event {
        In::Todos(a) => {
            self.todos_rows.insert(place, Row { title: a.title, done: false });
        }
        In::TodosRows(k, RowEvent::Toggle) => {
            if let Some(row) = self.todos_rows.get_mut(&k) {
                row.done = !row.done;
            }
        }
        In::TodosRows(k, RowEvent::Delete) => {
            self.todos_rows.remove(&k);
        }
    }
    Vec::new()
}
```

Places are counted only because something reads them; a program that reads no `place`
counts nothing.

## Events that answer events

All the answers to one event come before any answer to those answers ([A run](a-run.md)).
Where handling each answer in place gives that order, it is in place: an `EventMapping` is an arm of
its input's `match`, and an event to a thing inside is that thing's update. Where it would
not (two things answer each other, a watch's event changes what the watches read), `App`
keeps a queue of the events still to handle, and past the host's limit for one handed-in
event (`graph_runtime::EVENT_LIMIT`, 500) `handle` stops with an error: a run that does not
end is a mistake in the program, not an event to handle.

Each target is checked event by event against the runtime the REPL uses: what is sent, and
the values the program shows.
