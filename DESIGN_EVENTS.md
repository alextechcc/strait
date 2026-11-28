# Events In, Events Out: the design to build

Approved by the designer, 2026-11-27 (rewritten the same day: inputs as un-narrowed event lists, topics, emitting declared by pieces, Series with history, newest first, the keep policy). The published page is "Events In, Events Out" (claude.ai artifact V8XEHFLddER6pG7Bh9LLAf); this file is its source. Where this file and the book or the build differ, this file is the newer decision.

Renamed by the designer, 2026-11-27/28: `On` is `EventMapping` (`each`, `event`, `send`), `Series` is `Recurrence`, and `When` and `Watch` are one piece, `EventOnChange` (`value`, `send`, with `old` and `new`). The text below uses the new names; the published page still has the old ones.

  Events In, Events Out
  The whole interface between a newlang app and Rust, and how a program hears, keeps state, and sends. The world is the stateful place; the program describes what should change.
  The design. Rust hands the app one event at a time and gets back the events for the outside world. A thing hears through its input: a list of events nobody narrows, which the runtime fills with what is sent to it. A topic is a list of events made at a statement, read by whoever reads it. State is a Recurrence: give it its steps, write the match, and history[1] is the value one step ago. Nobody writes what they emit: pieces say when an event is emitted (onclick, EventMapping, EventOnChange), and libraries build more. There is no global log.
  Decided on 2026-11-27: inputs are un-narrowed event lists; topics are lists made at a statement; emitting is declared by pieces built on EventMapping; state is a Recurrence whose match is the recursion, base cases as patterns ([], [e, ..], [b, a, ..]); histories count back from now; rows are keyed by an event's place; the name after .. keeps its outer meaning; a step sees the program just after the event before its own; the page sends a command per part.
  Status: the evaluator's library and runtime run this page (2026-11-27, branch nd-runtime; choices made there: OPEN_QUESTIONS 102); the examples and the book are written on it (branch ev2-examples); the generator and the hosts still run the earlier pieces (a global log, Receiver, Sender, Machine with on/Init/before, a Watch mechanism). Section 9 lists what is left.

## 1. The shape

Rust creates the app once (`App::new()`), then hands it one event at a time
(`app.handle(e)`); each call returns the events addressed to the outside world. Everything that
happens is an event: a click, a file's contents coming back, a timer's tick, launch itself.

| What | How it is written |
| --- | --- |
| hearing | a list of events nobody narrows is an **input**: the thing's own events, newest first |
| a channel | a **topic**: a list of events made at a statement, read by whoever reads it |
| state | `Recurrence`: give it its `steps`, write the match; `history[1]` is the value one step ago |
| emitting | **pieces that say when an event is emitted**: `onclick`, `EventMapping`, `EventOnChange`, and any piece a library builds on them |
| the page | `view`; each part that can change asks for its own command |

Nobody writes a list of what they emit, and there is no global log. A thing has its inputs, the
values it works out from them, and pieces that say when to emit what. The runtime puts each
event into the input it is sent to, and after each run lets the pieces that look at values look.

## 2. The library (`events.graph`)

```graph
// ---- what travels, and where
/// Anything that happens: a value carrying the id of its kind (`Read: { id, path }`).
/// Sent, it says where it goes: `Read: { to: files, path: "a.txt" }`. Arriving, it is given
/// its `place` in the whole run, which never changes.
Event: { id: Id };
/// One particular thing.
Entity: { id: Id };
/// Where an event goes: a thing (into its input), or a topic.
Address: Entity | [Event; _];

// ---- the one piece that emits
/// For each event the list `each` gains, sends `send` (`None`: nothing), worked out with
/// `event`, the newest (`each[0]`: `None` before any event, so a `send` that reads the
/// event's fields matches on it). The event goes where its `to` says; with no `to`, to the
/// nearest thing around the piece that has an id. A reply goes back to whoever sent the
/// request.
EventMapping: { each: [Event; _], event: each[0], send: Event | None };

// ---- rates on `EventMapping` (designer, 2026-11-28): each written only when wanted
//   quiet: 300        once `each` has been quiet that many ms; `event` the newest
//   at_most: 50       at most one each that many ms, by the events' own `time_ms`
//   in_groups_of: 10  once each that many events; `events` the group, newest first
// `heard` is the list it answers: `each`, or what the rate leaves of it, by these pieces:
Debounce: { id: id[0], list, ms, ticks: [Event; _],          // its input: the clock's Ticks
            wake: EventMapping: { each: list, send: After: { to: clock, ms: ^ms } },
            settled: [(newest_before: { list, place: t.place }).event for t in ticks] };
Throttle: { list, ms, fold: Recurrence: { id: id[0], steps: list, passes, last }, // last: Int64 | None
            passed: [h.steps[0] for h: { passes: true } in fold.history] };
Batch:    { list, size, groups: [list[r + k * size .. r + (k + 1) * size] for k in …] }; // r = list.len % size

// ---- state: a value defined step by step, and its history
/// A value over `steps` (newest first), defined from its earlier steps, with a base case for
/// each pattern too short to go on. `history` is this value after each step, newest first:
/// `history[0]` is this value, `history[1]` the value one step ago, `history[-1]` the value
/// before any step.
Recurrence: s: { steps: List, history: [{ ..s, steps: ^steps[k..] } for k in 0..steps.len + 1] };

// ---- looking at values: built on `EventMapping` and `Recurrence`
/// The runtime adds one `RunDone` here at the end of each run.
runs: [RunDone; _];
RunDone: { id };
/// Sends `send` each time `value` changes from something in `was` into something in
/// `becomes`, looking at the end of each run: `old` is what it was at the end of the run
/// before (`None` before any run), `new` what it is. Left out, `was` and `becomes` are their
/// whole sets: every change sends.
EventOnChange: {
    value:   _,
    was:     _,
    becomes: _,
    send:    Event | None,
    seen:    Recurrence: { id: id[0], steps: runs, now: match steps { [] => None, _ => value } },
    old:     seen.history[1].now,
    new:     value,
    fire:    EventMapping: { each: runs, send: match [(same: { a: old, b: new }).value, old is was, new is becomes] {
        [false, true, true] => ^send,
        _                   => None,
    } },
};
```

```graph
// ---- the outside world (io.graph, html.graph): things that live outside the program
files:   Entity: { id };    // Read, Write
clock:   Entity: { id };    // StartTimer, StopTimer, After; Ticks go back to whoever asked
Tick:    { id };
After:   { id, ms: Int64 }; // one Tick, ms from now; a new After from the same sender replaces it
browser: Entity: { id };    // Patch: the page's commands
/// The runtime adds one `Start` here when the app is made.
start: [Start; _];
Start: { id };
```

## 3. Names, and why

| Name | Why |
| --- | --- |
| `Event` | What everyone calls a thing that happened. Sent, it carries its `to`. |
| `id`, `Id` | One concept for "unique": `id` is unique to where it is written, `Id` is every id. |
| `Entity` | One particular thing. It adds identity and nothing else. |
| input | A list of events nobody narrows: a field nobody narrows is its set, and the runtime narrows such a list to the events sent to it. |
| topic | A list of events made at a statement: `notices: [Notice; _]`. |
| `EventMapping` | "For each event `each` gains, send this, worked out with `event`." The one piece that emits. (First `On`, then `EventMapper` and `EventMap`: renamed by the designer, 2026-11-27/28.) |
| `EventOnChange` | What it does: send as a value changes, with `old` and `new`. Library code over `EventMapping` and `Recurrence`; it replaces `When` and `Watch` (designer, 2026-11-27). |
| `Recurrence`, `steps`, `history` | A value defined step by step from its earlier steps (first `Recurrence`), and the value after each, newest first. |
| `place` | Where an event is in the whole run: given as it arrives, never changes. |
| `runs`, `start` | The two topics the runtime itself adds to. |

Gone, and why: the global `events` map, `Receiver`, `listens_to`, `Sender`, `events_out`,
`emitted` (nobody writes what they emit; pieces say when), `Machine`, `Init`, `before`, `on`,
`states` (a `Recurrence` and its `history`).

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
- **In a `for`, you give the key.** A bare `id` inside a `for` would be one id for every member,
  so it does not build. Write `id[k]` with a key that stays with the member; an event's `place`
  is a good one.
- **An id is a path** from a statement through fields and keys: `front_door`, `todos → rows → 7`.
  It is also the address of the thing's input. You never write a path out.
- **A copy keeps its ids**: `front_door.history[1]` is the front door, one step ago.
- **Address a thing by writing it**: `to: counter`, `Toggle: { to: todos.rows.at[7] }`. A thing
  never writes its own address: an event with no `to` goes to the nearest thing around the piece
  that emits it, and a reply goes back to whoever sent the request.
- **Identity is not value equality.** The front door before and after a `Push` are not `==`, but
  they are the same thing. Only the library compares ids.
- **Identity is where a thing is made.** A row built in another list has another path, so another
  id and an empty history. Make each thing in one place and choose what to show by filtering.

## 5. State: a `Recurrence` and its history

A value that follows from its own earlier value is a fold over the steps it reads. Give the thing
`Recurrence`, say which `steps` it reads (or leave them as its input), and write the match: a base
case for each history too short to go on, and a case that takes the newest step off the front and
reads the value one step ago, `history[1]`.

```graph
Door: Recurrence: {
    steps: [Event; _],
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
front_door: Door: { id };          // `steps` is the front door's input

check: (Door: { steps: [Lock, Push, Push] }).state;    // newest first
check: Locked;
```

```graph
front_door.state         // now: the thing itself is the current value
front_door.history[1]    // the door one step ago
front_door.history[-1]   // before any step
```

It reads as Haskell's `door (e : older) = step (door older) e`, with `[e, ..]` for `e :: _` and
`history[1]` for the result over the older steps.

- **Base cases are patterns on `steps`**, so histories too short to go on each say what they are.
  There is no `Init`: `[]` is the start.
  ```graph
  Trend: Recurrence: { trend: match steps {
      [b, a, ..] => history[1].trend * 0.8 + (b.value - a.value) * 0.2,
      _          => 0,                                    // fewer than two readings
  } };
  ```
- **`steps` and `history` both count back from now.** Lists shown in the order things came use
  `.reversed`.
- **The deepest pattern, and the deepest `history` read, say how much is kept**: `[b, a, ..]`
  keeps one earlier step, `history[1]` one earlier value.
- **The compiler recognises a `Recurrence` as a fold** and keeps one earlier value per `history[1]`,
  never working the recursion out again.
- **A kind folds over whatever series it is given**: its input, a topic, a filtered list, a list
  written by hand in a test, payments read from a file.
- A count is not a `Recurrence`: it is `steps.len`.

**What is kept** (decided). Every input grows forever in meaning; what is stored is only what can
still matter, decided by a policy written like the prelude and the optimizer passes, in the
language:

| A reader of a growing list | Keeps |
| --- | --- |
| `steps.len` | a count |
| `[e, ..]`, `[b, a, ..]` | the newest event, the newest two |
| `history[1]`, `history[2]` | one, two earlier values |
| `[t for t: Toggle in steps].len % 2 == 1` | one `bool`, flipped |
| `steps is [.., Delete, ..]` | one `bool`, set once |
| `notices[0..100]` | the newest hundred |
| a value that can no longer change any output (a row whose `deleted` became true, and which is only filtered out) | nothing: it is dropped |
| a walk of the whole list (`[n.text for n in notices]`) | all of it, with a warning |

The warning names the field: `W-KEEPS-ALL: log.lines keeps every notice; read a part
(notices[0..100]) if that is not what you want`. A comment on the line silences a warning when
keeping everything is the point:

```graph
lines: [n.text for n in notices],    // silence: W-KEEPS-ALL
```

## 6. How events move

**Inputs.** A list of events that nothing narrows, on a thing the program makes, is that thing's
input: every event sent to it, newest first, each with its `place`. Rust hands events into
inputs (the generated `App` has one `In` variant per input), and events sent inside the program
go into the input of the thing they are sent to. Nothing subscribes and nothing delivers.

**Topics.** A list of events made at a statement is a topic: events sent to it go in, and any
number of things read it.

```graph
notices: [Notice; _];                              // a topic
log:     { lines: [f"{n}" for n in notices] };     // one reader of it
kitchen: [Reading; _];                             // Rust hands the kitchen sensor's readings in here
room:    ExpFilter: { steps: kitchen, smoothing: 0.2, initial: 20 };
```

**Emitting is declared.** Nobody writes a list of what a thing emits. A thing holds pieces that
say *when* an event is emitted, as a button says `onclick: Increment`:

| Piece | Emits | Where it lives |
| --- | --- | --- |
| `onclick: E` (and every handler in a view) | `E`, when the user clicks | `html.graph`; the browser reports it |
| `EventMapping: { each, send }` | `send`, for each event `each` gains, worked out with `event` | the library: the one primitive |
| `EventOnChange: { value, send }` | `send`, each time `value` changes, worked out with `old` and `new` | the library, on `EventMapping` over `runs` |

A library makes more pieces the same way, out of these. Nothing collects them: as a click counts
because its button is in the page, a piece counts because it is reachable from the program's
statements, and the compiler lists where each sits (`garage → start_timer`) when compiling.

**A run** is one handed-in event and everything it causes:

1. The handed-in event goes into its input, with its `place`.
2. Each `EventMapping` whose `each` gained it emits its `send`, if any: into the input or topic its `to`
   says, after the event that caused it. Pieces are taken in the order they are first reached
   (statements in written order, depth first); each event emitted is handled the same way in
   turn, so all answers to one event come before any answer to those answers.
3. At the end, the runtime adds `RunDone` to `runs`, which is how `EventOnChange`s look;
   what they emit starts a new run, which ends with another `RunDone`.
4. What is sent to the outside world's things is what `app.handle(e)` returns; the host sends its
   answers back to whoever sent the request.
5. Events that keep causing events past the host's limit for one handed-in event stop the run,
   and `handle` returns a Rust error naming the event that started it.

**What a step sees** (decided): the program as it was just after the event before its own. A step
may read anything. Nothing extra is stored: the generated Rust updates each value in place.

**When things happen: three rules.**
1. Only the runtime decides when: it hands events in.
2. An `EventMapping` answers each new event in its `each`, once.
3. What should hold for a while is declared as a value and looked at after each run
   (`EventOnChange`).

**The page: each part asks for its own command** (decided). The page's meaning is the page after a
handed-in event compared with the page before. `html.graph` puts an `EventOnChange` on each part of a view
that can change, and each asks for exactly the command it needs:

| A part of the view | On a change it sends `browser` |
| --- | --- |
| a text that reads `count` | `SetText: { at, text }` |
| an attribute (`checked: done`) | `SetAttribute: { at, name, value }` |
| a keyed list of rows (an `OrderedMap`) | `Insert` per added key, the row's `on_removed` per removed key, `Move` per moved key |

The first page goes out on `Start` as one `Insert`. A hook is written only for something other
than the usual:

```graph
li: { key: k, body: [title] }                                     // leaves with Remove
li: { key: k, on_removed: FadeOut: { ms: 200 }, body: [title] }   // leaves with FadeOut
```

The commands are the page's interface with the host; a leaving (fading) element counts as already
gone, so a quick re-add of the same key does not collide with it.

## 7. The twelve cases

**1. A click counter.**
```graph
Counter: { steps: [OnClick | Increment; _], count: steps.len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
```
The click has no `to`, so it goes to the nearest thing around the button: the counter. (`Increment` is case 2's event.)

**2. A button that counts on another counter.**
```graph
Increment: { id };
panel: { view: button: { onclick: Increment: { to: counter }, body: "+1" } };
```
The handler says where its event goes; there is no panel logic to write.

**3. A log of a topic.**
```graph
Notice: { id, text: Str };
notices: [Notice; _];
log: { lines: [n.text for n in notices[0..100]] };     // the newest hundred
```
Newest first makes "the newest hundred" a slice from the front, and the compiler keeps a hundred.

**4. A door, several doors.**
```graph
Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: Recurrence: {
    steps: [Event; _],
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
front_door: Door: { id };
back_door:  Door: { id };

check: (Door: { steps: [Lock, Push, Push] }).state;
check: Locked;
```
The kind holds the logic; each door's `steps` is its own input. `[s, _] => s` is real logic: a
`Push` while locked changes nothing.

**5. An exponential filter.**
```graph
Reading: { id, value: Number | F64 };      // an exact reading or Rust's f64
ExpFilter: Recurrence: {
    smoothing: Rational: >= 0: <= 1,
    initial:   Number | F64,
    value: match steps {
        []      => initial,
        [r, ..] => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
room:    ExpFilter: { steps: kitchen, smoothing: 0.2, initial: 20 };

check: (ExpFilter: { smoothing: 0.2, initial: 0, steps: [Reading: { value: 1 }, Reading: { value: 1 }] }).value;
check: 0.96;
```

**6. A form with three independent fields.**
```graph
Typed: { id, text: Str };
Field: { steps: [Typed; _], text: match steps { [t, ..] => t.text, [] => "" }, view: input: { oninput: Typed, value: text } };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```

**7. A file viewer.**
```graph
Load:          { id, path: Str };
Read:          { id, path: Str };                     // to files
ReadCompleted: { id, request: Read, contents: Str };  // back, to whoever sent the Read
ReadFailed:    { id, request: Read, error: Str };

Viewer: {
    steps: [Event; _],
    read:  EventMapping: { each: steps, send: match event { l: Load => Read: { to: files, path: l.path }, _ => None } },
    view:  pre: { body: match steps {
        [l: Load, ..]          => f"loading {l.path}",
        [r: ReadCompleted, ..] => r.contents,
        [f: ReadFailed, ..]    => f"could not read: {f.error}",
        _                      => "",
    } },
};
viewer: Viewer: { id };
```
`read` says when a `Read` goes out: on each `Load`. The reply comes back into the viewer's input.
Waiting is a state: the newest event is a `Load`.

**8. A todo list, rows with their own identity.**
```graph
Add: { id, title: Str };  // to the list
Toggle: { id };           // to a row
Delete: { id };           // to a row (not `Remove`: that is the page's command)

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
```
Each row is keyed by its `Add`'s `place`, which never changes; each row's `steps` is its own
input, so a click on a row's box reaches that row. A deleted row can never show again
(`deleted`, once true, stays true, and the view filters it out), so the compiler drops it: a todo
list running for months keeps only its live rows.

**9. An HTTP endpoint.**
```graph
Request: { id, conn: Entity, method: Str, path: Str };   // conn is the client
Reply:   { id, status: Int32, body: Str };               // to the client

http:  [Request; _];
hello: EventMapping: { each: http, send: match event {
    r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
    _          => None,
} };
```

**10. A timer that runs only while a door is open.**
```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };   // to clock; Ticks go to whoever started it
StopTimer:  { id };

TimedDoor: Door: {
    start_timer: EventOnChange: { value: state, send: match new { Open   => StartTimer: { to: clock, every_ms: 1000 }, _ => None } },
    stop_timer:  EventOnChange: { value: state, send: match new { Closed => StopTimer: { to: clock }, _ => None } },
};
garage: TimedDoor: { id };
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

hot_alert: EventOnChange: { value: room.value > 30, send: match new { true  => TooHot: { to: pager }, _ => None } };
cooled:    EventOnChange: { value: room.value > 30, send: match new { false => Cooled: { to: pager }, _ => None } };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
door_log:  EventOnChange: { value: front_door.state, send: DoorMoved: { to: notices, old, new } };
notices:   [DoorMoved; _];                          // this program's topic holds door moves
log:       { moves: notices[0..100] };
```
`room.value > 30` is a plain value and knows nothing about sending; `EventOnChange` watches it, as
`onclick` asks the browser to watch a button: the program never says *when*.

**Choosing where per event.** An `EventMapping` can route by matching, and forwarding is a copy with a new
`to`:

```graph
incoming: [Event; _];
route: EventMapping: { each: incoming, send: match event {
    None       => None,
    a: Alarm   => { ..a, to: pager },
    r: Reading => { ..r, to: r.room },
    e          => { ..e, to: notices },
} };
```

## 8. Your four requirements

**1. Symmetric.** In is a list you read; out is a piece that says when. `steps` ↔ `history`: what
goes in and the value after each, both newest first.

**2. Obvious names.** Everyday words; the names that were plumbing (`Receiver`, `Sender`,
`emitted`, `Machine`, `Init`, `before`, `listens_to`) are gone.

**3. Nothing unwanted.** A thing has only what it writes: its input, its values, its pieces. Only a
`Recurrence` has a `history`.

**4. A plain struct is the fold.** A `Recurrence` is written as a list's `len` is: the value over the
steps, from the value one step back, with base cases for histories too short to go on.

## 9. Known weaknesses, open questions, and work

### Weakness: equal values are one value

Two pieces equal in every field are the same value, so they emit once. Writing `{ id }` on the
thing around each makes them two.

### Open

- **A thing with two inputs** (decided while building, OPEN_QUESTIONS 102.1): address the list
  itself, `to: door.pushes`; `to: door` with two inputs is the error `E-EVENTS-TWO-INPUTS`.
- **Order and loss.** The host must carry out the events it is handed in order and drop none.
- **Events nobody takes.** An event sent to a thing with no input, or a row that left, is
  dropped. Proposal: send it out as `Unhandled: { event }` for the host to log.
- **Silencing by comment** (built: book, When a program does not build, "Silencing a
  warning"). `// silence: W-…` is the first comment that means something to the compiler; it
  applies to the line it ends.
- **`EventOnChange`'s `was` and `becomes`** (OPEN_QUESTIONS 121, built 2026-11-28). The
  designer's piece has two sets, `was` and `becomes`, leaving them out meaning any change: a
  field nobody narrows is its whole set (question 95, decided), so `old is was` is `true` when
  `was` is left out. `too_hot: EventOnChange: { value: hot, becomes: true, send: TooHot }`.
- **Printing a `Recurrence`.** A walk of a thing's fields meets `history`; printing should show it
  only when asked.

### Rates (built 2026-11-28, branch `ev2-rate`)

`quiet`, `at_most` and `in_groups_of` on `EventMapping`, as the library pieces `Debounce`,
`Throttle` and `Batch` (above; book, "Sending: EventMapping", "Rates"). Choices:

- **An event's time is its field `time_ms`** (milliseconds), one name for every kind: the
  browser fills it from the DOM event's `timeStamp` when the handler's kind has a `time_ms`
  nothing gave (as it fills `value`); the program's own kinds write it. A kind with no
  `time_ms` cannot be throttled: reading it is `E-NO-FIELD`. The clock's `Tick` carries none.
- **`After` replaces**: a host keeps one `After` per sender (`cargo graph run`, the web
  page; `:tick` in the terminal answers each once), and never hands in a `Tick` for an
  `After` replaced or answered. So a `Tick` in a `Debounce`'s input answers the newest
  event's `After`, and settles the newest member of `list` before it.
- **Groups newest first**, each group newest first; only whole groups (the newest
  `list.len % size` wait). `events` is `[]` before the first group, so a `send` that takes
  it apart matches (as for `event`, OPEN_QUESTIONS 122).
- **One rate a piece**: two written fit no arm of the library's `rate` (an error); a list
  shaped twice goes through the pieces themselves.
- **In Rust**: the newest event waiting (`Option<E>`), an `Out::After` per event and the
  `Tick` an `In` variant named for the mapping (`In::Search`); the time of the newest that
  passed (`Option<i64>`); a fixed buffer `[E; N]` and a `usize` (target
  `graph-codegen/tests/targets/events/search.rs`).

### Work this design implies

The build so far has the earlier pieces: a global events log, `Receiver`, `Sender` with
`events_out`, `Machine` with `on`/`Init`/`before`, a watch mechanism. To move to this page:

- **Inputs**: an un-narrowed event list on a thing (or a topic statement) is an input; the
  generated `App` gets one `In` variant per input; events sent inside go into the input they name;
  each arriving event gets its `place`.
- **`EventMapping`** (first `On`) as the one emitting piece; `EventOnChange` (first `When` and
  `Watch`) written on it over `runs`; the runtime's
  `RunDone` and `Start`; the compiler listing where each piece sits.
- **`Recurrence`** in the library and recognised as a fold.
- **The keep policy** (what each reader keeps, dropping what can no longer matter) written like
  the optimizer passes, used by the runtime and the generator alike; `W-KEEPS-ALL`; `// silence:`.
- **A bare `..` in a list pattern** (built: `[e, ..]`, `[.., Delete, ..]`), with a lint for
  `[e..]` (`W-RANGE-MEMBER`).
- Moving the library, runtime, generator, hosts, examples and book from the earlier pieces.
- **Indexing** (built): `xs[-1]` counts from the end, any index past either end is `None`.
