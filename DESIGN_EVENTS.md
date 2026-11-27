# Events In, Events Out: the design to build

Approved by the designer, 2026-11-27 (rewritten the same day around indexing, folds as recursion, self). The published page is "Events In, Events Out" (claude.ai artifact N9DHpx7DDJNESw8fgkX3EP); this file is its source. Where this file and the book or the build differ, this file is the newer decision.

  Events In, Events Out
  The whole interface between a newlang app and Rust, and how a program hears, keeps state, and sends. The world is the stateful place; the program describes what should change.
  The design. Rust hands the app one event at a time and gets back the events for the outside world. Inside, every event is filed under its address: a thing hears by reading a key (events.at[self], events.at["all"]), keeps state as a fold written as a recursion with base cases, and sends with Sender. Watch and When are library code over the runtime's one event of its own, RunDone. The page is watched part by part, each part sending its own command.
  Decided on 2026-11-27: hearing is indexing (no Receiver, no subscribing); a fold is a recursion with base cases using self (no Machine, no Init); in { ..x, … } the name after .. keeps its outer meaning; what a step sees is the program just after the event before its own; the page sends a command per part.
  Status: the evaluator, the generator, the hosts and the book run the earlier pieces (Receiver, Machine with on/Init/before, a Watch mechanism). Moving them to this page is the next build; section 9 lists what it needs.

## 1. The shape

Rust creates the app once (`App::new()`), then hands it one event at a time
(`app.handle(e)`); each call returns the events addressed to the outside world. Rust never
reads the program's fields. Everything that happens is an event: a click, a file's contents
coming back, a timer's tick, launch itself (`Start`).

| What | How it is written |
| --- | --- |
| hearing | indexing: `events.at[self]` (your own mail), `events.at["all"]` (a channel) |
| state | a fold: a recursion with base cases over the events you read |
| sending | `Sender`: `events_out`, what the newest event you read sends |
| reacting to a value | `Watch` / `When`: library code over the runtime's `RunDone` events |
| the page | `view`; each part that can change sends its own command to the browser |

The runtime does three things: it files each event under its address, it collects what the
senders send, and it sends `RunDone` after each run. Everything else is written in the
library, in the language.

## 2. The library (`events.graph`)

```graph
// ---- what travels, and where
/// Anything that happens: a value carrying the id of its kind (`Read: { id, path }`).
/// Sent, it also says where it goes: `Read: { to: files, path: "a.txt" }`.
Event: { id: Id };
/// One particular thing.
Entity: { id: Id };
/// A named channel: any text.
Topic: Str;
/// Where an event goes: a thing, or a channel. A text is never a thing.
Address: Entity | Topic;

// ---- the log, filed by address
/// Every event sent so far, filed under its address, oldest first. Each entry keeps its place
/// in the whole log and who sent it (`None` for what the host hands in). A thing is a key by
/// its identity (its id), a channel by its text.
events: OrderedMap: { … };      // Address → [{ place: Nat, from: Id | None, event: Event }; _]
/// Several of those lists merged back into log order, by `place`.
InLogOrder: { lists: [[{ place: Nat, event: Event }; _]; _], events: … };

// ---- sending
/// Sends `events_out`, the events the newest event in `events_in` causes, each time
/// `events_in` gains an event. Each goes where its `to` says, after the event that caused it;
/// one with no `to` goes back to the sender itself. A reply to a request goes back to
/// whoever sent the request (`from`), so no event carries its sender's address.
Sender: { events_in: [Event; _], events_out: [Event: { to: Address }; _] };

// ---- reacting to a value: written on top of the above
/// Sent by the runtime to the channel "runs" at the end of each run.
RunDone: { id };
/// Sends `on_change: { old, new }` each time `value` differs from what it was at the end of
/// the run before (the first time, `old` is `None`).
Watch: self: Sender: {
    value:      _,
    on_change:  Event: { to: Address },
    events_in:  events.at["runs"] ?? [],
    events_out: match events_in {
        []          => [],
        [_]         => [{ ..on_change, old: None, new: value }],
        [..rest, _] => match { ..self, events_in: rest }.value == value {
            true  => [],
            false => [{ ..on_change, old: { ..self, events_in: rest }.value, new: value }],
        },
    },
};
/// Sends `send` each time `condition` becomes true.
When: self: Sender: {
    condition:  Bool,
    send:       Event: { to: Address },
    events_in:  events.at["runs"] ?? [],
    events_out: match events_in {
        []          => [],
        [_]         => match condition { true => [send], false => [] },
        [..rest, _] => match [{ ..self, events_in: rest }.condition, condition] {
            [false, true] => [send],
            _             => [],
        },
    },
};
```

```graph
// ---- the outside world (io.graph, html.graph): things that live outside the program
files:   Entity: { id };    // Read, Write
clock:   Entity: { id };    // StartTimer, StopTimer; Ticks go back to whoever started one
browser: Entity: { id };    // Patch: the page's commands
/// Handed in by `App::new()`, to the channel "start".
Start: { id };
/// Things the host makes while running (a client, a tab) arrive inside events, as entities.
Connected: { id, conn: Entity };
```

## 3. Names, and why

| Name | Why |
| --- | --- |
| `Event` | What everyone calls a thing that happened. Sent, it carries its `to`; no separate message type. |
| `id`, `Id` | One concept for "unique": `id` is unique to where it is written, `Id` is every id. |
| `Entity` | One particular thing. It adds identity and nothing else. |
| `Address`, `Topic` | What goes in `to`: a thing, or a channel. |
| `events` | The log, filed by address. Hearing is reading a key. |
| `self` | The value being defined: the book's "naming the value" (`Total: self: { … }`). |
| `Sender` | What it does. Kept as a declaration because collecting every field called `events_out` would be a rule about spelling. |
| `events_in` / `events_out` | The events a thing reads, and what the newest of them sends. |
| `Watch`, `When` | What they do. Library code, not a mechanism. |
| `RunDone` | The one event the runtime makes: the end of a run. |

Gone, and why: `Receiver` and `listens_to` (hearing is indexing), `Machine`, `Init`, `event`,
`before`, `on` (a fold is a recursion with base cases), `Message` (an event carries its `to`).

## 4. Identity

One concept: **`id` is a value unique to where it is written**, `Id` is every id in the
program, and `{ id }` is short for `{ id: id }`.

```graph
OnClick: { id, x: Int32 };      // on a definition: one id, shared by every OnClick: a kind
front_door: Door: { id };       // on an instance: its own id: one thing
rows: [Row: { id: id[n], title: adds[n].title } for n in 0..adds.len];   // in a for: one per key you give
```

- **Kinds and things are the same idea**, written in different places. A kind with no other
  fields is still a struct (`Increment: { id }`), so it can be sent.
- **In a `for`, you give the key.** A bare `id` inside a `for` would be one id for every
  member, so it does not build. Write `id[k]` with a key that stays with the member (React's
  `key`, Elm's `Html.Keyed`). Two members with the same key are one thing.
- **An id is a path** from a statement through fields and keys: `front_door`,
  `shopping → rows → 0`. Two lists made by one definition have different rows. You never write
  a path out.
- **A copy keeps its ids.** Copying moves no place: `{ ..self, events_in: rest }` is the same
  thing, over a shorter history.
- **Address a thing by writing it**: `to: counter`, `Toggle: { to: shopping.rows.at[0] }`.
- **Read your own mail by indexing with `self`**: `events.at[self]`. A thing never writes its
  own address into an event: an event with no `to` goes back to its sender, and a reply goes
  back to `from`.
- **Identity is not value equality.** `==` compares values: the front door before and after a
  `Push` are not `==`, but they are the same thing (the same id). Only the library compares
  ids.
- **Identity is where a thing is made.** A row built in another list has another path, so
  another id and an empty history. Make each thing in one place and choose what to show by
  filtering, as React remounts a component that moves to another parent.

## 5. Folds: a recursion with base cases

A value that follows from its own earlier value is a **left fold** over the events it reads
(Haskell's `foldl`, JavaScript's `reduce`), written as a recursion: a base case for each depth
of history too short to go on, and a case that takes the newest event off the end and reads
`self` over the rest.

```graph
Total: self: { events_in: [Paid; _], total: match events_in {
    []          => 0,
    [..rest, p] => { ..self, events_in: rest }.total + p.amount,
} };

Rate: { events_in: [Reading; _], rate: match events_in {
    [] | [_]    => 0,                    // fewer than two readings: no rate yet
    [.._, a, b] => b.value - a.value,
} };

check: (Total: { events_in: [Paid: { amount: 3 }, Paid: { amount: 4 }] }).total;
check: 7;
```

It reads as a list's `len` does in the prelude (`len: rest.len + 1`): the same field, one step
back.

- **`{ ..self, events_in: rest }` is "this, over the history before the newest event".** The
  `self` after `..` keeps its outer meaning (question 101), and `events_in` written beside it
  replaces the copied one.
- **Base cases say what each too-short history means** (`[]`, `[_]`), so several states without
  full information can each be written. There is no `Init`: `[]` is the start.
- **The deepest pattern says how much history is kept.** `[.._, a, b]` keeps two readings; a
  case reading `{ ..self, events_in: rest }` keeps one earlier value. "Keep only what readers
  need" can be read off the code.
- **The compiler and runtime recognise the recursion as a fold**: a value reading itself over
  its own list without the newest member keeps that one earlier value and steps it, instead of
  working the recursion out again.
- **A kind folds over whatever list it is given.** The kind says what `events_in` holds; an
  instance says where it comes from (`events.at[self]`, a channel, a filtered list), and a test
  gives a list by hand.
- A count is not a fold at all: it is `events_in.len`.

## 6. How events move

**Hearing is indexing.** Every event is filed under its `to`. A thing reads the keys it wants:
its own mail (`events.at[self]`), a channel (`events.at["all"]`), another thing's address. A
thing reading two keys merges them back into log order with `InLogOrder`. Nothing subscribes
and nothing delivers; the compiler knows which readers read which key, so an event sent to `k`
only steps the readers of `k`.

**A run** is one handed-in event and everything it causes:

1. The handed-in event is filed under its address.
2. Each `Sender` whose `events_in` gained that event sends its `events_out`: each event is filed
   under its `to`, after the event that caused it, with `from` the sender's id; no `to` means
   the sender. Senders are taken in the order they are first reached (statements in written
   order, depth first); each event filed is handled the same way in turn, so all answers to one
   event come before any answer to those answers.
3. At the end, the runtime files `RunDone` under `"runs"`, which is how `Watch`es and `When`s
   look; their events start a new run, which ends with another `RunDone`.
4. What is addressed to the outside world's things is what `app.handle(e)` returns, each with
   its `from`; the host sends its answers back to that `from`.
5. Events that keep causing events past the host's limit for one handed-in event stop the run,
   and `handle` returns a Rust error naming the event that started it.

**What a step sees** (decided): the program as it was just after the event before its own in
the log. A step may read anything. The order of a sender's `events_out` means something, which
is why it is a list. Nothing extra is stored: this is what handling events one at a time does,
and the generated Rust updates each value in place.

**When things happen: three rules.**
1. Only the runtime decides when: it hands events in.
2. A sender answers the newest event it reads, once per event.
3. What should hold for a while is declared as a value, and watched: after each run, a `Watch`
   compares the value with what it was, and `When` fires as a condition becomes true.

**The page: each part asks for its own command** (decided). The page's meaning is the page
after a handed-in event compared with the page before. Each part of a view that can change is
watched on its own and asks for exactly the command it needs, as Svelte and Solid do:

| A part of the view | Watched on | On a change it sends `browser` |
| --- | --- | --- |
| a text that reads `count` | the text | `SetText: { at, text }` |
| an attribute (`checked: done`) | the value | `SetAttribute: { at, name, value }` |
| a keyed list of rows (an `OrderedMap`) | its rows | `Insert` per added key, the row's `on_removed` per removed key, `Move` per moved key |

Nobody writes these watches: `html.graph` puts them on each part that can change, and the first
page goes out on `Start` as one `Insert`. A hook is written only for something other than the
usual:

```graph
li: { key: n, body: [title] }                                     // leaves with Remove
li: { key: n, on_removed: FadeOut: { ms: 200 }, body: [title] }   // leaves with FadeOut
```

The commands are the page's interface with the host: `html.graph` declares them and the browser
carries them out. A leaving (fading) element counts as already gone, so a quick re-add of the
same key does not collide with it. A test checks the per-part commands give the same page as a
whole-page diff.

## 7. The twelve cases

**1. A click counter.**
```graph
Counter: self: { count: (events.at[self] ?? []).len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
```

**2. A panel that turns clicks into `Increment`s for a counter.**
```graph
Increment: { id };
Panel: self: Sender: {
    target:     Address,
    events_in:  events.at[self] ?? [],
    events_out: match events_in { [.._, _: OnClick] => [Increment: { to: target }], _ => [] },
    view:       button: { onclick: OnClick, body: "+1" },
};
panel: Panel: { id, target: counter };
```

**3. A log that hears a channel and one panel.**
```graph
log: { lines: [f"{e}" for e in (InLogOrder: { lists: [events.at["all"] ?? [], events.at[panel] ?? []] }).events] };
```
It reads two keys: what is sent to `"all"` and to the panel (the panel's clicks, not the
`Increment`s the panel sends on). It has no id, so nothing can send to it.

**4. A door, several doors.**
```graph
Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: self: {
    events_in: [Event; _],
    { state: Closed | Open | Locked }: match events_in {
        []          => { state: Closed },
        [..rest, e] => match [{ ..self, events_in: rest }.state, e] {
            [Closed, Push]   => { state: Open },
            [Open,   Push]   => { state: Closed },
            [Closed, Lock]   => { state: Locked },
            [Locked, Unlock] => { state: Closed },
            [s, _]           => { state: s },
        },
    },
};
front_door: Door: { id, events_in: events.at[self] ?? [] };
back_door:  Door: { id, events_in: events.at[self] ?? [] };

check: (Door: { events_in: [Push, Push, Lock] }).state;
check: Locked;
```
The kind holds the logic; each door reads its own mail. `[s, _] => { state: s }` is real logic:
a `Push` while locked changes nothing.

**5. An exponential filter.**
```graph
Reading: { id, value: Numeric };
ExpFilter: self: {
    events_in: [Reading; _],
    smoothing: Numeric,
    initial:   Numeric,
    value: match events_in {
        []          => initial,
        [..rest, r] => { ..self, events_in: rest }.value * smoothing + r.value * (1 - smoothing),
    },
};
room: ExpFilter: { events_in: [r for r: Reading in events.at[kitchen_sensor] ?? []], smoothing: 0.2, initial: 20 };

check: (ExpFilter: { smoothing: 0.2, initial: 0, events_in: [Reading: { value: 1 }, Reading: { value: 1 }] }).value;
check: 0.96;
```

**6. A form with three independent fields.**
```graph
Typed: { id, text: Str };
Field: self: {
    text: match events.at[self] ?? [] { [.._, t: Typed] => t.text, _ => "" },
    view: input: { oninput: Typed, value: text },
};
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```
None is a fold: each field is its newest `Typed`.

**7. A file viewer.**
```graph
Load:          { id, path: Str };
Read:          { id, path: Str };                     // to files
ReadCompleted: { id, request: Read, contents: Str };  // back, to whoever sent the Read
ReadFailed:    { id, request: Read, error: Str };

Viewer: self: Sender: {
    events_in:  events.at[self] ?? [],
    events_out: match events_in { [.._, l: Load] => [Read: { to: files, path: l.path }], _ => [] },
    view: pre: { body: match events_in {
        [.._, l: Load]          => f"loading {l.path}",
        [.._, r: ReadCompleted] => r.contents,
        [.._, f: ReadFailed]    => f"could not read: {f.error}",
        _                       => "",
    } },
};
viewer: Viewer: { id };
```
Waiting is a state: the newest event is a `Load`. There are no callbacks or `await`; a test is a
history (`[Load: { path: "a.txt" }, ReadCompleted: { … }]`).

**8. A todo list, rows with their own identity.**
```graph
Add: { id, title: Str };  // to the list
Toggle: { id };           // to a row
Delete: { id };           // to a row (not `Remove`: that is the page's command)

Row: self: {
    title:   Str,
    mail:    events.at[self] ?? [],
    done:    [t for t: Toggle in mail].len % 2 == 1,
    deleted: mail is [.._, Delete, .._],
    view:    li: { body: [input: { type_: "checkbox", checked: done, onclick: Toggle },
                          title, button: { onclick: Delete, body: "×" }] },
};
Todos: self: {
    adds: [a for a: Add in events.at[self] ?? []],
    rows: OrderedMap: { pairs: [[n, Row: { id: id[n], title: adds[n].title }] for n in 0..adds.len] },
    view: ul: { body: keyed_rows: { rows, shown: { deleted: false } } },
};
todos: Todos: { id };
```
Each row is keyed by `n`, the number of its `Add`; `Add`s are only appended, so a row's number
never changes. `keyed_rows` shows the rows with their keys, so the page moves and removes rows by
key.

**9. An HTTP endpoint.**
```graph
Request: { id, conn: Entity, method: Str, path: Str };   // on "http"; conn is the client
Reply:   { id, status: Int32, body: Str };               // to the client

hello: Sender: {
    events_in:  [r for r: Request in events.at["http"] ?? []],
    events_out: match events_in {
        [.._, r] => [Reply: { to: r.conn, status: 200, body: f"hello {r.path}" }],
        []       => [],
    },
};
```

**10. A timer that runs only while a door is open.**
```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };   // to clock; Ticks go to whoever started it
StopTimer:  { id };

TimedDoor: self: Door: Sender: {
    events_out: match events_in {
        []          => [],
        [..rest, _] => match [{ ..self, events_in: rest }.state, state] {
            [Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
            [Open, Closed] => [StopTimer: { to: clock }],
            _              => [],
        },
    },
};
garage: TimedDoor: { id, events_in: events.at[self] ?? [] };
```
The change of state is the request, so nothing has to be cancelled by hand.

**11. The page.**
```graph
export page: Page: { id, view: div: { body: [counter, panel, viewer, todos] } };
```
```text
App::new()                 → [Patch: { to: browser, changes: [Insert: { at: root, html: "<div>…</div>" }] }]
app.handle(click → panel)  → [Patch: { to: browser, changes: [SetText: { at: …, text: "1" }] }]
app.handle(Load → viewer)  → [Read: { to: files, path: "a.txt" }, Patch: { to: browser, … }]
```

**12. An alarm when the room gets too hot.**
```graph
TooHot: { id }; Cooled: { id };
pager: Entity: { id };

hot_alert: When: { condition: room.value > 30,  send: TooHot: { to: pager } };
cooled:    When: { condition: room.value <= 30, send: Cooled: { to: pager } };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
door_log:  Watch: { value: front_door.state, on_change: DoorMoved: { to: "doorlog" } };
```
`room.value > 30` is a plain value and knows nothing about sending; `When` watches it, as
`onclick` asks the browser to watch a button: the program never says *when*.

**Choosing where per event.** Each event says its own `to`, so a `match` can route, and
forwarding is a copy with a new `to`:

```graph
router: self: Sender: {
    events_in:  events.at[self] ?? [],
    events_out: match events_in {
        [.._, a: Alarm]   => [{ ..a, to: pager }],
        [.._, r: Reading] => [{ ..r, to: r.room }],
        [.._, e]          => [{ ..e, to: "log" }],
        []                => [],
    },
};
```

## 8. Your four requirements

**1. Symmetric.** `events_in` ↔ `events_out`: what a thing reads, and what the newest of it
sends. Where it comes from is a key you read; where it goes is a `to` you write.

**2. Obvious names.** Everyday words; the pieces that were names for plumbing (`Receiver`,
`Machine`, `Init`, `before`, `listens_to`) are gone.

**3. Nothing unwanted.** No piece hands a struct a field it didn't ask for: hearing is a field
you write, state is a fold you write, and `Sender` adds only `events_out`.

**4. A plain struct is the fold.** A fold is written as a list's `len` is: the same field over
the history one step shorter, with base cases for histories too short to go on.

## 9. Known weaknesses, open questions, and work

### Weakness: equal values are one value

Two senders equal in every field are the same value, so they send once. Writing `{ id }` on each
makes them two things.

### Open

- **Order and loss.** The host must carry out the events it is handed in order and drop none, or
  the page drifts from `view`; `Connected` lets a page be rebuilt, but other effects (a file
  written twice) need the host to promise order.
- **Events nobody takes.** An event sent to a key nobody reads (a `Toggle` for a deleted row) is
  filed and never read. Proposal: send it out as `Unhandled: { event }` for the host to log.
- **Repetition.** `events_in: events.at[self] ?? []` on each instance, and `{ ..self, events_in:
  rest }` in each arm that keeps state, are written out. If real programs show them as noise, a
  one-line library name can come back for either; start without.

### Work this design implies

The build so far has the earlier pieces: `Receiver`, `Machine` with `on`/`Init`/`before`, and a
`Watch` mechanism. To move to this page:

- **`events` as a map keyed by addresses**: a thing a key by its id, a channel by its text (today
  a map's keys must be texts or whole numbers); `InLogOrder`.
- **List patterns from the end on a list that grows** (`[..rest, p]`, `[.._, a, b]`), and
  recognising the recursion as a fold (the generator already recognises `before` by meaning).
- **`RunDone`**, and `Watch`/`When` as library code over it.
- Moving the library, runtime, generator, examples and book from the earlier pieces to these.
- **Indexing** (built): `xs[-1]` counts from the end, any index past either end is `None`. A
  computed index reaching `-1` counts from the end too, so a list reading its earlier member
  with `xs[i - 1]` writes its first member separately (`[start, ..[… for …]]`).
