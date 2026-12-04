# In Rust

`graph!` writes a program on events as one Rust type, `App`, with `App::new()` and
`app.handle(e)`, one `enum In` of what can be handed in and one `enum Out` of what is sent
outside. Rust never reads the program's fields: it hands events in and carries out what comes
out. (The Rust on this page follows the hand-written targets the generator matches,
`crates/graph-codegen/tests/targets/events/`; the generator and those targets are not moved
to `EventHandler` and `Changed` yet, [Not built yet](../limits/not-built-yet.md).)

```rust
let (mut app, sent) = App::new();                  // the first look, and what it sent
let sent = app.handle(In::FrontDoor(Event::Push)); // one event, and what it caused
```

## The interface

- **`In`** has one variant per input of the program: per handler with an input of its own
  (`front_door: Door: { id }` is `In::FrontDoor`), per topic (`kitchen: [Reading; _]` is
  `In::Kitchen`), and per collection of handlers made while the program runs, with the key
  (`todos.rows.at[k]` is `In::TodosRows(k, …)`). A variant carries what its input takes: one
  kind's fields, or an `enum` of the kinds when it takes several (the door's arm `e: Push |
  Lock | Unlock`). `Init` is no variant: it is every handler's first event, which `App::new` is.
- **`Out`** has one variant per kind that reaches a value outside the program (`files`,
  `clock`, `browser`, an `Entity` of the program nobody handles, or no `to` and no handler
  around the sender that takes it). Where it
  goes is not in it when that is known when compiling; a reply to a client the request named
  carries it.
- **`handle`** returns `Vec<Out>`, and a `Result` only where something can fail as the program
  runs: a whole number past the `Int64` it is kept in, or a run that does not end past the
  host's limit (`graph_runtime::Cascade`).

The design goes further: `In` typed by the path of what it is sent to, and what is sent
outside handed to an `Outputs` trait, one method per kind, with no `Vec` (so it works on
`no_std`). That is being built separately.

## What it keeps

Only what can still matter, updated in place: how a field reads its input says how much
([Step by step](machines.md), "What is kept").

| The field | What `App` keeps |
| --- | --- |
| `events.len` | a count, `+= 1` |
| `[t for t: Toggle in events].len % 2 == 1` | a `bool`, flipped by each |
| `events is [.., Delete, ..]` | a `bool`, set by the first, or nothing when the handler is dropped once it is true |
| `match event { t: Typed => t.text, Init => "" }` | the newest event's field |
| `notices[0..100]` | a window of the newest hundred (a `VecDeque`) |
| a field that reads `state` | its value, stepped |
| a value watched with `Changed` | what it was at the last look, or nothing when that is the state before the run |

A handler's step is a fold, and the compiler writes it as one: a type with a start and a
step, shared by every handler made from one definition. For the doors of
[Step by step](machines.md):

```rust
pub enum Status { Closed, Open, Locked }       // `Default` is `Closed`: `Init => Closed`

impl Status {
    /// `Door`'s step: the status after `e`, from the status one step ago.
    const fn step(self, e: Event) -> Status {
        match (self, e) {
            (Status::Closed, Event::Push) => Status::Open,
            (Status::Open, Event::Push) => Status::Closed,
            (Status::Closed, Event::Lock) => Status::Locked,
            (Status::Locked, Event::Unlock) => Status::Closed,
            (was, _) => was,
        }
    }
}

pub struct App { front_door: Status, back_door: Status }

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

The recursion is never worked out again, and no earlier steps are stored: the deepest read
back is `state`, so one value is kept. An instance's values known when compiling
(`smoothing: 0.2`) are folded into the step as `const`s.

## Watching a value

A handler that watches a value with `Changed` takes a step as the value changes. When the
value is one that changes only inside a run, what it was at the last look is that value as
the run began: a local, and nothing stored. For the garage and its timer of
[The outside world](the-outside-world.md):

```rust
pub fn new() -> (Self, Vec<Out>) {
    // the first look: the garage is closed, so the timer sends `StopTimer`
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
        Status::Open => vec![Out::StartTimer(START_TIMER)],   // `every_ms: 1000`, a `const`
        Status::Closed => vec![Out::StopTimer],
        Status::Locked => Vec::new(),
    }
}
```

## Asking the world

A request to a value outside the program is an `Outputs` method like any kind sent outside,
and the answers come back as the asker's `In`. For a file's lines counted as they come
([The outside world](the-outside-world.md); target `events/lines.rs`):

```rust
pub enum FileLinesEvent { Opened(Opened), Line(Line), Ended, Failed(Failed) }
pub enum In { Log(FileLinesEvent) }
pub trait Outputs { fn read_lines(&mut self, e: ReadLines); }
pub struct App { log_count: i64, log_status: Status, log_reason: Option<Reason> }

impl App {
    /// The first look: `log` asks for the file's lines.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.read_lines(ReadLines { path: "app.log".to_string() });
    }

    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        let In::Log(e) = e;
        match e {
            FileLinesEvent::Opened(_) => {}
            FileLinesEvent::Line(_) => self.log_count += 1,
            FileLinesEvent::Ended => self.log_status = Status::Loaded,
            FileLinesEvent::Failed(f) => {
                self.log_status = Status::Missing;
                self.log_reason = Some(f.reason);
            }
        }
    }
}
```

The program reads `log.count`, so no line is kept; the host carries the `ReadLines` out with a
`BufRead` loop, handing in one `Line` at a time, and the file is read in constant memory. (The
Rust of `FileText`, `OpenFile` and `EnvWatch` is not generated yet: [Not built
yet](../limits/not-built-yet.md).)

## Handlers made while the program runs

Rows keyed by their `Add`'s place are a `BTreeMap` by place: places only grow, so a new row
is an `insert` at the end, and an event to a row comes with its key. A row whose `deleted`
became true can change nothing any more, so a `Delete` removes it. For the todo list of
[Rows in a list](things-in-a-list.md):

```rust
pub enum In { Todos(Add), TodosRows(Place, RowEvent) }
pub struct Row { pub title: String, pub done: bool }
pub struct App { next_place: Place, todos_rows: BTreeMap<Place, Row> }

pub fn handle(&mut self, event: In) -> Vec<Out> {
    let place = self.next_place;
    self.next_place += 1;                      // this event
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
Where handling each answer in place gives that order, it is in place: a handler's step is an
arm of its input's `match`, and an event to a handler inside is that handler's update. Where
it would not (two handlers answer each other, a watcher's event changes what the watchers
read), `App` keeps a queue of the events still to handle, and past the host's limit for one
handed-in event (`graph_runtime::EVENT_LIMIT`, 500) `handle` stops with an error: a run that
does not end is a mistake in the program, not an event to handle.

Each target is checked event by event against the runtime the REPL uses: what is sent, and
the values the program shows.
