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

## 10. Components are elements, one way to make events, identity by path

Design pass, 2026-12-01; revised the same day for identity by path, with no `id`.

Not built. This section turns the designer's decisions of 2026-12-01 (OPEN_QUESTIONS 133, its
decision notes) into one shape. The designer gave them as a direction, not as fixed rules, so
where this pass found a better shape it says so (10.9). Three choices are the designer's and stay
open: **one way to make events** (question 134), **the names of a handler's fields, and `Init`**
(question 135), and **identity with no `id`** (question 136: which definitions are kinds, which
places take events, and how an event reaches the outside with no `to`). The identity and events
page's decisions 1–3 (one `id`, bare names, routing with no `to`) are superseded by 10.5. The page
`web-components.html` is the same design, written for reading cold.

The examples use the names question 135 recommends: a handler writes `on` (the kinds of event
that define it; was `receive`/`receives`) and `sends`; the library gives `latest` (the newest
event, `Init` before any; was `receive`/`event`), `events` (every event so far, newest first;
was `received`), `previous` (the value one step ago, `history[1]`) and `sent`. They use design A
of question 134 (elements take the browser's events through `on`; nothing has `on…` fields), and
question 136's recommendations: no `id` anywhere, a kind is a definition that narrows `Event`,
a value's identity is the path where it is made. Attributes follow the designer's later
decision (10.1): the ones HTML knows are fields of the element (`input: { placeholder: "name"
}`), the rest in `attrs`.

### 10.1 What a component is

**A component is the HTML element it narrows.** `Row: li: { … }` is an `li`: what the program
holds is what the page shows, one element per component, and the element's own tag is its tag.
There is no `view`, no second value and no `Component` set: a component is any element narrowed
with fields of its own.

```graph
Clicks: button: {
    on:       Click,
    count:    events.len,
    class:    ["btn"],
    children: [f"{count} clicks"],
};
clicks: Clicks: {};          // braces: one Clicks made here; its identity is the path `clicks`
// <button class="btn" data-at="clicks">0 clicks</button>
```

- **An element's fields** (decided by the designer, 2026-12-01, *revising* "attributes only in
  `attrs` and `class`" of question 133: "ok yeah attrs: for the unknown properties sounds fine,
  with the well known ones at top level, with defined types/properties").
  `element` is its tag and `children` what is inside. A field whose name `html.graph`'s table of
  HTML's well-known attributes lists for that element (the global ones such as `id`, `class`,
  `title`, `hidden`, and the element's own, such as `input`'s `placeholder`, `value`, `type_`)
  is written as that attribute, and must fit the set the table gives it. Attributes outside the
  table (`data-*`, `aria-*`, `hx-*`, a custom element's own) go in one nested struct,
  `attrs`, named as today (`hx_post` is `hx-post`). Every other field is the component's
  own and is never written out: `color`, `done`, `words` cannot leak. `NotAttr`,
  `handler_fields` and the special `receive` → `hears` arm of `attributes_of` go. (The `key`
  field goes too: the page's diff matches on HTML's `id` attribute, 10.5.)
- **The tables.** `html.graph` holds, as data in the language, HTML's well-known attributes
  (about 30 global, and about 250 element and attribute pairs over some 110 elements, with each
  attribute's set: a Boolean attribute is `Bool`, an enumerated one its keywords) and the
  browser events each element can take (about 85 event handlers, most of them global). They are
  generated once from machine-readable sources, MDN's `browser-compat-data` (`html.elements.*`,
  `html.global_attributes`) checked against the WHATWG standard's attribute index, and W3C's
  `@webref/events` with `@webref/elements` for which events reach which element; a `cargo graph`
  command regenerates them, as the tree-sitter grammar is generated. A program writes only the
  attributes and events it uses; an `on` that lists an event its element cannot take does not
  build.
- **Considered and not taken**: every attribute in `attrs` (`input: { attrs: { placeholder:
  "name" } }`, the first draft of this pass: explicit, but a level of braces on every attribute
  of every element), and every field written out ("our language is data", but a component's
  `color`, `done` and `words` would leak into the page).
- **`children` on every element**, components and plain elements alike (`p: { children: ["Hi"]
  }`): one name for one thing. Its set is today's `body`'s: a node or a list of nodes, a list
  inside a list flattened, so `children: "Save"` and `children: ["Save"]` are one page. The
  rename also frees `body`, which today is both a field and the `<body>` element (`frame` wrote
  `^body` to reach the element).
- **Plain elements and components alike**: `a: { href: "/", children: ["Home"] }`. A component
  is an element, so the rule cannot differ between them. The cost: a component's own field
  named like an attribute its element knows is written out (a card's `title` would be a tooltip),
  so it takes another name (`heading`), and a lint says when a component's field meets the table.
  A custom element may list its own attributes in its definition's `known`, as a web component
  lists its `observedAttributes`.
- **`class` is a list of texts**, written in order, the empty ones left out, no attribute when
  none is left: `class: ["btn", (variant: { name: "btn", of: color }).class]`.
- **The tag** is the narrowed element's `element`; nothing derives it from the component's name
  (that would be a rule over spelling). A program that wants a custom element writes its tag as
  any element is written: `TodoRow: Element: { element: "todo-row" }`. Nothing else is needed.
- **Direct HTML** (`Html: t"…"`) stays, for small inline markup inside a text: `p: { children:
  ["Made with ", Html: t"<i>care</i>"] }`. The book says to build pages from elements; `i: {
  children: ["care"] }` says the same.

```graph
// html.graph (sketch): one kind of HTML value
Element: e: EventHandler: Html: {
    element:    Str,
    known:      global_attributes,   // data: the attributes this element knows, and their sets
    takes:      global_events,       // data: the browser events it can take
    attrs: {},                  // attributes outside the table: data_…, aria_…, hx_…
    children:   _,                   // a node, or a list of them
    text:       "<{}{}{}>{}</{}>",
    with:       [element, (attrs_of: { of: e }).text,   // the fields `known` names, then attrs
                 [inside for "children": inside in e], element],
};
li:    Element: { element: "li" };
input: Element: { element: "input", known: { ..global_attributes, ..input_attributes },
                  takes: global_events | Input | Change };
```

**Styled components.** A daisyUI component is the element it styles; its own fields work out
its `class`. Classes a user adds go in `more_classes`, since a copy that writes `class` replaces
the field whole, as every copy does:

```graph
btn: button: {
    color: "default", size: "md", look: "default", more_classes: [],
    color is Color: true, size is Size: true, look is Look: true,
    class: ["btn",
        (variant: { name: "btn", of: color }).class,
        (variant: { name: "btn", of: size }).class,
        (variant: { name: "btn", of: look }).class,
        ..more_classes],
};
save: { ..btn, color: "primary", more_classes: ["w-full"], attrs: { hx_post: "/save" }, children: ["Save"] };
// <button class="btn btn-primary w-full" hx-post="/save">Save</button>
```

A component with parts of its own (a card's heading, what goes inside it, its buttons) names
them as fields, as a web component names its slots, and works its `children` out from them:

```graph
card: div: {
    heading: "", content: [], actions: [], more_classes: [],
    class: ["card", "bg-base-100", "shadow-sm", ..more_classes],
    children: [div: { class: ["card-body"], children: [
        ..match heading { "" => [], _ => [h2: { class: ["card-title"], children: [heading] }] },
        ..content,
        ..match actions { [] => [], _ => [div: { class: ["card-actions", "justify-end"], children: actions }] },
    ] }],
};
```

`heading`, not `title`: `title` is an attribute every element knows (a tooltip), so a card field
of that name would be written on its `div`: the one cost of well-known attributes at the top level.

### 10.2 How events are made, and how a click reaches the value that cares

**One way to make an event: `sends`.** The browser's events are not made by the program: they
come in from outside, as Rust's do. An element lists the ones it takes in `on`, like any handler,
and they go into its `events`. Nothing has `on…` fields.

**A click goes to the element it happened on**: the innermost element around the clicked node
whose `on` takes `Click` (a click on the `<b>` inside a button is a click on the button). That is
the DOM's own bubbling, used only to find which element was clicked; it goes no further, and it
never routes through the program. The browser names the element by its `data-at`, the path where
the element was made (10.5).

**The value that cares reads it.** Dependencies are implied by what fields read, so a count
reads its button's events and no event is made at all:

```graph
Counter: div: {
    minus: button: { on: Click, children: ["−"] },
    plus:  button: { on: Click, children: ["+"] },
    count: plus.events.len - minus.events.len,
    children: [minus, span: { children: [f"{count}"] }, plus],
};
```

This answers the designer's worry that "the simple cases require generating an event then
consuming it": in the simple cases there is no event of the program's own, only the browser's
click, read where it is.

**A value that steps on its elements' events in order lists them in its own `on`**, with `in`,
which makes a set of a list's members: `in plus.events` is "an event of plus's". One click, two
readers; nothing is sent, and no event says which element took it (it is in that element's
`events`).

```graph
Counter: div: {
    plus:  button: { on: Click, children: ["+1"] },
    reset: button: { on: Click, children: ["reset"] },
    on:    (in plus.events) | (in reset.events),
    count: match latest {
        _: Init            => 0,
        _: in plus.events  => previous.count + 1,
        _: in reset.events => 0,
    },
    children: [span: { children: [f"{count}"] }, plus, reset],
};
```

The membership is exact: every event is given its `place` in the whole run as it arrives, so two
clicks are never equal and a click of `plus`'s is never in `reset.events`. In Rust the arms are the
two `In` variants, decided when compiling; nothing is searched.

**The program's own kinds stay for what crosses the program's edge or a component's**: a dialog
sends `Confirmed` and the page around it reads `in dialog.sent`; the server hands in a `Reset`. A
handler may list both (`on: Reset | (in reset.events)`).

Weighed and not taken:

- *Bubbling through the program to the nearest value that takes the kind.* A `div` with `on:
  Click` would catch every click inside it, and must then test which element was clicked
  anyway; which value gets a click depends on where it sits, not on what it says.
- *A `target` field on each browser event, matched against the element* (`Click: { target: plus
  }`, the first draft of this pass). It needs a place as data, which only `id` gave; `in
  plus.events` says the same with what the program already holds.
- *Only reading, no listing.* A count is a read, but a value set by the newest of two buttons
  (count, then reset) would have to compare the `place`s of two lists by hand.

**Filters** are narrowings in `on`: `box: input: { on: KeyDown: { key: "Enter" | "Escape" } }`.
Other keys never leave the browser (`LISTEN`'s `only`).

**What a browser event holds**: its fields flat, no `target.value`; `x` and `y` are from the
element's corner (a canvas's point). Each is a kind (10.5): it narrows `Event`.

```graph
Init:     Event: {};                                                 // events.graph
Click:    Event: { x: Int32, y: Int32, time_ms: Int64 };             // html.graph
DblClick: Event: { x: Int32, y: Int32, time_ms: Int64 };
Input:    Event: { value: Str, time_ms: Int64 };
Change:   Event: { value: Str, checked: Bool, time_ms: Int64 };
KeyDown:  Event: { key: Str, value: Str, time_ms: Int64 };
Submit:   Event: { value: Str, time_ms: Int64 };                     // the form's first box, as built
FocusOut: Event: { value: Str, time_ms: Int64 };
```

Only the fields a program reads cross from the browser.

### 10.3 `Init`, and the handler's fields

```graph
EventHandler: h: {
    on:       Event,                                  // written: what defines it
    events:   [Event; _],                             // the input: every event so far, newest first
    steps:    …,                                      // `events`, or what its rate leaves, as today
    latest:   match steps { [] => Init, [newest, ..] => newest },
    previous: history[1],
    sent:     …,                                      // as today, from `sends` when written
    history:  [{ ..h, steps: ^steps[k..] } for k in 0..steps.len + 1],
};
```

- **`Init` is the first step of every handler**: `latest` is `Init` before any event, so the
  start value and the updates are one `match`: `match latest { _: Init => 0, _: Click =>
  previous.count + 1 }`. Nobody writes `None |` any more, and `None` keeps one meaning: "sends
  nothing".
- **`Init` is not among `events`**: `events.len` counts clicks, not clicks and the start. `Init`
  is the step before any event, not something that happened to the value.
- **The tie question 126 could not write is now written**: `latest` is worked out from `steps`
  in the library, since nobody narrows `latest` (programs write `on`).
- `previous` has no value at `Init` (no step before the start); an `Init` arm that reads it does
  not build.
- In Rust, `Init` is `App::new` (and a row's constructor), as `None` was.

### 10.4 BrowserPage and the page's diff

```graph
BrowserPage: EventHandler: {
    children: _,
    parts:    (parts_of: { at: [], nodes: (nodes_of: { of: children }).nodes }).parts,
    on:       in parts,
    whole:    Patch: { changes: (Diff: { from: [], to: children }).changes },
    sends:    match latest {
        _: Init    => whole,
        c: Changed => (patch_of: { changes: (part_changes: { change: c }).changes }).patch,
    },
    joined:   EventHandler: { events: connected, sends: match latest { _: Connected => whole, _ => None } },
};
page: BrowserPage: { children: [h1: { children: ["Shopping"] }, todos] };
```

- The page is no element: it is the place the host shows its `children` in, and every path
  starts there (`[{ place: 0 }]` is its first child, as today when the view was one element).
  Its patches go to the browser through the library's door `browser: Outside: { on: Patch }`
  (10.5); a `Patch` no longer carries `to: browser`.
- `frame` and `document` take what they show in `content` (`{ ..document, title: "Hi",
  content: [greeting] }`); their `title` is their own field.
- **The diff**: `shown_of`, the `view` arms of `nodes_of` and `plain_node`, `keyed_row`,
  `keyed_rows` and `NotAttr` go; `plain_element` keeps `element`, the known attributes,
  `attrs`, `children`, `on_removed`. Children are matched by their HTML `id` where they have
  one, else by position (10.5, rows that move). An element whose `on` takes a browser event is written with its
  address, `data-at` (the path where it was made), as an element that hears is today.
- The host's two walks (`graph-html/src/run.rs`, `commands.rs`) and the page lowering
  (`graph-codegen/src/events/page.rs`) lose their `view` arms; the host's lookup of `on…` fields
  (`run.rs`, `codegen/src/events.rs`) goes.

### 10.5 Identity is the path; no `id`

The designer: "Can path be entirely identity? Like, everything is just nested structs, including
the program itself, the outermost program is a struct which holds a struct and so on. Each of
them has names." And: "What happens if we consider path identity and get rid of id?" This
section is the answer: yes, with one mark kept for kinds (narrowing `Event`), and three choices
for the designer (question 136).

**The program is one struct.** `graphlang.graph` holds the prelude, `main.graph` and the
postlude; each statement is a field of it, and each field of a struct a field below that. A
**place** is a path of names, and of keys in lists, from the program down: `counter`,
`counter.plus`, `todos.rows[4].box`. Every value in the program is at a place. Nothing in the
language is written to give an identity: `id`, `id[k]`, `Id` and `Entity` go.

#### Kinds

A **kind** is a set of its own: two kinds with the same fields are still two sets, and a value
of one is never a value of the other. Events need this: `Add: { title: Str }` and `Rename: {
title: Str }` must not be one set, or a `match` could not tell them apart, and `Bump: {}` with no
mark is every struct.

Most named sets must stay "every value that fits": `3` is an `Int32` because it fits, a person
aged 30 is an `Adult` (`Adult: Person: { age: >= 18 }`) because they fit, and `{ x: Int }` written
in two places is one set. So the rule must say which definitions are kinds, without reading how a
name is spelt:

**A definition whose braces narrow exactly the prelude's `Kind` is a kind, identified by its
path.**

```graph
// prelude (sketch)
Kind:  { kind: Path };     // a value made from a kind carries its definition's path
Event: Kind;               // no braces: reads Kind, the same set, and makes nothing
// written as a statement graphlang.graph makes about what it holds, at any depth: each
// definition whose braces narrow exactly `Kind` has `kind` its own path

Bump:   Event: {};                 // kind: Bump
Toggle: Event: {};                 // kind: Toggle, apart from Bump
Add:    Event: { title: Str };
Rename: Event: { title: Str };     // apart from Add, with the same fields
Mark:   Bump: { all: Bool };       // narrows Bump, not Kind: a Bump that says `all`, no kind of its own
syntax: { Op: Event: { op: Str } };  // a kind written as a field: syntax.Op
Metres: Kind: { value: F64 };      // kinds are not only events
Feet:   Kind: { value: F64 };      // apart from Metres
```

- `kind` is an ordinary field, written in the prelude, so a struct walk sees it and `x is Bump`
  is a structural test like any other: it asks whether `x.kind` is `Bump`'s path. A struct
  literal `{}` has no `kind`, so it is no `Bump`; given where a `Bump` is wanted, it is narrowed
  by `Bump` and becomes one, as with today's `{ id }`.
- Refinements stay refinements: `Mark`, `KeyDown: { key: "Enter" }` in an `on`, and `Adult:
  Person: { … }` narrow a set already there, and add no kind.
- The tag is the definition's path, so a kind written as a field of a value (`syntax.Op`) is
  one kind, not one per value of `syntax` (today's depth rule gave each its own).
- The rule needs two things of the program as data (DESIGN_TYPES): the path of each definition
  (the walk's names) and what its braces narrow. Both are in the program's text.

*Why not every definition with braces*, as Haskell's `data` makes a type per declaration. Then
`origin: { x: 0, y: 0 }` would not equal `{ x: 0, y: 0 }`; `area: { p: { x: Int } }` and `len: {
p: { x: Int } }` would make two kinds `area.p` and `len.p`, so a point read from one could not be
given to the other; and `{ x: 1, y: 2 } is Point` would be false. Haskell has a keyword for it,
Elm splits custom types (apart) from record aliases (one set), Rust has no anonymous structs at
all. Here narrowing `Kind` plays the role of `data`: a set in the prelude, not a keyword and not
a spelling. Question 136 A weighs the others.

#### Values: made here, or read from there

**A value's identity is the place where it is made.** A place *makes* a value when braces are
written there: `{ … }`, `Counter: { … }`, `button: { on: Click }`, a copy `{ ..x, … }`, and each
member a `for` makes. A place that holds a name or a path (`counter`, `todos.rows`, `^mark_all`)
*reads* a value made elsewhere and makes nothing. A field made inside a definition's braces is
made again in each value made from the definition, under that value's path.

```graph
Counter: div: {
    minus: button: { on: Click, children: ["−"] },          // made in each counter: <it>.minus
    plus:  button: { on: Click, children: ["+"] },          // <it>.plus
    count: plus.events.len - minus.events.len,
    children: [minus, span: { children: [f"{count}"] }, plus],   // reads minus and plus; makes the span
};
left:  Counter: {};          // makes a counter
right: Counter: {};          // makes another
same:  left;                 // reads left
fresh: { ..left };           // makes a counter, from left's fields
page:  BrowserPage: { children: [left, right, same] };   // reads all three
```

| Written | Makes or reads | Identities |
| --- | --- | --- |
| `left: Counter: {}` | makes (braces) | `left`, `left.minus`, `left.plus`, `left.children[1]` (the span) |
| `right: Counter: {}` | makes | `right`, `right.minus`, `right.plus`: two buttons apart from left's |
| `same: left` | reads (a name) | none of its own: `same` is `left` |
| `fresh: { ..left }` | makes (a copy is braces) | `fresh`, `fresh.minus`, `fresh.plus`, with no events yet |
| `children: [left, right, same]` | reads; the list itself is made, its members are not | the page shows `left` twice: two `<button data-at="left.plus">`, one count |
| `Counter: div: { … }` | makes at `Counter` | used only to make others: a definition, which takes no events (question 136 B) |

What a reader checks, in order: braces here, so made here; a name or path, so read from where
it was made; inside a definition's braces, so made again in each value made from it.

The trap the identity page fell into: `left: Counter;` with no braces *reads* `Counter`. It is
the definition's own value, not one of its own, and `left: Counter; right: Counter;` is one
counter under two names. Write `Counter: {}` to make one. A lint says so when a place both makes
values from a definition and reads it as a value (question 136 B).

**Identity is not in the value.** `==` compares values: `left == right` is true while their
counts agree. No field holds an identity, so no program asks "the same one?" (`a.id == b.id`
goes); a program reads the place it cares about. The old weakness "equal values are one value"
(section 9) goes with it: two handlers equal in every field at two places are two places.

#### Which places take events

A place takes events when the outside reaches it: the browser reaches the elements shown on a
page whose `on` takes a browser kind; Rust reaches the places whose `on` lists a kind by itself
(not the members of a list read, `in x`); and a place is reached when something reached reads
it. **A place used only to make others (`hall: Thermostat: {…}`, `left: Counter: {}`) is a
definition**: making a value reads it as a mould, not as a running value, so it takes nothing,
sends nothing at `Init` and has no Rust input. This is question 136 B; the alternative is that every place runs and the generator
drops what nothing reaches.

#### Rows made while running

A member made by a `for` is at the list's place and its place in the list made:

```graph
rows: [Row: { n, words: k.value } for [n, k] in entry.events.reversed.enumerated],
// row n, made by the n-th Enter: todos.rows[n], its box todos.rows[n].box
kept: [r for r: { deleted: false } in rows],     // reads: the rows keep their identities
```

The place must not change while the program runs, or the member becomes another value (its
events lost). A list made over events oldest first only grows at its end, so its members never
move. A list made over something that can lose or reorder members gives them new places: the
compiler warns (`W-PLACE-MOVES`) when the members of such a list take events, and the fix is to
make the rows from the events and filter or sort where they are shown, as `kept` does. In an
`OrderedMap` the place is the member's key (`rows[k]`). No key is written for identity: `id[k]`
goes.

#### Rows that move: HTML's `id`, for the page's diff

A row that moves between lists, or is sorted, stays the same value: it is read from where it was
made, so its identity and its `data-at` do not change. What must know that it moved is the page's
diff: without help, an `li` that leaves one `ul` and appears in another is a removal and an
insertion (the box loses focus, the fade plays). The designer: "perhaps we just use id for html
and generate it with some logical handle, and the html lib does the diffs based on that, it's a
semantic thing not an identity thing."

So **the diff matches elements by HTML's own `id` attribute**, which the program makes from a
handle it already has (`id` is no word of the language any more, only HTML's global attribute):

```graph
Row: li: { n: Int, words: Str, id: f"todo-{n}", … };
Todos: div: {
    entry:    input: { on: KeyDown: { key: "Enter" } },
    rows:     [Row: { n, words: k.value } for [n, k] in entry.events.reversed.enumerated],
    open:     [r for r: { done: false } in rows],         // reads
    finished: [r for r: { done: true } in rows],          // reads
    children: [entry, ul: { children: open }, ul: { children: finished }],
};
```

Ticking row 4 takes it out of the first `ul` and into the second. Its identity stays
`todos.rows[4]` and its box's `data-at` stays `todos.rows.4.box`. Its HTML id `todo-4` tells the
diff that the `li` that left one list is the one that joined the other: one `Move`, the node kept.

- Why HTML's `id`: HTML already requires one per document, which is the uniqueness a move
  between lists needs; the host finds the node with `getElementById`; styles, `label for` and
  links use the same name. Elements with no `id` are matched by position, as unkeyed children are
  today.
- It is page data, not identity: the program chooses it (a todo's number, a product's code, an
  email address), and the language gives it no meaning. Two elements with one `id` on a page are
  an error the page reports; a component used twice makes its ids differ (`f"{list}-{n}"`).
- A copy makes a new value, so the id is given where the row is made, never added by copying
  (`keyed_row`'s `{ ..row, key }` goes).
- New in the diff: an id removed in one place and added in another anywhere on the page is a
  `Move` there (today's `Move` is within one keyed list), and commands address a node by its id
  (a step `Id`, in place of `Key`).

#### Sending, with no `to`

`to` held a place as data, which only `id` made possible. It goes:

- **Inside the program nothing is sent to a place.** The value that cares reads: `plus.events`,
  `in dialog.sent`, `in ^mark_all.events` (a row reading its list's button). The one way to make
  an event, `sends`, makes it at the sender; whoever wants it reads the sender's `sent`.
- **Out of the program, through a door.** A door is a value made from the library's `Outside`
  (which replaces `Entity`); its `on` lists the kinds it carries out, and every event of those
  kinds that a place taking events sends goes out through it (question 136 C):

```graph
alarm: EventHandler: {
    on:    Changed: { of: too_hot },
    sends: match latest {
        Changed: { new: true }  => TooHot,
        Changed: { new: false } => Cooled,
        _                       => None,
    },
};
pager: Outside: { on: TooHot | Cooled };      // Rust: fn pager(&mut self, e: Pager)
```

`on` then says the same on both sides of the program's edge: what comes to a place from the
other side. Into a place inside, what Rust or the browser hands in; into a door, what the
program's places send. `in list` takes the members of a list read, on either side. The library's
doors: `browser: Outside: { on: Patch }`, `clock: Outside: { on: TickRequest }`, `files:
Outside: { on: Read | Write }`. A reply (a `Tick`, a file's contents) comes back into the events
of the place that sent the request: the host is given its path, as `In` names it, and that place
lists the reply's kind in its `on`.

- **A test or the server hands events in at a path**, as Rust does: a test narrows the input,
  `(Counter: { plus: { events: [Click: {}, Click: {}] } }).count == 2`.
- **Identities from outside are data**: `Connected: Event: { conn: Int64 }`, the host's number
  for a browser connection.

#### Topics

A topic is a place holding a list nobody narrows (`kitchen: [Reading; _]`): Rust hands events
into it by path (`In::Kitchen(Reading)`), and any number of places read it (`on: in kitchen`,
`kitchen.len`). A stage that sent into a topic of its own now just sends: its `sent` is that
topic, and the next stage reads it (`on: in doubler.sent`). A reader of several senders lists
them (`on: (in a.sent) | (in b.sent)`) and steps in the order the events happened, by their
`place`.

#### Costs

- **Renaming changes paths.** Renaming `plus` to `add` changes `In::CounterPlus` to
  `In::CounterAdd` (the Rust that uses it stops compiling, the failure wanted) and the button's
  `data-at` (a page open across a deploy sends clicks to a path that is gone: dropped, and the
  host reloads a page whose version changed). Renaming a kind changes its tag. Today's `id` is
  shown by the same paths, so this is not new; what is new is that every place has one.
- **Moving a definition to another container** changes the path of every value made there: they
  are new values, with no events (React remounts a component moved to another parent the same
  way). Moving where a value is *shown* costs nothing.
- **Saved state is by path.** A program that keeps state across versions (a saved session, a
  database of past events) needs a map from old paths to new when it renames or moves; it is data
  the program writes, not designed here.
- **The kinds rule** needs one prelude set and a rule over the program's paths. `Bump: {}`
  written without `Event` is every struct; the compiler warns when two definitions of a choice are
  one set ("`Bump` and `Toggle` are the same set: narrow `Event`").
- **Definitions do not take events** (question 136 B): a place used both to make values and
  as a value runs as itself too; a lint says so.
- **No program can compare identities.** Where one did (the library's routing, `a.id == b.id`),
  it reads a place or compares data instead (a todo's `n`).

### 10.6 The generated Rust

What changes is only where events come from; the shape is the one `events/page.rs` already
targets:

- **`In` by the path of the place the event comes to**, carrying `graph_html`'s type of the
  kind: `In::CounterPlus(Click)`, `In::TodosRowsBox(u64, Change)` for `todos.rows[n].box`, the
  `u64` the row's place `n`; `In::Kitchen(Reading)` for a topic. A value that lists `in
  plus.events` is stepped in that arm too.
- **The state by path**: `App { left: Counter, right: Counter }`; rows a `BTreeMap<u64, Row>`
  keyed by the row's place, a deleted row dropped.
- **A kind is a Rust struct named from its path** (`Bump`, `syntax.Op` as `SyntaxOp`); its tag is
  not stored: a choice of kinds is an `enum`, the variant the tag.
- **A door is one method of `Outputs`**, with an `enum` of what it carries: `trait Outputs { fn
  pager(&mut self, e: Pager); }`, `enum Pager { TooHot(TooHot), Cooled(Cooled) }`, one channel
  per service as a Rust programmer passes them.
- **`LISTEN`**: one entry per element and kind, with the tests of its narrowing (`only: &[("key",
  &["Enter"])]`) and the fields read; nothing else leaves the browser.
- **`browser`** is a `match (at, event)` from the `data-at` paths to `In`, then `handle`.
- **The page's ids** are the program's data: `id="todo-4"`, addressed `At::Id("todo-4")`.
- **`Init` is `App::new`**; the start arm of each `match latest` is what `new` writes.
- New generator rule needed by the counter: **counts read only as their difference are kept as
  one number** (`plus.events.len - minus.events.len` is one `i64`, as a Rust programmer writes
  it), found by the keep policy, not by names.

The counter of 10.2 (minus and plus), as it should compile:

```rust
pub enum In { CounterMinus(Click), CounterPlus(Click), Connected(Connected) }
pub struct App { counter_count: i64 }         // plus.events.len - minus.events.len
const COUNTER_TEXT: [At; 3] = [At::Place(0), At::Place(1), At::Place(0)];   // the span's text

impl App {
    pub const fn new() -> Self { Self { counter_count: 0 } }     // Init
    pub fn handle(&mut self, e: In, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        match e {
            In::CounterMinus(_) => self.counter_count -= 1,
            In::CounterPlus(_) => self.counter_count += 1,
            In::Connected(_) => return browser(&[], Command::Insertion { at: PAGE.to_vec(), html: self.page_html() }),
        }
        browser(&[], Command::TextChange { at: COUNTER_TEXT.to_vec(), text: self.counter_count.to_string() });
    }
}

impl<O: Outputs> BrowserApp<O> for App {
    const LISTEN: &'static [Listen] = &[
        Listen { at: &[Some(COUNTER), Some(MINUS)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(COUNTER), Some(PLUS)], kind: "Click", only: &[], fields: &[] },
    ];
    fn browser(&mut self, at: &[Step], event: BrowserEvent, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        let e = match (at, event) {
            ([CONNECTED], BrowserEvent::Connected(c)) => In::Connected(c),
            ([COUNTER, MINUS], BrowserEvent::Click(c)) => In::CounterMinus(c),
            ([COUNTER, PLUS], BrowserEvent::Click(c)) => In::CounterPlus(c),
            _ => return,
        };
        self.handle(e, commands, out);
    }
}
```

The todo list of 10.7 compiles as `events/page.rs` does today (`In::TodosEntry(KeyDown)`,
`In::TodosRowsBox(u64, Change)`, `In::TodosRowsRemove(u64, Click)`; a `BTreeMap<u64, Row>` of
`{ words: String, done: bool }` keyed by the row's place, and the next place; a deleted row
dropped, and taken out by `FadeOut` at its id `todo-n`). The page shows that Rust in full.

### 10.7 The seven programs

```graph
// 1. A button that counts its own clicks
Clicks: button: {
    on: Click, count: events.len,
    class: ["btn"], type_: "button",
    children: [f"{count} clicks"],
};
clicks: Clicks: {};

// 2. A counter: the counter of 10.2 (minus and plus)
counter: Counter: {};

// 3. A text box that saves on Enter
Notes: div: {
    box:   input: { on: KeyDown: { key: "Enter" }, placeholder: "Write, then Enter" },
    saved: match box.latest { _: Init => "", k: KeyDown => k.value },
    children: [box, p: { children: [saved] }],
};
notes: Notes: {};

// 4. A todo list with rows
Row: li: {
    n:       Int,
    words:   Str,
    box:     input: { on: Change, type_: "checkbox", checked: done },
    remove:  button: { on: Click, class: ["btn", "btn-ghost", "btn-sm"], children: ["×"] },
    done:    box.events.len % 2 == 1,
    deleted: remove.events.len > 0,
    id:      f"todo-{n}",
    on_removed: FadeOut: { ms: 200 },
    children: [box, span: { children: [words] }, remove],
};
Todos: div: {
    entry: input: { on: KeyDown: { key: "Enter" }, placeholder: "What needs doing?" },
    rows:  [Row: { n, words: k.value } for [n, k] in entry.events.reversed.enumerated],
    kept:  [r for r: { deleted: false } in rows],
    children: [entry, ul: { children: kept }],
};
todos: Todos: {};

// 5. A component used twice
left:  Counter: {};
right: Counter: {};          // left.plus and right.plus: two buttons, two counts

// 6. A daisyUI card
milk: { ..card, heading: "Milk",
    content: [p: { children: ["2 litres, ", b: { children: ["whole"] }] }],
    actions: [{ ..btn, color: "primary", children: ["Buy"] }] };

// 7. A page
page: BrowserPage: { children: [
    h1: { class: ["text-3xl"], children: ["Shopping"] },
    milk, todos,
    p: { children: ["Made with ", Html: t"<i>care</i>"] },
] };
```

### 10.8 Migration: size and order

Counted on `book-implementation-wip`, 2026-12-01, outside `target/` and vendored files.

| What changes | Programs (`.graph`, `.notebook`) | Book | Rust (tests' programs, targets, walks) | Notes (history, stay) |
| --- | --- | --- | --- | --- |
| `view:` lines | 141 (98 + 43, in 34 files) | 14 | 108 (41 files) | 51 |
| `on…` fields | 90 (52 in 14 `.graph` files + 38) | 9 | 34 (31 in programs, 3 Rust lookups) | 17 |
| `Component:` narrowings | 97 | 10 | 42 | 24 |
| `BrowserPage:` | 26 | 2 | 15 | 11 |
| `body:` to `children:` | about 324 | 52 | about 300 (some are not HTML) | — |
| attributes outside HTML's table into `attrs` (`hx_…`, `data_…`, `aria_…`) | most of the htmx examples | — | — | — |
| component fields renamed where they meet the table (`card`'s `title`, `size` on input-based components) | about 10 | a few | — | — |
| `class:` texts into lists | 130 | — | — | — |
| `receive:` to `on:` | 103 | 33 | 130 | — |
| `received` to `events` | 169 | 52 | 201 | — |
| `history[1]` to `previous` | 57 | 24 | 52 | — |
| `{ id }` and `id,` (a kind gets `Event:`, a value `{}` or nothing) | 387 (58 files) | 135 | 494 | 189 |
| `id[k]` (gone: a row's place is its key) | 17 | 20 | 85 | 49 |
| `to:` on events (gone: read, or a door) | about 160 | about 45 | most of the programs' | — |
| `Entity` (to `Outside`, or gone) | 32 | — | — | — |

The `on…` fields by name: 124 `onclick`, 17 `onsubmit`, 6 `oninput`, 3 `onkeydown`, 3
`onfocusout`, 3 `ondblclick` (156 in all, notes included). Each becomes an element with an `on`,
and the value that cared reads it or lists it with `in`; where the program's own kind is still
wanted (a dialog telling its page), a `sends` read by the other side.

Order (each step leaves the tiers green):

1. **The names and `Init`** (question 135), alone: `events.graph`, the evaluator's protocol
   (`inputs.rs`, `events.rs`), the generator and the host; every program by a mechanical
   rename; the `None =>` start arms become `_: Init =>`. Builds with question 128's marks.
2. **Identity by path** (question 136): `Kind` and its rule in the prelude, `Event: Kind`;
   kinds rewritten `Name: Event: { … }`; `id`, `id[k]`, `Id`, `Entity` and `to` removed from the
   evaluator (`E-ID-KEY`, the depth rule) and the library; doors (`Outside`); which places take
   events decided by reads; `W-PLACE-MOVES`. The book's Identity and Sameness pages rewritten.
3. **`html.graph`**: the generated tables of attributes and events, and the command that makes
   them; `Element` with `children`, the known attributes and `attrs`; the browser kinds flattened;
   `Component`, `view`, `NotAttr`, `handler_fields`, `shown_of`, the keyed-row helpers and the
   view arms go; the diff by HTML `id`, with `Move` across the page; the daisyUI components
   rewritten as elements; `BrowserPage` and `frame`/`document`.
4. **The Rust walks**: the host's two walks and the page lowering lose `view`; the `on…`
   lookups go; `Step::Id`.
5. **The codegen targets first** (`events/page.rs`, `todomvc.rs`, `events_page.rs`), then the
   generator to match.
6. **The programs**: the event notebooks (11, then regenerate their `.graph`), TodoMVC, the
   board, `crates/graph/examples/state`, the demo, the tests' inline programs.
7. **The book**: the page chapter (`the-component.md` becomes "A component is an element"),
   `html-as-values`, `components-and-styles`, `passing-it-down`, `giving-the-database-once`,
   `state/the-page.md`, `style.md`; the State chapter's names; Identity, Sameness and brands,
   Handlers and topics.

### 10.9 Decisions

Settled here by recommendation (each can be revisited; none is the designer's alone):

1. **A component is the element it narrows**, not a custom element around it. *This departs
   from "literal custom elements"*: a `<todo-row>` around an `<li>` adds a node per component,
   breaks HTML's content rules (`ul` holds only `li`; inside `table`, `tbody` and `tr` the HTML
   parser moves an unknown element out of the table when the page is put in as text, as every
   `Insertion` is), breaks daisyUI's styles that select children (`.menu > li`), shows inline
   by default, and a `<save-button>` with no `<button>` in it is not focusable or pressed with
   the keyboard. It would solve one thing the narrowed element does not (the user's `class` and
   the component's would sit on two nodes); `more_classes` does that at the cost of a name. A
   custom element is written when wanted: `element: "todo-row"`.
2. **No `Component` set and no `EventHandler:` in a component's head**: every element is an
   `EventHandler` (2026-11-30), and a component is an element with fields of its own, so both
   would add nothing.
3. **`children` on every element**, a node or a list.
4. **Well-known attributes at the top level, typed by the generated table; the rest in `attrs`**
   (the designer's, revising question 133's "only in `attrs` and `class`"). `class` is a list of
   texts; `on_removed` stays a field.
5. **Classes a user adds to a styled component go in `more_classes`.** *A departure if "you'd
   put them in class" meant the user's classes*: a copy that writes `class` replaces the
   component's own. The alternative is to write the classes outright, as daisyUI's own pages
   do: `button: { class: ["btn", "btn-primary", "w-full"] }`.
6. **A component's parts are fields** (`card`'s `title`, `content`, `actions`), its `children`
   worked out from them.
7. **A browser event goes to the innermost element around its node that takes its kind, and no
   further.**
8. **A value steps on an element's events by listing them with `in`**: `on: (in plus.events) |
   (in reset.events)`. *An extension of "an element lists the events it receives"*: the holder
   lists them too. Browser events carry no `target`.
9. **Browser events are flat** (`x`, `y`, `value`, `checked`, `key`).
10. **`Init` is not among `events`.** *A small departure from "the first event is always
    `Init`"*: it is `latest` at the first step, but `events` holds what happened, so
    `events.len` counts clicks.
11. **Braces make, a name reads.** A value's identity is the path where its braces are written;
    a name or a path reads a value made elsewhere; a copy makes. `left: Counter: {}` makes one;
    `left: Counter;` is the definition itself (a lint).
12. **Identity is not in the value**: `==` compares values; nothing compares identities.
13. **A row made by a `for` is at its place in the list made**; `W-PLACE-MOVES` when the members
    of a list that can lose or reorder members take events.
14. **The page's diff matches elements by HTML's `id` attribute**, made by the program from a
    handle it has, unique on the page; a moved id is a `Move` anywhere on the page. *Follows the
    designer's "use id for html"*; the alternative is a field `key` written `data-key`, as
    today, which leaves HTML's `id` alone but invents a second name for the same uniqueness.
15. **`to` goes**: inside the program the value that cares reads (`in x.sent`); a test hands
    events in at a path.
16. **Topics are places Rust fills**; a sender's `sent` is its own topic.

The designer's (OPEN_QUESTIONS):

- **Question 134: one way to make events.** Recommended: A, everything through `on` and
  `sends`.
- **Question 135: the names of a handler's fields, and `Init`.** Recommended: `on`, `latest`,
  `events`, `previous`, `sends`, `sent`; `Init: Event: {}` in `events.graph`.
- **Question 136: identity with no `id`.** Recommended: A, a kind is a definition whose braces
  narrow `Kind` (`Bump: Event: {}`); B, a place used only to make others takes no events; C, a
  door lists the kinds it carries out (`pager: Outside: { on: TooHot | Cooled }`).
