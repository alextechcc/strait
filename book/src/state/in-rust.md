# In Rust

*This page describes the Rust the generator makes for the earlier pieces (`Receiver`,
`Sender`, `Machine`). The generator moves to inputs, `On` and `Series` next
(`crates/graph-codegen/tests/targets/events/README.md`, "Targets for the new design"); read
`events_in` below as a thing's input (`steps`) and a `Machine`'s state as a `Series`.*

`graph!` writes a program on events as one Rust type, `App`, with `App::new()` and
`app.handle(e)`, one `enum In` of what can be handed in and one `enum Out` of what is sent
outside. Rust never reads the program's fields: it hands events in and carries out what comes
out.

```rust
let (mut app, sent) = App::new();                            // hands in `Start`
let sent = app.handle(In::OnClick { to: To::Panel });        // one event, and what it caused
```

## The interface

- **`To`** names where an event can be handed: one variant per thing with an id of its own
  (`counter: Counter: { id }` is `To::Counter`), one carrying a key per collection of things
  made while the program runs (`todos.rows.at[n]` is `To::TodosRow(n)`), and `Topic(String)`
  for a channel. Things outside (`files`, `clock`, an `Entity` that receives nothing) are not
  in it.
- **`In`** has one variant per kind of event the program declares, its fields after
  `to: To`.
- **`Out`** has one variant per kind that reaches a thing outside: no `to` when where it goes
  is known when compiling (`Show { count }` to `display`), `to: Id` when it is chosen as the
  program runs (`Reply { to: Id, … }`). Where every kind sent out has one sender with an id,
  `Out::from` says who sent it, for the host to answer there.
- **`Id`**, when a field holds one, has a variant per thing the program names: each thing
  with an id of its own and each thing outside it writes as an `Entity` (`client: Entity: {
  id }`), and `Host(u64)` for those the host makes (a connection). A kind of event
  (`Tick: { id }`) is no `Id`: a thing outside is always written as an `Entity`.
- **`handle`** returns `Vec<Out>`; it returns `Result<Vec<Out>, Refusal>` when a value the
  program keeps can come to have none (a whole number past the `Int64` it is kept in), and
  from then on refuses every event, since every value is a fold over every event so far; and `Result<Vec<Out>, graph_runtime::Cascade>` when events can answer events
  without end (below).

## What it keeps

Only what its readers need, updated in place. How a field reads its history (`events_in`, a
list that only grows at its end, and the lists `for` and `[a, ..h]` make from it) says what it
keeps:

| The field | What `App` keeps |
| --- | --- |
| `events_in.len`, `[t for t: Toggle in events_in].len` | a count, `+= 1` |
| `[t for t: Toggle in events_in].len % 2 == 1` | a `bool`, flipped by each |
| `events_in is [.., Delete, ..]` | a `bool`, set by the first |
| `[e.id for e in events_in]`: a list read whole whose members are not events | a `Vec`, pushed |
| `events_in[-1].text ?? ""`, `match events_in[-1] { … }` | the field's value, worked out again when an event arrives |
| a field that reads its value one event earlier (a `Machine`'s `before`) | the thing's state, stepped |
| a field read only by `events_out` through `events_in[-1]` | nothing |
| a `Watch` | the value it last saw: a plain value when its first look is known when compiling, else an `Option` |
| `[[n, Row: { id: id[n], … }] for n in 0..adds.len]`, a list grown from a history with things inside | a `Vec` of what each thing keeps, pushed as each is made |

A `Machine`'s state is a type with a start and a step, shared by every thing made from one
definition: for the doors of [Machines](machines.md),

```rust
pub enum DoorState { Closed, Open, Locked }
pub enum DoorEvent { Push, Lock, Unlock }

impl DoorState {
    pub const INIT: Self = DoorState::Closed;                // `Init`'s arm
    pub const fn step(self, event: DoorEvent) -> Self {      // the definition's `match`
        match (self, event) {
            (DoorState::Closed, DoorEvent::Push) => DoorState::Open,
            (DoorState::Open, DoorEvent::Push) => DoorState::Closed,
            (DoorState::Closed, DoorEvent::Lock) => DoorState::Locked,
            (DoorState::Locked, DoorEvent::Unlock) => DoorState::Closed,
            _ => self,
        }
    }
}
```

Arms of a `match` that cannot fit what is known when compiling are left out (`[_, Init]`
never fits a step after the first). A state of one `F64` is stepped by a free function
(`exp_filter_step`), whose arithmetic is Rust's own `f64` arithmetic (`* 0.2`, `* 0.8`):
the exact smoothing factor meets the `F64` as its nearest `f64`, rounded when compiling. The
instance's parameters known when compiling (`smoothing: 0.2`) are folded into the step.

## Events whose receiver is known

An event whose receiver is known when compiling is not a value at run time: handing it to a
thing is the thing's updates, written in place, and what the thing sends in answer
(`events_out`, with `events_in[-1]` the event just heard) is delivered the same way, after
them. For the counter and panel of [Senders](senders.md), with a
watch that shows the count outside:

```rust
pub enum To { Counter, Panel, Shown, Topic(String) }
pub enum In {
    OnClick { to: To },
    Increment { to: To },
    CountChanged { to: To, old: Option<i64>, new: i64 },
    Show { to: To, count: i64 },
}
pub enum Out { Show { count: i64 } }

pub struct App { counter_count: i64, shown_watch: i64 }

impl App {
    // the watch's first look is known when compiling: the count is 0
    pub fn new() -> (Self, Vec<Out>) {
        (Self { counter_count: 0, shown_watch: 0 }, vec![Out::Show { count: 0 }])
    }

    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        match event {
            // the counter hears what is sent to it; the panel answers a click with
            // `Increment: { to: counter }`
            In::OnClick { to: To::Counter }
            | In::Increment { to: To::Counter }
            | In::CountChanged { to: To::Counter, .. }
            | In::Show { to: To::Counter, .. }
            | In::OnClick { to: To::Panel } => self.counter_count += 1,
            In::CountChanged { to: To::Shown, new, .. } => out.push(Out::Show { count: new }),
            _ => {}
        }
        self.watches(&mut out);
        out
    }

    /// After the run: each watch sends its event when its value changed.
    fn watches(&mut self, out: &mut Vec<Out>) {
        let new = self.counter_count;
        if self.shown_watch != new {
            self.shown_watch = new;
            out.push(Out::Show { count: new });
        }
    }
}
```

## Things made while the program runs

A list grown from a history, `[… for n in 0..adds.len]`, gains a member each time `adds`
does, and `adds[n]` there is the member that made it. When its members are things that
receive (each with `id: id[n]`), each is made while the program runs: `App` keeps a `Vec` of
a struct of what each keeps, named for its definition, and an event to one comes with its
key. For the todo list of [Things in a list](things-in-a-list.md):

```rust
pub struct Row { pub title: String, pub done: bool, pub deleted: bool }
pub struct App { todos_rows: Vec<Row> }

match event {
    In::Add { to: To::Todos, title } => self.todos_rows.push(Row { title, done: false, deleted: false }),
    In::Toggle { to: To::TodosRow(n) } => {
        if let Some(row) = self.todos_rows.get_mut(n) {
            row.done = !row.done;
        }
    }
    // …
}
```

A row's field that reads what it was made from (`title: adds[n].title`) is worked out when
it is made and kept; a key with no row is heard by nobody.

## Events that answer events

All the answers to one event come before any answer to those answers, as the log holds
them. Where handling each answer inline, as above, gives that order, it is inline. Where it
would not (a thing answers an event that another answer comes after, two things answer each
other, a watch's event changes what the watches read), `App` keeps a queue: `handle` puts the
event in, takes events out one at a time (`run`), each answer to a thing inside goes to the
end of the queue (`queue.push_back(In::Pong { to: To::Rec })`), and after the queue is empty
the watches look again, until nothing changes. Past a limit of events for one handed-in
event (`graph_runtime::EVENT_LIMIT`, 500, the REPL's too; `app.set_limit(n)` changes it),
`handle` stops with `Err(Cascade { event, limit })`: a cascade that does not end is a bug in
the program, not an event to handle.

A door's `Push` is a call of its step; a `TimedDoor` that sends on its state keeps the state
before the step in a local (`let before = self.garage;`), never stored. A reply to an id that
arrived in a request (`to: r.conn`) is a `match` on the id: an arm per receiver among the ids,
the rest out.

The hand-written targets (`crates/graph-codegen/tests/targets/events_*.rs`) are what this is
measured against, and every program is checked event by event against the runtime the REPL
uses (`crates/graph/tests/events_rust.rs`). What is not built yet is in [Not built
yet](../limits/not-built-yet.md): the page, and things made while the program runs that send,
listen to a channel or are `Machine`s.
