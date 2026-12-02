# Events In, Events Out: the design as built

Approved by the designer, 2026-11-27; settled again on 2026-11-28 ("Events In, Events Out", the
page of 2026-11-28: one type for anything that handles events, `EventHandler`, with a plain
list in and a plain list out). This file is the design as built on branch `he-core`; where it
and the book or the build differ, this file is the newer decision.

Decided on 2026-11-28 (designer): `EventHandler` (first `HandleEvents`) is the one type that
handles events; a thing writes `receive` and `send`, the library keeps `received`, `sent`,
`steps` and `history`; rates sit on the handler and apply to `received`; a value is watched
with the library's kind `Changed` in a `receive`; an `id` is identity only, and only a thing
narrowed by `EventHandler` takes events; an event with no `to` goes outside. Removed:
`EventMapping`, `EventOnChange`, `Start`/`start`, `runs`/`RunDone`, and the `Watcher` that
was never built.

Status: the evaluator's library and runtime run this design (`events.graph`, `events.rs`,
`inputs.rs`; tests `graph-compiler/tests/sections/events.rs`, `graph-html/tests/all/`), and
the book's State chapter is written on it. Not yet on it: the generator and its targets
(still the earlier pieces), the Rust interface of section 9 (`In` typed by path, `Outputs`),
`Host` declarations, elements that hear the browser's events through their own `receive`,
and `quiet` on the evaluator. Section 9 lists what is left.

## 1. The shape

Rust creates the app once (`App::new()`, which gives what the program's first look sends),
then hands it one event at a time (`app.handle(e)`); each call returns the events addressed to
the outside world. Everything that happens is an event: a click, a file's contents coming
back, a timer's tick.

| What | How it is written |
| --- | --- |
| hearing | an `EventHandler` writes `receive`, the kinds it hears; `received` is its **input**, every event it heard, newest first |
| a channel | a **topic**: a list of events made at a statement, nobody narrows it, read by whoever reads it |
| state | `history[1]`, the thing one event ago; `Recurrence`, a value step by step over any list |
| sending | `send`: what this step sends (an event, `None`, a list); `sent`, every event sent, newest first |
| watching | `Changed: { of: value }` in `receive`: a step each time the value changed |
| the page | `BrowserPage`: an `EventHandler` that watches each part of its view and sends what changed |

You write `receive` and `send`; you read `received` and `sent`. Both lists only grow at the
front, by construction: nothing can drop or reorder an event. There is no global log.

```graph
Thermostat: EventHandler: {
    receive: None | SetTarget | Reading,
    temp:    match receive { r: Reading => r.celsius,   None => 20, _ => history[1].temp },
    target:  match receive { t: SetTarget => t.celsius, None => 20, _ => history[1].target },
    hot:     temp > 30,
    send:    match [history[1].hot, hot] {
        [false, true] => TooHot: { to: pager },
        [true, false] => Cooled: { to: pager },
        _             => None,
    },
};
hall: Thermostat: { id };
```

## 2. The library (`events.graph`)

```graph
// ---- what travels, and where
/// Anything that happens: a value carrying the id of its kind. Sent, it says where it goes,
/// in its `to`; with no `to`, it goes outside the program, to the host. Arriving, it is
/// given its `place` in the whole run, which never changes.
Event: { id: Id };
/// Where an event goes: a thing (into its `received`), or a list of events itself (a topic).
Address: Entity | [Event; _];

// ---- a thing that handles events
EventHandler: h: {
    received: [Event; _],                       // the input: nobody narrows it
    rates:    [[ms for "quiet": ms in h], [ms for "at_most": ms in h], [n for "in_groups_of": n in h]],
    rate:     match rates {
        [[], [], []]   => None,
        [[ms], [], []] => Debounced: { list: received, ms },
        [[], [ms], []] => Throttled: { list: received, ms },
        [[], [], [n]]  => Batched: { list: received, size: n },
    },
    steps:    match rates {                     // what it steps over
        [[], [], []]  => received,
        [[_], [], []] => rate.settled,
        [[], [_], []] => rate.passed,
        [[], [], [_]] => rate.groups,
    },
    receive:  _,                                // narrowed to `steps[0]` at each step, `None` before any (when written in it)
    sent:     match [x for "send": x in h] {    // `send` is present only when written
        []           => [],
        [many: List] => [..many, ..(history[1].sent ?? [])],
        [None]       => history[1].sent ?? [],
        [one]        => [one, ..(history[1].sent ?? [])],
    },
    history:  [{ ..h, steps: ^steps[k..] } for k in 0..steps.len + 1],
};

// ---- watching a value
/// The kind a thing hears to watch a value, by narrowing `of` in its `receive`.
Changed: { id, of: _, old: _, new: _ };

// ---- rates: which members of a list pass, as lists of their own
Debounced: EventHandler: { id: id[0], list, ms,  // hears the clock's Ticks
    wake:    EventHandler: { received: list, send: match receive { None => None, _ => TickRequest: { to: clock, ms: ^ms } } },
    settled: [(newest_before: { list, place: t.place }).event for t in received] };
Throttled: { list, ms, fold: Recurrence: { id: id[0], steps: list, passes, last },
    passed: [h.steps[0] for h: { passes: true } in fold.history] };
Batched:    { list, size, groups: [list[r + k * size .. r + (k + 1) * size] for k in …] };  // r = list.len % size

// ---- state: a value defined step by step over any list, and its history
Recurrence: s: { steps: List, history: [{ ..s, steps: ^steps[k..] } for k in 0..steps.len + 1] };
```

```graph
// ---- the outside world: things that live outside the program
files:   Entity: { id };    // Read, Write
clock:   Entity: { id };    // StartTimer, StopTimer, After; Ticks go back to whoever asked
Tick:    { id };
TickRequest:   { id, ms: Int64 }; // one Tick, ms from now; a new TickRequest from the same sender replaces it
browser: Entity: { id };    // Patch: the page's commands
```

The page library (`html.graph`) adds `BrowserPage` (section 6), the topic `connected` with its
kind `Connected: { id, conn: Id }`, and the commands.

## 3. Names, and why

| Name | Why |
| --- | --- |
| `Event` | What everyone calls a thing that happened. Sent, it carries its `to`. |
| `id`, `Id` | One concept for "unique": `id` is unique to where it is written, `Id` is every id. An id is identity only. |
| `Entity` | One particular thing. It adds identity and nothing else; one nobody handles is outside the program. |
| `EventHandler` | What it is: a thing that handles events. One type for all of them (first `HandleEvents`, renamed by the designer, 2026-11-28). |
| `receive`, `send` | What the thing writes: what it hears, what this step sends. Verbs, as the thing says them. |
| `received`, `sent` | What the library keeps: every event heard and sent, newest first. Past tense of the same words: what was received, what was sent. |
| input | `received` when nobody narrows it: the runtime narrows such a list to the events sent to the thing. |
| topic | A list of events made at a statement, nobody narrows it: `notices: [Notice; _]`. |
| `steps`, `history` | What a thing steps over (`received`, or what its rate leaves), and the thing after each step, newest first. |
| `Changed` | What it says: a value changed, with `of`, `old` and `new`. An ordinary kind of the library. |
| `Recurrence` | A value defined step by step from its earlier steps, over any list. |
| `place` | Where an event is in the whole run: given as it arrives, never changes. |

Gone, and why:

- **`EventMapping`** (`each`, `event`, `send`): an `EventHandler` whose `received` is
  narrowed to that list; its rates are the same fields on `EventHandler`.
- **`EventOnChange`** (`value`, `was`, `becomes`, `send`): inside a thing, `match
  [history[1].x, x]` in its `send`; watching a value, `Changed: { of: value }` in a handler's
  `receive`, with "which changes matter" as patterns in `send`.
- **`Start`, `start`**: the `None` arm of `receive`; each handler looks once before any event.
- **`runs`, `RunDone`**: the runtime looks at watched values once everything is handled, with
  no topic of its own; there is no global clock of runs.
- **A thing's input as any list nobody narrows** (`{ id, steps: [X; _] }`): an id alone is
  identity, not listening; only an `EventHandler` takes events.
- **"An event with no `to` goes into the nearest thing"**: it goes outside; a thing that sends
  to itself names itself.
- Earlier still: the global `events` map, `Receiver`, `listens_to`, `Sender`, `events_out`,
  `emitted`, `Machine`, `Init`, `before`, `on`, `states`.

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
  For a handler it is also the address of its input. You never write a path out.
- **An id is identity only** (decided 2026-11-28). Only a thing narrowed by `EventHandler`
  takes events; a plain `{ id, … }` takes nothing, and an event sent to it is the error
  `E-EVENTS-NOT-HANDLER`. An element too hears events only when narrowed by `EventHandler`.
- **A copy keeps its ids**: `front_door.history[1]` is the front door, one step ago.
- **Address a thing by writing it**: `to: counter`, `Toggle: { to: todos.rows.at[7] }`. A thing
  that sends to itself names itself (`to: bell`; in a definition with several instances, the
  value being defined: `Bell: b: EventHandler: { …, send: Ding: { to: b } }`). An event with
  no `to` goes outside, and a reply goes back to whoever sent the request.
- **Identity is not value equality.** The front door before and after a `Push` are not `==`, but
  they are the same thing. Only the library compares ids.
- **Identity is where a thing is made.** A row built in another list has another path, so another
  id and an empty input. Make each thing in one place and choose what to show by filtering.

## 5. State: `history`, and `Recurrence`

A value that follows from its own earlier value is a fold over the steps the thing takes. A
handler reads the thing one step ago as `history[1]`, with a `None =>` arm for the start:

```graph
Door: EventHandler: {
    receive: None | Push | Lock | Unlock,
    state: match receive {
        None => Closed,
        e    => match [history[1].state, e] {
            [Closed, Push]   => Open,
            [Open,   Push]   => Closed,
            [Closed, Lock]   => Locked,
            [Locked, Unlock] => Closed,
            [s, _]           => s,
        },
    },
};
front_door: Door: { id };

check: (Door: { received: [Lock, Push, Push] }).state;    // newest first, by hand
check: Locked;
```

```graph
front_door.state         // now: the thing itself is the current value
front_door.history[1]    // the door one step ago
front_door.history[-1]   // before any step
```

It reads as Haskell's `door (e : older) = step (door older) e`, with `receive` for `e` and
`history[1]` for the result over the older steps.

- **The start is `None`.** `receive` is `None` before any event, so a `None =>` arm says what
  each field starts as. There is no start event and no `Init`. `None` is written in the set,
  `receive: None | Push`, as `send` is an event or `None` (designer, 2026-11-28): narrowing
  only makes a set smaller, so a `receive: Push` leaves the start out, and a program holding
  such a thing does not start (`E-NEVER`: "write `receive: None | Push`"). In Rust, `None` is
  `App::new`, not a variant of `In`.
- **Patterns on `steps` work too**, with a base case for each history too short to go on:
  `count: match steps { [] => 0, [c, ..] => history[1].count + c.n }`.
- **`steps`, `received`, `sent` and `history` all count back from now.** Lists shown in the
  order things came use `.reversed`.
- **`Recurrence`** is the general step-by-step value over any list (`Recurrence: { steps: …,
  … }`): a filter over a topic, a fold over payments read from a file. It takes no events
  itself.
- **The deepest pattern, and the deepest `history` read, say how much is kept**: `[b, a, ..]`
  keeps one earlier step, `history[1]` one earlier value.
- **The compiler recognises the fold** and keeps one earlier value per `history[1]`, never
  working the recursion out again.
- A count is not a fold: it is `received.len`.

**What is kept** (decided). Every input grows forever in meaning; what is stored is only what can
still matter, decided by a policy written like the prelude and the optimizer passes, in the
language:

| A reader of a growing list | Keeps |
| --- | --- |
| `received.len` | a count |
| `receive`, `[e, ..]`, `[b, a, ..]` | the newest event, the newest two |
| `history[1]`, `history[2]` | one, two earlier values |
| `[t for t: Toggle in received].len % 2 == 1` | one `bool`, flipped |
| `received is [.., Delete, ..]` | one `bool`, set once |
| `notices[0..100]` | the newest hundred |
| `sent`, which nothing reads | nothing: the new front is handed on and forgotten |
| a value that can no longer change any output (a row whose `deleted` became true, and which is only filtered out) | nothing: it is dropped |
| a walk of the whole list (`[n.text for n in notices]`) | all of it, with a warning |

The warning names the field: `W-KEEPS-ALL: log.lines keeps every notice; read a part
(notices[0..100]) if that is not what you want`. A comment on the line silences a warning when
keeping everything is the point:

```graph
lines: [n.text for n in notices],    // silence: W-KEEPS-ALL
```

On `no_std`, reading a whole input list is an error, fixed by reading less, never by a setting
that drops events.

## 6. How events move

**Inputs.** A handler's `received`, which nobody narrows, is its input: every event sent to it,
newest first, each with its `place`. Rust hands events into inputs, and events sent inside the
program go into the input of the handler they are sent to. Nothing subscribes and nothing
delivers.

**Topics.** A list of events made at a statement, which nobody narrows, is a topic: events sent
to it go in, the host adds to it by name, and any number of things read it. Inputs no thing
owns (a sensor's readings, HTTP requests, browsers connecting) are topics.

```graph
notices: [Notice; _];                              // a topic
log:     { lines: [n.text for n in notices[0..100]] };
kitchen: [Reading; _];                             // Rust hands the kitchen sensor's readings in here
room:    ExpFilter: { steps: kitchen, smoothing: 0.2, initial: 20 };
```

**Stepping over another list.** `received` narrowed to another list makes a handler step over
that list, with no input of its own (an event sent to it is refused):
`hello: EventHandler: { received: http, send: … }`.

**Sending.** `send` is what this step sends: an event, `None`, or a list in written order.

| `to` names | What happens | Reaches Rust? |
| --- | --- | --- |
| a handler with its own input, or a topic | added to its list in the same run | no |
| an outside thing (an `Entity` nobody handles: `pager`, `clock`, `files`, `browser`, a client carried as data) | returned by `handle` | yes |
| nothing (no `to`) | outside, to the host | yes |

**Rates** (designer, 2026-11-28: on the handler, applying to `received`), each written only
when wanted: `quiet: 300` (once `received` has been quiet that many ms; `receive` the newest),
`at_most: 50` (at most one each that many ms, by the events' own `time_ms`), `in_groups_of:
10` (once each that many events; `receive` the group, newest first). One rate a handler.

**Watching a value.** A handler subscribes by putting a `Changed` with `of` narrowed into its
`receive`:

```graph
alarm: EventHandler: { id, receive: None | (Changed: { of: room.value > 30 }), send: match receive {
    Changed: { new: true }  => TooHot: { to: pager },
    Changed: { new: false } => Cooled: { to: pager },
    _                       => None,
} };
```

Once an event and everything it caused are handled, the runtime looks at each value watched,
and when it differs from what it was at the last look it adds `Changed: { of, old, new }`
(plus any other fields the subscription narrowed, such as a page's `at`) to that handler's
`received`; `old` is `None` at the first look. **This is the one thing the runtime provides
for watching: a step when a watched value changed, found by structure** (a `Changed` with `of`
narrowed in a `receive`), never by names. Which changes matter are patterns in `send`. A
watcher has an input, so it needs an `id`. `A | B: { … }` reads as `(A | B): { … }`, so a
handler that hears its own events too writes `receive: None | Tick | (Changed: { of: garage.state })`.

**A run** is one handed-in event and everything it causes:

1. The handed-in event goes into its list (a handler's `received`, or a topic), with its
   `place`.
2. Each handler whose `steps` gained it takes a step (`receive` is that event) and sends what
   `send` is then, into the list its `to` names, after the event that caused it. Each event
   sent is handled the same way in turn, so all answers to one event come before any answer
   to those answers.
3. Once everything is handled, each watched value that changed adds its `Changed`; what that
   causes is handled the same way.
4. What is sent outside is what `app.handle(e)` returns; the host sends its answers back into
   the input of whoever sent the request (`app.reply`).
5. Events that keep causing events past the host's limit for one handed-in event stop the run,
   and `handle` returns an error naming the event that started it (`E-EVENTS-LIMIT`).

**The first look.** When the app is made (and when a handler is first met while running, a row
made by an event), each handler with nothing received looks once, with `receive` `None`, and
sends what `send` is then; each watched value is looked at for the first time. This replaced
`Start`. Places count only events that went inside, from 0.

**What a step sees** (decided): the program as it was just after the event before its own. A step
may read anything. Nothing extra is stored: the generated Rust updates each value in place.

**When things happen: three rules.**
1. Only the runtime decides when: it hands events in.
2. A handler takes one step for each event its `steps` gains.
3. What should hold for a while is declared as a value, watched with `Changed`, and looked at
   once everything is handled.

**The page: each part asks for its own command** (decided). `page: BrowserPage: { id, view: … }`
is itself an `EventHandler`: it sends the whole page at its first look and when a browser
connects (`connected`), and watches each part of its view with a `Changed` of its own, sending a
`Patch` of that part's commands for each part that changed:

| A part of the view | On a change it sends `browser` |
| --- | --- |
| a text that reads `count` | `TextChange: { at, text }` |
| an attribute (`checked: done`) | `AttributeChange: { at, name, value }` |
| a keyed list of rows (an `OrderedMap`) | `Insertion` per added key, the row's `on_removed` per removed key, `Move` per moved key |

A hook is written only for something other than the usual:

```graph
li: { key: k, body: [title] }                                     // leaves with Removal
li: { key: k, on_removed: FadeOut: { ms: 200 }, body: [title] }   // leaves with FadeOut
```

The commands are the page's interface with the host; a leaving (fading) element counts as already
gone, so a quick re-add of the same key does not collide with it.

**The browser's events.** Decided: an element hears events only when narrowed by
`EventHandler`, and says what it hears with `receive` (`title_box: input: EventHandler: { id,
receive: None | Change | (KeyDown: { key: "Enter" | "Escape" }) }`); the browser listens for exactly
those kinds, and only the fields read cross. Being built separately; until then an element's
handler field (`onclick: Inc`) holds the event, and the host hands it to its `to`, else to the
nearest thing around the element, which must be a handler.

## 7. The twelve cases

**1. A click counter.**
```graph
OnClick: { id };
Counter: EventHandler: { receive: None | OnClick, count: received.len };
counter: Counter: { id };
```

**2. A button that counts on another counter.**
```graph
Increment: { id };
Counter: EventHandler: { receive: None | OnClick | Increment, count: received.len };
panel: EventHandler: { id, receive: None | OnClick, send: match receive { _: OnClick => Increment: { to: counter }, _ => None } };
```
The panel says where its event goes. Case 1's counter, which hears only `OnClick`, refuses the
`Increment` (`E-EVENTS-REFUSED`).

**3. A log of a topic.**
```graph
Notice: { id, text: Str };
notices: [Notice; _];
log: { lines: [n.text for n in notices[0..2]] };       // the newest two
```
Newest first makes "the newest few" a slice from the front, and the compiler keeps that many.

**4. A door, several doors.** The door of section 5, with `back_door: Door: { id };` beside the
front door. The kind holds the logic; each door steps on its own input. `[s, _] => s` is real
logic: a `Push` while locked changes nothing.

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
A `Recurrence` over a topic: it takes no events itself.

**6. A form with three independent fields.**
```graph
Typed: { id, text: Str };
Field: EventHandler: { receive: None | Typed, text: match receive { t: Typed => t.text, None => "" } };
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

Viewer: EventHandler: {
    receive: None | Load | ReadCompleted | ReadFailed,
    send:    match receive { l: Load => Read: { to: files, path: l.path }, _ => None },
    shown:   match receive {
        l: Load          => f"loading {l.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        None             => "",
    },
};
viewer: Viewer: { id };
```
The reply comes back into the viewer's input. Waiting is a state: the newest event is a `Load`.

**8. A todo list, rows with their own identity.**
```graph
Add: { id, title: Str };  // to the list
Toggle: { id };           // to a row
Delete: { id };           // to a row (not `Removal`: that is the page's command)

Row: EventHandler: {
    receive: None | Toggle | Delete,
    title:   Str,
    done:    [t for t: Toggle in received].len % 2 == 1,
    deleted: received is [.., Delete, ..],
};
Todos: EventHandler: {
    receive: None | Add,
    rows:    OrderedMap: { pairs: [[a.place, Row: { id: id[a.place], title: a.title }] for a in received.reversed] },
    shown:   [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
```
Each row is keyed by its `Add`'s `place`, which never changes; each row is a handler with its
own input, so a `Toggle` to `todos.rows.at[1]` reaches that row alone. A deleted row can never
show again (`deleted`, once true, stays true), so the compiler drops it.

**9. An HTTP endpoint.**
```graph
Request: { id, conn: Entity, method: Str, path: Str };   // conn is the client
Reply:   { id, status: Int32, body: Str };               // to the client

http:  [Request; _];
hello: EventHandler: { received: http, send: match receive {
    r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
    _          => None,
} };
```

**10. A timer that runs only while a door is open.**
```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };   // to clock; Ticks go to whoever started it
StopTimer:  { id };

garage: Door: { id };
timer:  EventHandler: { id, receive: None | Tick | (Changed: { of: garage.state }), send: match receive {
    Changed: { new: Open }   => StartTimer: { to: clock, every_ms: 1000 },
    Changed: { new: Closed } => StopTimer: { to: clock },
    _                        => None,
} };
```
The change of state is the request, so nothing has to be cancelled by hand. The first look
sends `StopTimer` (the door starts closed).

**11. The page.**
```graph
page: BrowserPage: { id, view: div: { body: [counter, viewer, todos] } };
```
```text
App::new()                 → [Patch: { to: browser, changes: [Insertion: { at: root, html: "<div>…</div>" }] }]
app.handle(OnClick → counter) → [Patch: { to: browser, changes: [TextChange: { at: …, text: "1" }] }]
app.handle(Load → viewer)  → [Read: { to: files, path: "a.txt" }, Patch: { to: browser, … }]
```
A thing shown on the page is a component: `Counter: EventHandler: Component: { …, view: … }`.

**12. An alarm when the room gets too hot.**
```graph
TooHot: { id }; Cooled: { id };
pager: Entity: { id };

alarm: EventHandler: { id, receive: None | (Changed: { of: room.value > 30 }), send: match receive {
    Changed: { new: true }  => TooHot: { to: pager },
    Changed: { new: false } => Cooled: { to: pager },
    _                       => None,
} };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];                          // this program's topic holds door moves
door_log:  EventHandler: { id, receive: None | (Changed: { of: front_door.state }), send: match receive {
    c: Changed => DoorMoved: { to: notices, old: c.old, new: c.new },
    _          => None,
} };
log:       { moves: notices[0..100] };
```
`room.value > 30` is a plain value and knows nothing about sending; the handlers watch it. Both
send at the first look (a change from nothing).

**Choosing where per event.** A handler routes by matching, and forwarding is a copy with a new
`to`:

```graph
incoming: [Event; _];
route: EventHandler: { received: incoming, send: match receive {
    None       => None,
    a: Alarm   => { ..a, to: pager },
    r: Reading => { ..r, to: r.room },
    e          => { ..e, to: notices },
} };
```

**At the start.** Say hello once, when the app starts: a `None` arm.

```graph
Hello:   { id };
Ping:    { id };
greeter: EventHandler: { id, receive: None | Ping, send: match receive { None => Hello, _ => None } };
```

A handler that hears nothing at all (`receive: None`, as the page of 2026-11-28 writes it) does
not build on the runtime yet (`E-EVENTS`: "a list of events whose length is not known").

## 8. The four requirements

**1. Symmetric.** In is a list you read, out is a list you read: `received` and `sent`, both
newest first, both growing only at the front; you write `receive` and `send`.

**2. Obvious names.** Everyday words; the names that were plumbing (`Receiver`, `Sender`,
`emitted`, `Machine`, `Init`, `before`, `listens_to`, `EventMapping`, `EventOnChange`, `Start`,
`RunDone`) are gone.

**3. Nothing unwanted.** A thing has only what it writes and what `EventHandler` gives it. An id
alone gives nothing: identity is not listening. `send` is present only when written.

**4. A plain struct is the fold.** A handler's field is written as a list's `len` is: the value
after this step, from the value one step back, with a `None` arm for the start.

## 9. Known weaknesses, open questions, and work

### Weakness: equal values are one value

Two handlers equal in every field are the same value. Writing `{ id }` on each makes them two
things (and a handler that is sent events needs one anyway).

### Open

- **Order and loss.** The host must carry out the events it is handed in order and drop none.
- **Events nobody takes.** An event sent to a row that left is dropped. Proposal: send it out
  as `Unhandled: { event }` for the host to log.
- **Printing a handler.** A walk of a thing's fields meets `history`, `received` and `sent`;
  printing should show them only when asked.
- **Questions 118, 120, 122, 125** (the evaluator's floats, a field's inferred set, the event
  before any event, `receive`'s tie to `steps` written in the language): the designer's call.

### Decided along the way

- **A thing with two lists of events**: gone with the rule that only an `EventHandler` takes
  events; a handler has one input, `received` (OPEN_QUESTIONS 102.1 is moot).
- **Silencing by comment** (built): `// silence: W-…` applies to the line it ends.
- **Rates' choices** (built 2026-11-28 on `EventMapping`, moved to the handler): an event's
  time is its field `time_ms`, which the browser fills from the DOM's `timeStamp` when the
  kind has a `time_ms` nothing gave; a kind with none cannot be throttled (`E-NO-FIELD`).
  `TickRequest` replaces: a host keeps one per sender and never hands in a `Tick` for one
  replaced. Groups are newest first, each group newest first, only whole groups. One rate a
  handler: two written fit no arm of the library's `rate`.
- **`Changed`'s first look** has `old: None`, at the start and when a handler is first met.

### Work this design implies

- **The generator** (`graph!`) and its targets (`crates/graph-codegen/tests/targets/events/`):
  move from `EventMapping`, `EventOnChange` and `Start` to `EventHandler`, `send` and `Changed`;
  places counted one at a time.
- **The Rust interface** (decided 2026-11-28, being built separately): `In` typed by the path
  of what it is sent to (`In::TodosRows(4, Toggle)`), and what is sent outside handed to an
  `Outputs` trait, one method per kind the program sends outside, with no `Vec`:

  ```rust
  pub enum In { Counter(Increment), TodosRows(u64, Toggle), Signals(Signal), … }
  pub trait Outputs { fn too_hot(&mut self, e: TooHot); fn cooled(&mut self, e: Cooled); }
  impl App { pub fn handle(&mut self, e: In, out: &mut impl Outputs) { … } }
  ```

- **Hosts declared as data** (being built separately): `browser: Host: { rust:
  "graph_html::BrowserApp", things: Element, events: BrowserEvent, commands: ElementCommand }`
  in `html.graph`, whose trait the generator implements for any program that includes it, with
  `LISTEN`, the paths and fields the program reads.
- **Elements' own events** (being built separately): an element narrowed by `EventHandler`
  hears what its `receive` says; its `state` is an optional library fold; the handler fields
  go.
- **`quiet` on the evaluator**: a handler with `quiet` written sends no `TickRequest` yet
  (the `Debounced` nested in its `rate` takes no first step), so it never steps; `at_most`
  and `in_groups_of` run.
- **A handler that hears nothing** (`receive: None`): refused by the runtime today (`E-EVENTS`).
- **`sent` read back over several steps**: on the runtime, a thing's `sent` does not always
  hold what it sent at earlier steps (the thermostat's `sent` after a `TooHot` and then a
  `Cooled` shows only the `Cooled`; a `send` that reads `received.len` gives every earlier
  member the newest count, since a copy one step ago cuts `steps`, not `received`); to look
  into.
- **The keep policy** (what each reader keeps, dropping what can no longer matter) written like
  the optimizer passes, used by the runtime and the generator alike; `W-KEEPS-ALL`. Built in
  the evaluator for a thing's past (branch `keep-policy`): the runtime keeps of each step only
  the fields read of a copy in `history` (`history[1].done`, a walk of a history) and those
  that read one themselves (`sent`), found from the program's text; a copy one step ago works
  its other fields out from its steps where they are read (a value that reads the world sees
  it as it is now there, as a host's `history[1]` read already did). Not built: inputs kept by
  what is read of them (every event is kept), the policy as a pass, `W-KEEPS-ALL`. (Since
  built: the policy as a pass, `postlude.kept`/`postlude.past`, and `W-KEEPS-ALL`, branch
  `optimizer-passes`; inputs kept by what is read of them in the evaluator, branch
  `page-eval`, below.)

### Choices taken on branch `page-eval` (2026-12-01; every recommended path)

- **A field that cannot be decided where it is checked stops at once.** Reading a field
  through a thing first checks that every field of the thing has a value; a field of an
  element that reads its holder's field, which reads the element's events (`Row: { done_box:
  input: EventHandler: { checked: done, … }, done: done_box.received.len % 2 == 1 }`), meets
  `done` while `done` is being worked out. It was already "not decided there" (`outer_field`),
  but its work went on with `done` empty, and the element's HTML walked a list not known
  without end (`E-TOO-BIG`). Now it stops as soon as it meets such a field (a field of another
  struct, begun before the check: evaluator-internal `E-OUTER-BUSY`, never kept, never told).
  Nothing about the meaning changed: the field was thrown away before too.
- **A struct whose own `id` is `id[k]` is at the place that id names** (`todos → rows → 3`),
  so the things inside it are at its fields (`todos → rows → 3 → done_box`), as a statement's
  are at its own (book, "Identity": an id is a path). An event into a thing inside a row made
  while running reaches that thing, not the row.
- **A thing inside a definition is a thing of each value of it.** A literal that writes a bare
  `id` in a field's braces mentions its place: two values of `Row` made at two places are not
  one value (they were twins: both rows' `remove` had the first row's id). `id[k]` is keyed by
  its key and does not count.
- **An element's attributes are in the order of their names** (`html.graph` walks the
  element's fields so): `<input checked data-at="…" type="checkbox">`. The page target
  (`events/page.rs`) wrote `data-at type checked`; target first, then the generator sorts the
  names (the address goes where `receive` is).
- **Inputs are kept by what is read of them** (DESIGN §5 "What is kept", in the evaluator).
  The runtime gives a thing's input; when nothing reads more of it than its newest few members
  and its length, each older member is let go of: kept as an event of its kind (`id`) at its
  `place`, every other field the set it is in (`_`). What reads an input, found once from the
  text (`events.rs`, `Reads`): its field and the handler's fields worked out from it (found
  from the library's literal: `steps`, `history`, `sent`, …); a read is bounded when it is
  `.len`, `[n]` with `n` written (`history[1].done`) or a `match` whose arms are list patterns
  with no name for the rest. Any other read in a literal's braces keeps every event for the
  things made with it (TodoMVC's rows, which walk their `received`); an unbounded field read
  in the program's own text (`row.received`) keeps every event for every thing; a thing with a
  rate keeps every event. The newest `2 × depth + 4` are kept (`depth` the deepest bounded
  read: a step, its copies one and two steps ago, the events of one round). Chosen over
  keeping the members as the input's set: a list holding a set is a set of lists, and every
  field worked out from it became a value not known (each round made views of it).
- **One step ago, a field nothing reads is the set it is in, once its steps were let go of.**
  A copy one step ago given its past (`history[1]`), whose oldest step is an event let go of,
  is given `_` for each field the keep policy found read by nothing (`Keep::unread`: the
  library's `sent`), instead of working it out from the copy before: `sent: [one,
  ..history[1].sent]` went down every step at each look, and down there the events' fields
  are `_` already. While no event of its input was let go of (or the events let go of lose
  nothing, `Pressed: { id }`), `sent` is worked out as before, so a host reading `bonus.sent`
  sees every event sent (`event_examples`, `what_a_thing_sent_is_kept_newest_first`); a page's
  `sent` (every `Patch`) is not kept once its `Changed`s are let go of.
- **An input already given is what the runtime gives** before what its thing hears is worked
  out again (`given_input`): the page's `received` asked `None | in parts` each round, which
  worked the parts out as sets not known (1,800 terms a round on TodoMVC).
- **The runtime's walk for things passes over the lists of an input** (`received`, `steps`,
  `history`, `sent`: events and copies, which hold no thing the program makes).

### Choices taken on branch `board-rows` (2026-12-01; every recommended path)

The board's rows in Rust (`events/board.rs`, README R7–R10). Each is a rule of the generator,
found by the shape of what is written, never by a name.

- **A kept struct is kept as its fields.** A `Recurrence`'s `state` that is a struct the
  program writes (`{ order, made }`) is one kept value per field, not one value of a generated
  struct: a field the rows hold (`order`) is then the rows themselves, and a field read alone
  (`made`) is a plain `i32`. Chosen over a generated `BoardState` struct, which would keep
  `order` twice (once in the state, once as the rows' order).
- **The step is worked out once and written field by field**, inside the `match`es it chooses
  by; a field the step gives back as it was is not written; what one arm writes the others do
  not see. A field read after another is written in the same step is refused (not built)
  rather than read new.
- **A kept list is stepped in place**: `[..xs, x]` a `push`, a walk that gives each member or
  nothing a `retain`, a struct that names itself on the list's rest a `position` and `swap`s.
  A list given anew (no step of the one before) is not built yet: none of the programs needs it.
- **Rows made from a kept list's members are that list** (one `Vec` of rows in its order, each
  holding its key), not a map beside a list: nothing reads a row by key often enough to pay for
  an index, and a key is no place (rows move and go). A row made so is never dropped by its own
  events (the list holds it).
- **`said[k]` is proved, not assumed.** A list made of known members and then one member list
  per event, read at a key a kept number gives, is the member the event adds only where that
  number is proved the list's length before every event: equal at the start, and in every arm
  of the step grown by as many as the event adds. The proof works each arm out with what is
  known in it (`Fact`: the arm of a `match` on the same value is taken, a kind's pattern binds
  the same event) and compares the number's step (`made`, `made + 1`) with the members added;
  anything it cannot compare is no proof, and the read is not built. Chosen over keeping `said`
  as a `Vec<String>` that only grows (what the target rules out) and over trusting the
  program. Nothing else reads `said`, so it is not kept.
- **What is known inside an arm is used where the code is written**: a `match` on a value an
  enclosing arm already matched takes that arm (the walk that makes `said` on the `Add` the arm
  matched), and a worked-out value matched and read again is named once (`let typed =
  adding.value.trim();`, named as the program's arm names it).
- **An arm that is one `match` on the event's kind is one arm per kind** (`In::Moves(
  MovesEvent::Add(adding))`), each binding what the program names it, as a Rust programmer
  writes it; where the `match` lends the event, only when no arm reads a binding as a reference.
- **A whole number written beside an `Int32` is an `Int32`** (`made + 1`), as Rust reads it.
- **`str::trim` for a text's `trim`**: generated Rust may use the Rust that does exactly what the
  library's definition does (CLAUDE.md); the three-way test hands it `"  Buy milk "` and `"  "`.
- **Texts stay `String`s**: the first three rows' words could be borrowed (`Cow<'static, str>`,
  as the target first wrote them); one kind of text is simpler, and the target was changed.
- **`board.order`, `left` and `all` are worked out where read** (from the rows); nothing in the
  board reads them, so the target has no methods for them (its tests work them out).

### Choices taken on branch `todomvc-rust` (2026-12-01; every recommended path)

TodoMVC in Rust (`events/todomvc.rs`, README T1–T6). Each is a rule of the generator, found by
the shape of what is written, never by a name.

- **The todos are keyed by where their event is among the events the list heard** (`for [k, n:
  NewTodo] in received.reversed.enumerated`), not by the event's `place`. The evaluator counts as
  places every event that goes inside, the page's own `Changed`s too, so a todo's key depended on
  how many parts of the page changed before (as `page-2-rows` found for the page of rows); the
  Rust would have had to count them. The position is the same everywhere and costs one `u64`
  (`todomvc_heard`). The notebook and the program say so.
- **Words saved empty delete a todo for good**, as `Destroy` does (`deleted: received is [..,
  _: Destroy, ..] or [s for s: SaveEdit in received, keep in …].len > 0`). It was `words == ""`,
  which goes back when words are saved again (only an event handed in from Rust could do that:
  the page shows no deleted todo): a flag that never goes back drops the row (R4, R6).
- **The filters' tabs read the list's filter** (`open: ^filter == "all"`): inside `filter_tab`'s
  braces `filter` is the tab's own field, so every tab was open (a fault of the program, found
  writing the target).
- **A set of texts the program writes is an `enum`** (`Filter`), a variant per text.
- **What is inside the card's body is compared from what it is worked out from, as it was**
  (`BodyWas`: the todos and the filter, cloned at the start of an event that can change it), in
  `Diff`'s order, as the page watches it (one part: every node there is known by a key). Chosen
  over code per arm that knows which todo changed (no clone of the map, but a `Diff` written for
  each arm, and much more of it) and over building the nodes and calling `graph_html`'s `diff`
  at run time (a tree made twice an event). The cost: the map cloned at each event that changes
  the card. Left (TODO): a row's own arm keeping only its row.
- **Every todo's `answer` is one walk of the todos** in the topic's arm (`values_mut`, `retain`
  where a todo drops itself), not a queue of `Mark`s and `Destroy`s.
- **The elements send by their handler fields** (`onclick: Toggle`), which the browser's host does
  not route (it routes elements that are `EventHandler`s, by `data-at`): `LISTEN` is empty, the
  host hands in only `Connected`, and a Rust host hands in the program's own events (`In`). The
  page app waits for every element being an `EventHandler` (ROADMAP §2, after the review).
- **A copy of a struct is a struct** (`{ ..btn, look: "ghost" }`: the fields written, then the
  copied struct's, whose own fields read the ones written), and a name in a chain that names a
  field around (`view: button: attrs: { … }`, a component's `attrs`) is that struct, narrowed.
- **A pattern written in the prelude reads only the prelude's names**: `join`'s `[p, q, ..more]`
  made a name `p`, not a test of `html.graph`'s paragraph.
