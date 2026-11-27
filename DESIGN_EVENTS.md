# Events In, Events Out: the design to build

Approved by the designer, 2026-11-27 (rewritten the same day: hearing by indexing, Series with history, newest first). The published page is "Events In, Events Out" (claude.ai artifact V8XEHFLddER6pG7Bh9LLAf); this file is its source. Where this file and the book or the build differ, this file is the newer decision.

  Events In, Events Out
  The whole interface between a newlang app and Rust, and how a program hears, keeps state, and sends. The world is the stateful place; the program describes what should change.
  The design. Rust hands the app one event at a time and gets back the events for the outside world. Inside, every event is filed under its address, newest first: a thing hears by reading a key (events.at[self], events.at["all"]), keeps state with Series (give it its steps, write the match; history[1] is the value one step ago), and sends with Sender. Watch and When are library code over the runtime's one event of its own, RunDone. The page is watched part by part, each part sending its own command.
  Decided on 2026-11-27: hearing is indexing (no Receiver); state is a Series whose match is the recursion, with base cases as patterns ([], [e, ..], [b, a, ..]; no Machine, no Init); histories count back from now (steps[0] the newest, history[1] one ago); rows are keyed by an event's place; in { ..x, … } the name after .. keeps its outer meaning; what a step sees is the program just after the event before its own; the page sends a command per part.
  Status: the evaluator, the generator, the hosts and the book run the earlier pieces (Receiver, Machine with on/Init/before, a Watch mechanism). Moving them to this page is the next build; section 9 lists what it needs.

## 1. The shape

Rust creates the app once (`App::new()`), then hands it one event at a time
(`app.handle(e)`); each call returns the events addressed to the outside world. Rust never
reads the program's fields. Everything that happens is an event: a click, a file's contents
coming back, a timer's tick, launch itself (`Start`).

| What | How it is written |
| --- | --- |
| hearing | indexing: `events.at[self]` (your own mail), `events.at["all"]` (a channel), newest first |
| state | `Series`: give it its `steps`, write the match; `history[1]` is the value one step ago |
| sending | `Sender`: `events_out`, what the newest of its `steps` sends |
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
/// Every event sent so far, filed under its address, newest first. Filing gives each event
/// its `place` in the whole log (which never changes) and `from`, who sent it (`None` for
/// what the host hands in). A thing is a key by its identity (its id), a channel by its text.
events: OrderedMap: { … };      // Address → [Event: { place: Nat, from: Id | None }; _]
/// Several of those lists merged into one, newest first, by `place`.
InLogOrder: { lists: [[Event: { place: Nat }; _]; _], events: … };

// ---- state: a value over a series, and its history
/// A value over `steps` (newest first). `history` is this value after each step, newest
/// first: `history[0]` is this value, `history[1]` the value one step ago, `history[-1]`
/// the value before any step.
Series: s: { steps: List, history: [s, ..(match steps { [] => [], [_, ..rest] => { ..s, steps: rest }.history })] };

// ---- sending
/// Sends `events_out`, what the newest of `steps` causes, each time `steps` gains a member.
/// Each event goes where its `to` says, after the event that caused it; one with no `to`
/// goes back to the sender itself. A reply to a request goes back to whoever sent the
/// request (`from`), so no event carries its sender's address.
Sender: { steps: [Event; _], events_out: [Event: { to: Address }; _] };

// ---- reacting to a value: written on top of the above
/// Sent by the runtime to the channel "runs" at the end of each run.
RunDone: { id };
/// Sends `on_change: { old, new }` each time `value` differs from what it was at the end of
/// the run before (the first time, `old` is `None`).
Watch: Series: Sender: {
    value:      _,
    on_change:  Event: { to: Address },
    steps:      events.at["runs"] ?? [],
    events_out: match steps {
        []      => [],
        [_]     => [{ ..on_change, old: None, new: value }],
        [_, ..] => match history[1].value == value {
            true  => [],
            false => [{ ..on_change, old: history[1].value, new: value }],
        },
    },
};
/// Sends `send` each time `condition` becomes true.
When: Series: Sender: {
    condition:  Bool,
    send:       Event: { to: Address },
    steps:      events.at["runs"] ?? [],
    events_out: match steps {
        []      => [],
        [_]     => match condition { true => [send], false => [] },
        [_, ..] => match [history[1].condition, condition] { [false, true] => [send], _ => [] },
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
| `events` | The log, filed by address, newest first. Hearing is reading a key. |
| `place`, `from` | Where an event is in the whole log, and who sent it: given by filing. |
| `self` | The value being defined: the book's "naming the value" (`Room: r: { … }`). |
| `Series` | A value over a series of steps, any series, not only events. |
| `steps` | What a `Series` or `Sender` steps on, newest first. |
| `history` | The value after each step, newest first: `history[0]` now, `history[1]` one step ago. |
| `Sender`, `events_out` | What it does. Kept as a declaration because collecting every field called `events_out` would be a rule about spelling. |
| `Watch`, `When` | What they do. Library code, not a mechanism. |
| `RunDone` | The one event the runtime makes: the end of a run. |

Gone, and why: `Receiver` and `listens_to` (hearing is indexing), `Machine`, `Init`, `event`,
`before`, `on`, `states` (a `Series` and its `history`), `Message` (an event carries its `to`).

## 4. Identity

One concept: **`id` is a value unique to where it is written**, `Id` is every id in the
program, and `{ id }` is short for `{ id: id }`.

```graph
OnClick: { id, x: Int32 };      // on a definition: one id, shared by every OnClick: a kind
front_door: Door: { id };       // on an instance: its own id: one thing
rows: [Row: { id: id[a.place], title: a.title } for a in adds];   // in a for: one per key you give
```

- **Kinds and things are the same idea**, written in different places. A kind with no other
  fields is still a struct (`Increment: { id }`), so it can be sent.
- **In a `for`, you give the key.** A bare `id` inside a `for` would be one id for every
  member, so it does not build. Write `id[k]` with a key that stays with the member (React's
  `key`, Elm's `Html.Keyed`). An event's `place` is a good key: it never changes. Two members
  with the same key are one thing.
- **An id is a path** from a statement through fields and keys: `front_door`,
  `todos → rows → 7`. Two lists made by one definition have different rows. You never write a
  path out.
- **A copy keeps its ids.** Copying moves no place: `front_door.history[1]` is the front door,
  one step ago.
- **Address a thing by writing it**: `to: counter`, `Toggle: { to: todos.rows.at[7] }`.
- **Read your own mail by indexing with `self`**: `events.at[self]`. A thing never writes its
  own address into an event: an event with no `to` goes back to its sender, and a reply goes
  back to `from`.
- **Identity is not value equality.** `==` compares values: the front door before and after a
  `Push` are not `==`, but they are the same thing (the same id). Only the library compares
  ids.
- **Identity is where a thing is made.** A row built in another list has another path, so
  another id and an empty history. Make each thing in one place and choose what to show by
  filtering, as React remounts a component that moves to another parent.

## 5. State: a `Series` and its history

A value that follows from its own earlier value is a fold over the steps it reads. Give the
thing `Series`, say which `steps` it reads, and write the match: a base case for each history
too short to go on, and a case that takes the newest step off the front and reads the value
one step ago, `history[1]`.

```graph
Door: Series: {
    state: match steps {
        []      => Closed,
        [e, ..] => match [history[1].state, e] {
            [Closed, Push]   => Open,
            [Open,   Push]   => Closed,
            [Closed, Lock]   => Locked,
            [Locked, Unlock] => Closed,
            [s, _]           => s,
        },
    },
};
front_door: Door: { id, steps: events.at[self] ?? [] };

check: (Door: { steps: [Lock, Push, Push] }).state;    // newest first
check: Locked;
```

```graph
front_door.state         // now: the thing itself is the current value
front_door.history[1]    // the door one step ago
front_door.history[-1]   // before any step
```

It reads as Haskell's `door (e : older) = step (door older) e` and OCaml's `| e :: older ->`,
with `[e, ..]` for `e :: _` and `history[1]` for the recursive result over the older steps.

- **Base cases are patterns on `steps`**, so several histories too short to go on can each say
  what they are. There is no `Init`: `[]` is the start.
  ```graph
  Trend: Series: { trend: match steps {
      [b, a, ..] => history[1].trend * 0.8 + (b.value - a.value) * 0.2,
      _          => 0,                                    // fewer than two readings
  } };
  ```
- **`steps` and `history` both count back from now**: `steps[0]` is the newest step,
  `history[1]` the value one step ago. Lists shown in the order things came use `.reversed`.
- **The deepest pattern, and the deepest `history` read, say how much is kept.** `[b, a, ..]`
  keeps one earlier step; `history[1]` keeps one earlier value; reading `history` whole keeps
  all of it. "Keep only what readers need" can be read off the code.
- **The compiler recognises a `Series` as a fold**: `history[1]` read in the step means keep
  one earlier value and step it, never working the recursion out again.
- **A kind folds over whatever series it is given.** An instance says where its steps come
  from (`events.at[self]`, a channel, a filtered list); a test gives a list by hand; a
  `Series` of payments read from a file is the same shape.
- A count is not a `Series` at all: it is `steps.len`.

## 6. How events move

**Hearing is indexing.** Every event is filed under its `to`, newest first. A thing reads the
keys it wants: its own mail (`events.at[self]`), a channel (`events.at["all"]`), another
thing's address. A thing reading two keys merges them with `InLogOrder`. Nothing subscribes and
nothing delivers; the compiler knows which readers read which key, so an event sent to `k`
only steps the readers of `k`.

**A run** is one handed-in event and everything it causes:

1. The handed-in event is filed under its address.
2. Each `Sender` whose `steps` gained that event sends its `events_out`: each event is filed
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
2. A sender answers the newest of its steps, once per step.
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
li: { key: k, body: [title] }                                     // leaves with Remove
li: { key: k, on_removed: FadeOut: { ms: 200 }, body: [title] }   // leaves with FadeOut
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
    steps:      events.at[self] ?? [],
    events_out: match steps { [_: OnClick, ..] => [Increment: { to: target }], _ => [] },
    view:       button: { onclick: OnClick, body: "+1" },
};
panel: Panel: { id, target: counter };
```

**3. A log that hears a channel and one panel.**
```graph
log: { lines: [f"{e}" for e in (InLogOrder: { lists: [events.at["all"] ?? [], events.at[panel] ?? []] }).events] };
```
It reads two keys: what is sent to `"all"` and to the panel (the panel's clicks, not the
`Increment`s the panel sends on), newest first. It has no id, so nothing can send to it.

**4. A door, several doors.**
```graph
Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: Series: {
    state: match steps {
        []      => Closed,
        [e, ..] => match [history[1].state, e] {
            [Closed, Push]   => Open,
            [Open,   Push]   => Closed,
            [Closed, Lock]   => Locked,
            [Locked, Unlock] => Closed,
            [s, _]           => s,
        },
    },
};
front_door: Door: { id, steps: events.at[self] ?? [] };
back_door:  Door: { id, steps: events.at[self] ?? [] };

check: (Door: { steps: [Lock, Push, Push] }).state;
check: Locked;
```
The kind holds the logic; each door reads its own mail. `[s, _] => s` is real logic: a `Push`
while locked changes nothing.

**5. An exponential filter.**
```graph
Reading: { id, value: Numeric };
ExpFilter: Series: {
    smoothing: Numeric,
    initial:   Numeric,
    value: match steps {
        []      => initial,
        [r, ..] => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
room: ExpFilter: { steps: [r for r: Reading in events.at[kitchen_sensor] ?? []], smoothing: 0.2, initial: 20 };

check: (ExpFilter: { smoothing: 0.2, initial: 0, steps: [Reading: { value: 1 }, Reading: { value: 1 }] }).value;
check: 0.96;
```

**6. A form with three independent fields.**
```graph
Typed: { id, text: Str };
Field: self: {
    text: match events.at[self] ?? [] { [t: Typed, ..] => t.text, _ => "" },
    view: input: { oninput: Typed, value: text },
};
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```
None is a `Series`: each field is its newest `Typed`.

**7. A file viewer.**
```graph
Load:          { id, path: Str };
Read:          { id, path: Str };                     // to files
ReadCompleted: { id, request: Read, contents: Str };  // back, to whoever sent the Read
ReadFailed:    { id, request: Read, error: Str };

Viewer: self: Sender: {
    steps:      events.at[self] ?? [],
    events_out: match steps { [l: Load, ..] => [Read: { to: files, path: l.path }], _ => [] },
    view: pre: { body: match steps {
        [l: Load, ..]          => f"loading {l.path}",
        [r: ReadCompleted, ..] => r.contents,
        [f: ReadFailed, ..]    => f"could not read: {f.error}",
        _                      => "",
    } },
};
viewer: Viewer: { id };
```
Waiting is a state: the newest event is a `Load`. There are no callbacks or `await`; a test is a
history (`[ReadCompleted: { … }, Load: { path: "a.txt" }]`, newest first).

**8. A todo list, rows with their own identity.**
```graph
Add: { id, title: Str };  // to the list
Toggle: { id };           // to a row
Delete: { id };           // to a row (not `Remove`: that is the page's command)

Row: self: {
    title:   Str,
    mail:    events.at[self] ?? [],
    done:    [t for t: Toggle in mail].len % 2 == 1,
    deleted: mail is [.., Delete, ..],
    view:    li: { body: [input: { type_: "checkbox", checked: done, onclick: Toggle },
                          title, button: { onclick: Delete, body: "×" }] },
};
Todos: self: {
    adds: [a for a: Add in events.at[self] ?? []],
    rows: OrderedMap: { pairs: [[a.place, Row: { id: id[a.place], title: a.title }] for a in adds.reversed] },
    view: ul: { body: keyed_rows: { rows, shown: { deleted: false } } },
};
todos: Todos: { id };
```
Each row is keyed by the `place` of its `Add`, which never changes. `adds.reversed` shows the
rows in the order they were added; `keyed_rows` shows them with their keys, so the page moves
and removes rows by key.

**9. An HTTP endpoint.**
```graph
Request: { id, conn: Entity, method: Str, path: Str };   // on "http"; conn is the client
Reply:   { id, status: Int32, body: Str };               // to the client

hello: Sender: {
    steps:      [r for r: Request in events.at["http"] ?? []],
    events_out: match steps {
        [r, ..] => [Reply: { to: r.conn, status: 200, body: f"hello {r.path}" }],
        []      => [],
    },
};
```

**10. A timer that runs only while a door is open.**
```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };   // to clock; Ticks go to whoever started it
StopTimer:  { id };

TimedDoor: Door: Sender: {
    events_out: match steps {
        []     => [],
        [_, ..] => match [history[1].state, state] {
            [Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
            [Open, Closed] => [StopTimer: { to: clock }],
            _              => [],
        },
    },
};
garage: TimedDoor: { id, steps: events.at[self] ?? [] };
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
    steps:      events.at[self] ?? [],
    events_out: match steps {
        [a: Alarm, ..]   => [{ ..a, to: pager }],
        [r: Reading, ..] => [{ ..r, to: r.room }],
        [e, ..]          => [{ ..e, to: "log" }],
        []               => [],
    },
};
```

## 8. Your four requirements

**1. Symmetric.** `steps` ↔ `events_out`: what a thing steps on, and what the newest step sends.
`steps` ↔ `history`: what goes in, and the value after each, both newest first. Where events
come from is a key you read; where they go is a `to` you write.

**2. Obvious names.** Everyday words; the pieces that were names for plumbing (`Receiver`,
`Machine`, `Init`, `before`, `listens_to`) are gone.

**3. Nothing unwanted.** Hearing is a field you write, `Sender` adds only `events_out`, and only a
`Series` has a `history`.

**4. A plain struct is the fold.** A `Series` is written as a list's `len` is: the value over
the steps, from the value one step back, with base cases for histories too short to go on.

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
- **Printing a `Series`.** A walk of a thing's fields meets `history`, every earlier value;
  printing should show `history` only when asked for.

### Work this design implies

The build so far has the earlier pieces: `Receiver`, `Machine` with `on`/`Init`/`before`, a
`Watch` mechanism, and events oldest first. To move to this page:

- **`events` as a map keyed by addresses, newest first**, a thing a key by its id and a channel
  by its text (today a map's keys must be texts or whole numbers); filing adds `place` and
  `from`; `InLogOrder`.
- **`Series` in the library**, and the compiler and runtime recognising it as a fold (keep one
  earlier value per `history[1]` read; the generator already recognises the earlier value by
  meaning).
- **A bare `..` in a list pattern** (`[e, ..]`, `[.., Delete, ..]`) meaning any rest, with a
  lint for `[e..]` (a range from `e`, one comma away).
- **`RunDone`**, and `Watch`/`When` as library code over it.
- Moving the library, runtime, generator, examples and book from the earlier pieces to these.
- **Indexing** (built): `xs[-1]` counts from the end, any index past either end is `None`.
