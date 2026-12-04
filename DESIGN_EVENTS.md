# Events In, Events Out: the design as built

Approved by the designer, 2026-11-27; settled again on 2026-11-28 ("Events In, Events Out", the
page of 2026-11-28: one type for anything that handles events, `EventHandler`, with a plain
list in and a plain list out). This file is the design as built on branch `he-core`; where it
and the book or the build differ, this file is the newer decision.

Decided on 2026-11-28 (designer): `EventHandler` (first `HandleEvents`) is the one type that
handles events; a handler writes `receive` and `send`, the library keeps `received`, `sent`,
`steps` and `history`; rates sit on the handler and apply to `received`; a value is watched
with the library's kind `Changed` in a `receive`; an `id` is identity only, and only a value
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
| state | `history[1]`, the handler one event ago; `Recurrence`, a value step by step over any list |
| sending | `send`: what this step sends (an event, `None`, a list); `sent`, every event sent, newest first |
| watching | `Changed: { watched: value }` in `receive`: a step each time the value
changed |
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
/// Where an event goes: a value with an identity (into its `received`), or a list of events
/// itself (a topic).
Address: Entity | [Event; _];

// ---- a value that handles events
EventHandler: h: {
    received: [Event; _],                       // the input: nobody narrows it
    rates:    [[ms for ["quiet", ms] in h], [ms for ["at_most", ms] in h], [n for ["in_groups_of", n] in h]],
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
    sent:     match [x for ["send", x] in h] {    // `send` is present only when written
        []           => [],
        [many: List] => [..many, ..(match history[1] { None => [], b => b.sent })],
        [None]       => match history[1] { None => [], b => b.sent },
        [one]        => [one, ..(match history[1] { None => [], b => b.sent })],
    },
    history:  [{ ..h, steps: ^steps[k..] } for k in 0..steps.len + 1],
};

// ---- watching a value
/// The kind a handler hears to watch a value, by narrowing `watched` in its `receive`.
Changed: { id, watched: _, old: _, new: _ };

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
// ---- the outside world: values that live outside the program, asked, never read
// (OPEN_QUESTIONS 140, 141, 165; book, "The outside world")
files:   Entity: { id, read[…], read_lines[…], write[…] };  // ReadFile, ReadLines, WriteFile; OpenFile
env:     Entity: { id, get[…] };                          // EnvGet; EnvWatch
args:    Entity: { id, get };                             // ArgsGet
clock:   Entity: { id };    // StartTimer, StopTimer, After; Ticks go back to whoever asked
Tick:    { id };
TickRequest:   { id, ms: Int64 }; // one Tick, ms from now; a new TickRequest from the same sender replaces it
browser: Entity: { id };    // Patch: the page's commands
// the answers: Opened, Chunk, Line, Ended, Written, Found, Arguments, Failed: { reason, message };
// the folds FileText, FileLines; held while part of the program, let go by their `closing`:
// OpenFile, EnvWatch
```

The page library (`html.graph`) adds `BrowserPage` (section 6), the topic `connected` with its
kind `Connected: { id, conn: Id }`, and the commands.

## 3. Names, and why

| Name | Why |
| --- | --- |
| `Event` | What everyone calls something that happened. Sent, it carries its `to`. |
| `id`, `Id` | One concept for "unique": `id` is unique to where it is written, `Id` is every id. An id is identity only. |
| `Entity` | One particular value, with an identity of its own. It adds identity and nothing else; one nobody handles is outside the program. |
| `EventHandler` | What it is: a value that handles events. One type for all of them (first `HandleEvents`, renamed by the designer, 2026-11-28). |
| `receive`, `send` | What the handler writes: what it hears, what this step sends. Verbs, as the handler says them. |
| `received`, `sent` | What the library keeps: every event heard and sent, newest first. Past tense of the same words: what was received, what was sent. |
| input | `received` when nobody narrows it: the runtime narrows such a list to the events sent to the handler. |
| topic | A list of events made at a statement, nobody narrows it: `notices: [Notice; _]`. |
| `steps`, `history` | What a handler steps over (`received`, or what its rate leaves), and the handler after each step, newest first. |
| `Changed` | What it says: a value changed, with `watched`, `old` and `new`. An ordinary kind of the library. |
| `Recurrence` | A value defined step by step from its earlier steps, over any list. |
| `place` | Where an event is in the whole run: given as it arrives, never changes. |

Gone, and why:

- **`EventMapping`** (`each`, `event`, `send`): an `EventHandler` whose `received` is
  narrowed to that list; its rates are the same fields on `EventHandler`.
- **`EventOnChange`** (`value`, `was`, `becomes`, `send`): inside a handler, `match
  [history[1].x, x]` in its `send`; watching a value, `Changed: { watched: value }` in a handler's
  `receive`, with "which changes matter" as patterns in `send`.
- **`Start`, `start`**: the `None` arm of `receive`; each handler looks once before any event.
- **`runs`, `RunDone`**: the runtime looks at watched values once everything is handled, with
  no topic of its own; there is no global clock of runs.
- **A handler's input as any list nobody narrows** (`{ id, steps: [X; _] }`): an id alone is
  identity, not listening; only an `EventHandler` takes events.
- **"An event with no `to` goes into the nearest handler"**: it goes outside; a handler that
  sends to itself names itself.
- Earlier still: the global `events` map, `Receiver`, `listens_to`, `Sender`, `events_out`,
  `emitted`, `Machine`, `Init`, `before`, `on`, `states`.

## 4. Identity

One concept: **`id` is a value unique to where it is written**, `Id` is every id in the
program, and `{ id }` is short for `{ id: id }`.

```graph
OnClick: { id, x: Int32 };      // on a definition: one id, shared by every OnClick: a kind
front_door: Door: { id };       // on an instance: its own id: one door
rows: [Row: { id: id[a.place], title: a.title } for a in adds];   // in a for: one per key you give
```

- **Kinds and particular values are the same idea**, written in different places. A kind with
  no other fields is still a struct (`Increment: { id }`), so it can be sent.
- **In a `for`, you give the key.** A bare `id` inside a `for` would be one id for every member,
  so it does not build. Write `id[k]` with a key that stays with the member; an event's `place`
  is a good one.
- **An id is a path** from a statement through fields and keys: `front_door`, `todos → rows → 7`.
  For a handler it is also the address of its input. You never write a path out.
- **An id is identity only** (decided 2026-11-28). Only a value narrowed by `EventHandler`
  takes events; a plain `{ id, … }` takes nothing, and an event sent to it is the error
  `E-EVENTS-NOT-HANDLER`. An element too hears events only when narrowed by `EventHandler`.
- **A copy keeps its ids**: `front_door.history[1]` is the front door, one step ago.
- **Address a handler by writing it**: `to: counter`, `Toggle: { to: todos.rows.at[7] }`. A
  handler that sends to itself names itself (`to: bell`; in a definition with several
  instances, the value being defined: `Bell: b: EventHandler: { …, send: Ding: { to: b } }`).
  An event with no `to` goes outside, and a reply goes back to whoever sent the request.
- **Identity is not value equality.** The front door before and after a `Push` are not `==`, but
  they have the same identity. Only the library compares ids.
- **Identity is where a value is made.** A row built in another list has another path, so
  another id and an empty input. Make each value with an identity in one place and choose what
  to show by filtering.

## 5. State: `history`, and `Recurrence`

A value that follows from its own earlier value is a fold over the steps the handler takes. A
handler reads itself one step ago as `history[1]`, with a `None =>` arm for the start:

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
front_door.state         // now: the door itself is the current value
front_door.history[1]    // the door one step ago
front_door.history[-1]   // before any step
```

It reads as Haskell's `door (e : older) = step (door older) e`, with `receive` for `e` and
`history[1]` for the result over the older steps.

- **The start is `None`.** `receive` is `None` before any event, so a `None =>` arm says what
  each field starts as. There is no start event and no `Init`. `None` is written in the set,
  `receive: None | Push`, as `send` is an event or `None` (designer, 2026-11-28): narrowing
  only makes a set smaller, so a `receive: Push` leaves the start out, and a program holding
  such a handler does not start (`E-NEVER`: "write `receive: None | Push`"). In Rust, `None` is
  `App::new`, not a variant of `In`.
- **Patterns on `steps` work too**, with a base case for each history too short to go on:
  `count: match steps { [] => 0, [c, ..] => history[1].count + c.n }`.
- **`steps`, `received`, `sent` and `history` all count back from now.** Lists shown in the
  order the events came use `.reversed`.
- **A rule over lists that reads itself at the rest of its key** is the general
  step-by-step value over any list (`smoothed[rs: [Reading; _]]: match rs { [] => 20f64, [r,
  ..rest] => smoothed[rest] * 0.8 + r.value * 0.2 }`, read as `smoothed[kitchen]`): a filter
  over a topic, a fold over payments read from a file. It takes no events itself. (This was
  the library's `Recurrence`, gone since OPEN_QUESTIONS 144 (a), branch `recurrence-rust`.)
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
to it go in, the host adds to it by name, and it may be read from any number of places. Inputs
no handler owns (a sensor's readings, HTTP requests, browsers connecting) are topics.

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
| a value outside the program (an `Entity` nobody handles: `pager`, `clock`, `files`, `browser`, a client carried as data) | returned by `handle` | yes |
| nothing (no `to`) | outside, to the host | yes |

**Rates** (designer, 2026-11-28: on the handler, applying to `received`), each written only
when wanted: `quiet: 300` (once `received` has been quiet that many ms; `receive` the newest),
`at_most: 50` (at most one each that many ms, by the events' own `time_ms`), `in_groups_of:
10` (once each that many events; `receive` the group, newest first). One rate a handler.

**Watching a value.** A handler subscribes by putting a `Changed` with `watched` narrowed into its
`receive`:

```graph
alarm: EventHandler: { id, receive: None | (Changed: { watched: room.value > 30 }), send: match receive {
    Changed: { new: true }  => TooHot: { to: pager },
    Changed: { new: false } => Cooled: { to: pager },
    _                       => None,
} };
```

Once an event and everything it caused are handled, the runtime looks at each value watched,
and when it differs from what it was at the last look it adds `Changed: { watched, old, new }`
(plus any other fields the subscription narrowed, such as a page's `at`) to that handler's
`received`; `old` is `None` at the first look. **This is all the runtime provides
for watching: a step when a watched value changed, found by structure** (a `Changed` with `watched`
narrowed in a `receive`), never by names. Which changes matter are patterns in `send`. A
watcher has an input, so it needs an `id`. `A | B: { … }` reads as `(A | B): { … }`, so a
handler that hears its own events too writes `receive: None | Tick | (Changed: { watched: garage.state })`.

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

**When a step happens: three rules.**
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
nearest value with an identity around the element, which must be a handler.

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
timer:  EventHandler: { id, receive: None | Tick | (Changed: { watched: garage.state }), send: match receive {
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
A value shown on the page is a component: `Counter: EventHandler: Component: { …, view: … }`.

**12. An alarm when the room gets too hot.**
```graph
TooHot: { id }; Cooled: { id };
pager: Entity: { id };

alarm: EventHandler: { id, receive: None | (Changed: { watched: room.value > 30 }), send: match receive {
    Changed: { new: true }  => TooHot: { to: pager },
    Changed: { new: false } => Cooled: { to: pager },
    _                       => None,
} };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];                          // this program's topic holds door moves
door_log:  EventHandler: { id, receive: None | (Changed: { watched: front_door.state }), send: match receive {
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

**3. Nothing unwanted.** A handler has only what it writes and what `EventHandler` gives it. An
id alone gives nothing: identity is not listening. `send` is present only when written.

**4. A plain struct is the fold.** A handler's field is written as a list's `len` is: the value
after this step, from the value one step back, with a `None` arm for the start.

## 9. Known weaknesses, open questions, and work

### Weakness: equal values are one value

Two handlers equal in every field are the same value. Writing `{ id }` on each makes them two
values, each with an identity (and a handler that is sent events needs one anyway).

### Open

- **Order and loss.** The host must carry out the events it is handed in order and drop none.
- **Events nobody takes.** An event sent to a row that left is dropped. Proposal: send it out
  as `Unhandled: { event }` for the host to log.
- **Printing a handler.** A walk of a handler's fields meets `history`, `received` and `sent`;
  printing should show them only when asked.
- **Questions 118, 120, 122, 125** (the evaluator's floats, a field's inferred set, the event
  before any event, `receive`'s tie to `steps` written in the language): the designer's call.

### Decided along the way

- **A value with two lists of events**: gone with the rule that only an `EventHandler` takes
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
- **`sent` read back over several steps**: on the runtime, a handler's `sent` does not always
  hold what it sent at earlier steps (the thermostat's `sent` after a `TooHot` and then a
  `Cooled` shows only the `Cooled`; a `send` that reads `received.len` gives every earlier
  member the newest count, since a copy one step ago cuts `steps`, not `received`); to look
  into.
- **The keep policy** (what each reader keeps, dropping what can no longer matter) written like
  the optimizer passes, used by the runtime and the generator alike; `W-KEEPS-ALL`. Built in
  the evaluator for a handler's past (branch `keep-policy`): the runtime keeps of each step
  only the fields read of a copy in `history` (`history[1].done`, a walk of a history) and
  those that read one themselves (`sent`), found from the program's text; a copy one step ago
  works its other fields out from its steps where they are read (a value that reads the world
  sees it as it is now there, as a host's `history[1]` read already did). Not built: inputs
  kept by what is read of them (every event is kept), the policy as a pass, `W-KEEPS-ALL`.
  (Since built: the policy as a pass, `postlude.kept`/`postlude.past`, and `W-KEEPS-ALL`,
  branch `optimizer-passes`; inputs kept by what is read of them in the evaluator, branch
  `page-eval`, below.)

### Choices taken on branch `page-eval` (2026-12-01; every recommended path)

- **A field that cannot be decided where it is checked stops at once.** Reading a field
  through a struct first checks that every field of the struct has a value; a field of an
  element that reads its holder's field, which reads the element's events (`Row: { done_box:
  input: EventHandler: { checked: done, … }, done: done_box.received.len % 2 == 1 }`), meets
  `done` while `done` is being worked out. It was already "not decided there" (`outer_field`),
  but its work went on with `done` empty, and the element's HTML walked a list not known
  without end (`E-TOO-BIG`). Now it stops as soon as it meets such a field (a field of another
  struct, begun before the check: evaluator-internal `E-OUTER-BUSY`, never kept, never told).
  Nothing about the meaning changed: the field was thrown away before too.
- **A struct whose own `id` is `id[k]` is at the place that id names** (`todos → rows → 3`), so
  the values with an identity inside it are at its fields (`todos → rows → 3 → done_box`), as a
  statement's are at its own (book, "Identity": an id is a path). An event into a handler
  inside a row made while running reaches that handler, not the row.
- **An identity inside a definition is one per value of it.** A literal that writes a bare
  `id` in a field's braces mentions its place: two values of `Row` made at two places are not
  one value (they were twins: both rows' `remove` had the first row's id). `id[k]` is keyed by
  its key and does not count.
- **An element's attributes are in the order of their names** (`html.graph` walks the
  element's fields so): `<input checked data-at="…" type="checkbox">`. The page target
  (`events/page.rs`) wrote `data-at type checked`; target first, then the generator sorts the
  names (the address goes where `receive` is).
- **Inputs are kept by what is read of them** (DESIGN §5 "What is kept", in the evaluator). The
  runtime gives a handler's input; when nothing reads more of it than its newest few members
  and its length, each older member is let go of: kept as an event of its kind (`id`) at its
  `place`, every other field the set it is in (`_`). What reads an input, found once from the
  text (`events.rs`, `Reads`): its field and the handler's fields worked out from it (found
  from the library's literal: `steps`, `history`, `sent`, …); a read is bounded when it is
  `.len`, `[n]` with `n` written (`history[1].done`) or a `match` whose arms are list patterns
  with no name for the rest. Any other read in a literal's braces keeps every event for the
  handlers made with it (TodoMVC's rows, which walk their `received`); an unbounded field read
  in the program's own text (`row.received`) keeps every event for every handler; a handler
  with a rate keeps every event. The newest `2 × depth + 4` are kept (`depth` the deepest
  bounded read: a step, its copies one and two steps ago, the events of one round). Chosen over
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
- **An input already given is what the runtime gives** before what its handler hears is worked
  out again (`given_input`): the page's `received` asked `None | in parts` each round, which
  worked the parts out as sets not known (1,800 terms a round on TodoMVC).
- **The runtime's walk for values with an identity passes over the lists of an input**
  (`received`, `steps`, `history`, `sent`: events and copies, which hold no value with an
  identity that the program makes).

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
  _: Destroy, ..] or [s for s: SaveEdit in received for keep in …].len > 0`). It was `words == ""`,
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

## 10. Components are elements; which events a value takes; identity by path

Design pass, 2026-12-01; rewritten the same day to say only what the designer has decided, with
the open choices shown as open.

**Built (branch `components`, 2026-12-03): components as the elements they narrow (10.1, 10.4).**
The open parts were settled while building (OPEN_QUESTIONS 133, "Settled while building"):

- **One way an event finds its taker.** An event goes to its `to`; with none, to the nearest
  value around the place it was made whose `match event` takes it; with none, out to Rust. The
  browser makes its events at the element it reports (the element itself first, then the
  values around it on the page); a value makes its own only with `send`, and they go, likewise,
  to the nearest value around it in the program. No `on…` field; simple cases make no event (an
  element takes its own clicks, or a value around takes them as they pass up, and others read
  its fields).
- **A component is the element it narrows**; a custom element only when its tag is written.
- **The table of attributes** is generated from the WHATWG index into `html.graph`
  (`cargo graph html-attributes`, checked by a test), with `role` (ARIA in HTML) and
  `focusin`/`focusout` (UI Events) beside it; `htmx.graph` adds htmx's.
- **Row keys** are the element's `key` (written `data-key`), page data made from a handle; not
  HTML's `id`, while `id` is still the language's identity (a departure, with reasons).
- **Identity in lists**: a component made in a list is at its place; until 136, `id[k]`.

What follows is the design as it was written before building; where the build differs, the
list above and 10.1–10.5's notes say so.

Not built (as first written). This section collects the designer's decisions of 2026-12-01 (OPEN_QUESTIONS 133 and
its notes, 135's direction, 137, and the newest note of 134), given as a direction, not as fixed
rules. What is still open is marked **open**, with the designer's own options; a recommendation
is marked *recommended* and is not a decision. The page `web-components.html` ("Components and
Events") says the same for reading cold.

An earlier version of this section built an events model the designer never asked for: an `on`
field listing the browser's events on each element, a holder listing another element's events
with `in plus.events`, values reading another element's events (`plus.events.len`), and doors
(`Outside`) for events leaving the program. It is withdrawn (OPEN_QUESTIONS 134, "The designer's
own framing"), and nothing below depends on it.

**Decided, as a direction:**

- A component is the element it narrows (`Row: li: { … }`): a literal web component. No `view`,
  no `Component` set.
- What is inside an element is `inner`: a text, one element, or a list (lists inside are
  flattened). It replaces `body` and `children`; `body` is only the name of the `<body>` element.
- Well-known HTML attributes are top-level fields of the element, typed by a table in
  `html.graph` generated from the standard. Unknown attributes go in `x_attrs`. A library such as
  `htmx.graph` adds its attributes to the table, so they are written at the top level. A
  component's own fields are in no table and are never written out.
- Bold and italic are elements (`i: { inner: "care" }`). A markup template may come later.
  Direct HTML is an escape hatch for trusted markup.
- An f-string is a `Template { template, values, value }` that keeps its holes; `f"…"` goes;
  an element's markup is `Html: f"<{element}…>{inner}</{element}>"` (question 137).
- There is no single model: state stays with each handler.
- One place where a value's events are said, never duplicated: the kinds its `match event`
  names (question 134, option 3; built, 10.2).
- The names `event`, `events`, `state`, `states`; `Init` is the first event; a bare kind in a
  pattern is matched as that set (10.3).
- Identity is the path where a value is made; there is no `id`. Braces make a value; a name
  reads one. Rows made by a `for` are at their place in the list. A row that moves is matched by
  the page's diff through HTML's `id` attribute, which the program makes from a handle it has:
  page data, not identity (10.5).

**Open:** which definitions are kinds and which places take events (question 136 A and B, 10.5,
with recommendations). Decided since: which events a value takes (question 134: option 3,
built, 10.2); `to` stays, and an event with no `to` goes out to Rust (136 C).

Examples that need events are written in option 3 of question 134 (no list: the events are worked
out from the kinds the `match` names), decided by the designer on 2026-12-02 and built. In them a value takes the events that happen to it, and others read its
fields; nothing reads another value's events.

### 10.1 What a component is

**A component is the HTML element it narrows** (decided). `Row: li: { … }` is an `li`: what the
program holds is what the page shows, one element per component, and the narrowed element's tag
is its tag. There is no `view`, no second value and no `Component` set.

```graph
Row: li: {
    words: Str,                  // the row's own: in no table, never written out
    done:  Bool,
    class: match done { true => ["done"], false => [] },
    inner: words,
};
// { ..Row, words: "milk", done: true } is <li class="done">milk</li>
```

*Recommended:* nothing works a tag out from the component's name (a rule over spelling); a
program that wants a custom element writes its tag: `TodoRow: Element: { element: "todo-row" }`.
A `<todo-row>` around every `li` would add a node per component to every path, break HTML's
content rules (`ul` holds only `li`; inside a table the parser moves an unknown element out),
stop daisyUI's child selectors (`.menu > li`), and leave a `<save-button>` with no `<button>` in
it unfocusable.

**An element's fields** (decided; the designer: "ok yeah attrs: for the unknown properties sounds
fine, with the well known ones at top level, with defined types/properties", and "it could be
x-attrs: {} and then we could have a htmx library which pulls it up to the top"):

- `element` is its tag; `inner` what is inside: a text, one element or a list, lists inside
  flattened, so `inner: "Save"` and `inner: ["Save"]` are one page.
- A field whose name `html.graph`'s table of well-known attributes lists for that element (the
  global ones such as `id`, `class`, `title`, `hidden`, and the element's own, such as `input`'s
  `placeholder`, `value`, `type`) is written as that attribute, and must fit the set the table
  gives it (`placeholder: Str`, `tabindex: Int32`, a Boolean attribute `Bool`, `type` its
  keywords).
- Attributes no library knows (`data-*`, `aria-*`, a custom element's own) go in `x_attrs`,
  named as today (`data_row` is `data-row`).
- A library adds to the table: an `htmx.graph` adds htmx's attributes with their sets, so a
  program that includes it writes `button: { hx_post: "/save" }` at the top level. How a library
  adds to the table is for the build.
- Every other field is the component's own and is never written out: `color`, `done`, `words`
  cannot leak. `NotAttr`, `handler_fields`, the `receive` → `hears` arm of `attributes_of`, `attrs`
  (now `x_attrs`) and `body` as a field go. The `key` field goes too (10.5).
- The cost: a component's own field named like an attribute its element knows is written out (a
  card's `title` would be a tooltip), so it takes another name (`heading`); a lint says when a
  component's field meets the table.

*Recommended, the tables' source:* data in the language, generated once from MDN's
`browser-compat-data` (`html.elements.*`, `html.global_attributes`) checked against the WHATWG
standard's attribute index, and regenerated by a `cargo graph` command as the tree-sitter grammar
is. The same sources with W3C's `@webref/events` and `@webref/elements` say which browser events
reach which element; how a program uses that depends on question 134. Roughly 110 elements,
about 30 global attributes, about 250 element and attribute pairs, about 85 events. A misspelt
attribute gets a lint.

```graph
// html.graph (sketch): one kind of HTML value
Element: {
    element: Str,                  // the tag
    known:   global_attributes,    // data, from the generated table: names and their sets
    x_attrs: {},                   // attributes no library knows
    inner:   _,                    // a text, one element, or a list of them
};
// its markup is a template (question 137):
//     Html: f"<{element}{attributes}>{inner}</{element}>"
// where `attributes` writes the fields `known` names, then x_attrs
li:    Element: { element: "li" };
input: Element: { element: "input", known: { ..global_attributes, ..input_attributes } };
```

**Styled components** (*recommended*). A daisyUI component is the element it styles; its own
fields work out its `class`, a list of texts (written in order, the empty ones left out). Classes
a user adds go in `more_classes`, since a copy that writes `class` replaces the field whole:

```graph
btn: button: {
    color: "default", size: "md", look: "default", more_classes: [],
    color is Color: true, size is Size: true, look is Look: true,
    class: ["btn",
        (variant: { name: "btn", choice: color }).class,
        (variant: { name: "btn", choice: size }).class,
        (variant: { name: "btn", choice: look }).class,
        ..more_classes],
};
// with include "htmx.graph", hx_post is well known; without it, x_attrs: { hx_post: "/save" }
save: { ..btn, color: "primary", more_classes: ["w-full"], hx_post: "/save", inner: "Save" };
// <button class="btn btn-primary w-full" hx-post="/save">Save</button>
```

A component with parts of its own names them as fields, as a web component names its slots, and
works its `inner` out from them:

```graph
card: div: {
    heading: "", content: [], actions: [], more_classes: [],
    class: ["card", "bg-base-100", "shadow-sm", ..more_classes],
    inner: div: { class: ["card-body"], inner: [
        match heading { "" => [], _ => h2: { class: ["card-title"], inner: heading } },
        content,
        match actions { [] => [], _ => div: { class: ["card-actions", "justify-end"], inner: actions } },
    ] },
};
```

**Markup** (decided). Bold and italic are elements: `p: { inner: ["Made with ", i: { inner:
"care" }] }`. A markup template written in the language (`md"made with *care*"`) may come later.
Direct HTML, `Html: f"<i>{word}</i>"`, is an escape hatch for trusted markup: `Html` is a
`Template` that escapes each hole by its kind. `f"Hello {name}"` is `{ template: "Hello {}",
values: [name], value: … }`; where a `Str` is wanted it gives its `value`. In Rust, a template
only its `value` is read of is `format!`.

### 10.2 Which events a value takes (decided: question 134, option 3; built)

Today a value's events come two ways: a handler lists the kinds it takes in `receives`, and an
element makes an event with a field named after the browser's (`button: { onclick: Bump }`). The
designer: "I said no 'onclick' or such, that there's one place where we list the events we're
sensitive to, instead of duplicating it."

**Final:** one place, never duplicated. The designer's options, on one example (a button that
counts its clicks and goes back to 0 on `Reset`, the program's own event):

```graph
Reset: Event: {};

// 1. `onclick: Click`, typed, and narrowed to make the program's own event (`onclick: Bump`);
//    HTML elements take a default set (Init | Click | … | Event), so Reset still reaches it
Clicks: button: {
    onclick: Click,
    count:   match event { Init => 0, Click => state.count + 1, Reset => 0 },
    inner:   f"{count} clicks",
};

// 2. one `receives:` list of every event the value matches against
Clicks: button: {
    receives: Init | Click | Reset,
    count:    match event { Init => 0, Click => state.count + 1, Reset => 0 },
    inner:    f"{count} clicks",
};

// 3. no list: the compiler works the events out from the kinds the patterns name
Clicks: button: {
    count: match event { Init => 0, Click => state.count + 1, Reset => 0 },
    inner: f"{count} clicks",
};
// takes Init | Click | Reset: what the browser forwards and what can be sent to it.
// A value that reads events without matching names them by the field's set: events: [Click; _]
```

4. Something else.

**Decided by the designer (2026-12-02): 3** ("Lets do match for events"). It is the only option
where the events are named in exactly one place, and the same idea as implied dependencies:
what you match is what you take. A bare name in an event `match` that names no kind is an
error, not a new name.

**Built (branch `events-by-match`, 2026-12-02).** `receive` is gone from `events.graph` and
from every program; the rules, as built:

- **What a value takes** is the union of the sets the arms of its `match event`s name, at any
  depth of its braces but not inside braces that take events of their own (a handler made
  inside it, `answer: EventHandler: { … }`, whose `event` is its own): `Click`, a kind narrowed
  (`k: KeyDown: { key: "Enter" }` takes only those keys, and the browser is asked for only
  those: `LISTEN`'s `only`), a choice (`e: Push | Lock | Unlock => …`), a watch (`c: Changed:
  { watched: too_hot }`). `_` and `Init` name nothing it takes. `graph_compiler::book::takes` finds
  the arms in the text, for the evaluator (`inputs.rs`, `hearing`) and the generator
  (`events.rs`, `takes`) alike. That set is what the runtime refuses others by
  (`E-EVENTS-REFUSED`), what the browser forwards, and the generator's `In` (a kind, or an
  `enum` named for the definition the arms are written in, `DoorEvent`).
- **A bare name in a `match event` is always read**: one that is no name in scope, or whose
  value holds no event, is `E-EVENT-KIND` ("`Rest` names no kind of event", with the nearest
  kind as help). The programs' `e =>` arms are `e: Push | Lock | Unlock =>` and the router's
  `e: Event =>`.
- **A value that reads its events without matching them** (`count: events.len`, a walk of
  `events`) says them as the set of its `events`: `events: [OnClick; _]`. That is then the one
  place: what it takes is that set's members, and a `match event` it also writes uses kinds of
  it (TodoMVC's `Todo` walks its events for its words and matches `event` for `done`, so it
  says all six kinds in `events` once). A value that steps over another list (`events:
  alarms`) takes what that list holds, as before. Decided here as the coordinator recommended.
- **Several `match event`s** take what they name together; each must still cover every event
  the value takes (`_ => state.label`), as any `match` must.
- **Watches**: `c: Changed: { watched: too_hot }` in an arm names that watch. In an arm the `watched` of
  a watch says which value is watched and is no test (a change is about the value as it was at
  its step, and the arm takes every change of it; `matching.rs`, `within_set`,
  `events::watch_in_pattern`); the other fields it narrows are tested (`new: true`). A value
  that watches two values tells their changes apart by a field each watch narrows (`which:
  "a"`, carried by each change as `at` is for the page's parts); two watches told apart by
  nothing are `E-EVENT-KIND`. The generator knows which watch it delivers (`watching`), so the
  arm's `watched` is decided when compiling there too.
- **Topics read with `in`**: `receive: in parts` (the page's watches) is the page's arm `c: in
  parts => …`: a set made of a list is its members, each a watch, so the arm names every part
  the page watches, and takes the change of each (its `watched` no test, its `at` and `part` tested,
  `matching.rs`, `watches_in_pattern`). Written as the set of `events` instead (`events: [in
  parts; _]`), the parts were worked out wherever `events` was, the thermostat's page read
  `hall` before its steps could be told apart, and Events 7 did not build. A value may still
  write `events: [in xs; _]`: its members are what it takes.
- **The library** writes `event: Init | in steps[0..1]`: `Init`, or the newest of its steps,
  whose members are the kinds it takes; the runtime narrows `event` at each step as before (to
  the newest step, `Init` before any). (Built on branch `events-by-match` as `Init | taken`, `taken: _` a
  value nobody narrows, because `Init | _` and `Init | Event` made TodoMVC's check 2.4 s against
  0.86 s. The cause, found on branch `events-cleanup`: a field whose statements read no name of
  the value is one the value is *given* (`field_is_given`), and the evaluator reads every given
  field wherever it asks whether a value's given fields are known (`kind_of_given`,
  `given_known`, the twins), so `event` written as a plain set was worked out, through
  `hearing`, at each of those. `Init | in steps[0..1]` says what it is drawn from, is no given
  field, and is as fast as `taken` was: TodoMVC's lint 1.14 → 1.05 s. Written `Init | in
  steps`, the keep policy (`Reads`) read every `match event` as a read of any step, and the
  things that match their events kept every event; the newest step written out is a read one
  deep, as `state` is two.)
- **Watches and `watched`** (OPEN_QUESTIONS 142): an arm's `watched` is still no test (the rule above).
  Testing it soundly needs a watch's identity decided when the program is written; the
  recommendation taken is a kind per watch, named by the program (`HotChanged: Changed: { watched:
  hot }`, arms naming `HotChanged: { new: true }`), not built yet: it changes generated Rust and
  wants question 136 A.
- **`to` stays** (136 C, corrected): `TooHot: { to: pager }` goes to the pager; an event with
  no `to` goes out to Rust.
- **Elements** (built on branch `components`): no `on…` field; an element takes the browser's
  events its `match event` names, and the host hands what the browser reports to the nearest
  `EventHandler` around the element (itself first) that takes it. (Before: `onclick: Bump`-style
  fields, handed to the nearest `EventHandler` around the element.) An element that
  is itself an `EventHandler` is written `hears` where its `events` field is (it was where
  `receive` was; the order of attributes changes only for one between `events` and
  `receive` in the alphabet). When elements become handlers (`on…` and components), an
  element's `onclick: Bump` maps onto this model as an arm: `match event { Click => … }` on the
  element itself, or the program's own kind its arm sends.

*Recommended, what a browser event holds:* its fields flat (no `target.value`), `x` and `y` from
the element's corner, only the fields a program reads crossing from the browser; a pattern that
narrows a kind (`k: KeyDown: { key: "Enter" }`) names that smaller set, so other keys need not
leave the browser.

```graph
Init:    Event: {};                                                 // events.graph
Click:   Event: { x: Int32, y: Int32, time_ms: Int64 };             // html.graph
Input:   Event: { value: Str, time_ms: Int64 };
Change:  Event: { value: Str, checked: Bool, time_ms: Int64 };
KeyDown: Event: { key: Str, value: Str, time_ms: Int64 };
Submit:  Event: { value: Str, time_ms: Int64 };                     // the form's first box
```

### 10.3 The names, and `Init` (decided, as a direction; built)

The designer: "I feel like the first event should always be Init", and "ok do event(s) and
state(s) for now as a direction".

| | this step | every step so far | was |
| --- | --- | --- | --- |
| the event | `event`: this step's, `Init` at the start | `events`: every event so far, `Init` not counted | `event` (`None` at the start), `received` |
| the value before it | `state`: the value before this event | `states`: all of those | `history[1]`, `history` |

```graph
count: match event { Init => 0, Click => state.count + 1 },
saved: match event { Init => "", k: KeyDown => k.value },
```

- `Init` is the first event, so the start value and the updates are one `match`; nobody writes
  `None |` in a set, and `None` keeps one meaning. `events.len` counts clicks, not the start. In
  Rust, `Init` is `App::new`.
- A bare kind in a pattern is matched as that set (`Init =>`, not `_: Init =>`); a name is
  written only where the event's fields are read (`k: KeyDown => k.value`).
- *Recommended:* `state` has no value at `Init`; an `Init` arm that reads it does not build.
- `sends` and `sent` (2026-11-30) are unchanged; where a sent event goes is open (10.5).
- Collisions: a component's own field named `state` (a US state in an address form) or `events`
  (a calendar's) meets these; it takes another name (`region`, `meetings`), and a lint catches it.

**Built (branch `handler-names`, 2026-12-02).** The choices made while building it:

- `events.graph` writes `Init: { id }` (a kind, as `Tick` is) and, in `EventHandler`,
  `event: Init | receive`. `receive` stays what the handler writes (the kinds it takes;
  question 134 is a later branch). `event` is an input the runtime narrows, as `receive` was
  under question 126 (a), but its set is now written in the language and narrowing never
  widens it: `Init` at the start, `steps[0]` at each step. `None` means only "nothing" again.
- `states[k]` is the handler `k + 1` steps ago, so `states[0]` is `state` (`state: match
  event { Init => None, _ => states[0] }`: written on `event`, so that where the steps are not
  known (a definition checked) an arm of a program's `match event` other than `Init` knows the
  step is there, and so `state`), `states.len` is `steps.len`, and `states[-1]` is the handler at `Init`, as
  `events[0]` is `event` after the start. The library writes `states` as copies given
  `^steps[k + 1..]` for `k in 0..steps.len` (a range of `steps.len` members, so a definition
  checked with its steps not known knows `states[0]` is there exactly when a step is);
  `history` stays a `Recurrence`'s (the value after each step, `history[0]` itself):
  a `Recurrence` takes no events and is not renamed.
- What reads one step back is found from the library's text, not from the names: a field that
  is one member of a list of copies where it is one (`state`, `states[0]`) is a copy, and a read of it is as deep
  as that member (each copy leaves out one step more than `k`, so `state` reads two members
  deep, as `history[1]` did). The generator reads `states[k]` as the `history[k + 1]` it lowered before;
  the generated Rust is the same but for names.
- The evaluator finds `Init` by its name, as it finds `None` and `Changed` until question 128's
  marks are built; the generator finds it as the kind `EventHandler`'s `event` names beside
  `receive`.
- A `match event` with no `Init` arm has no value at the start, so a program that holds such a
  handler does not start (the evaluator's error, and `cargo graph lint`'s). The special error
  that said to write `receive: None | …` is gone.
- Two changes to the evaluator came with `state` being a field, where `history[1]` was only
  ever read inside an arm: a field kept from before is, read inside an arm, what the arm's
  facts leave of it (`eval.rs`, `known_in_arm`: a choice on whether a step is there, decided);
  and a copy of a struct being checked (`state`, `{ ..h, steps: … }`) is not checked again
  field by field (`strict.rs`, `copy_of_checked`), as a member of `history` was not. A third
  came with `receive` being only the set written (it used to be the step's event too): a
  check of a page asks its `receive` (`in parts`), whose parts of an earlier round may have
  been let go of (`vol.rs`); such a field (`E-LET-GO`) is not decided by the check, as one
  not built yet is not, and the error comes where it is read (`strict.rs`).
- The tree view (the notebook's Values pane, `view.rs`) writes a copy of the struct it is
  opening, met inside it (`state`, a member of `states`), `Self`, as the hover card does
  (branch `handler-fix`): written in full, each copy's `state` was another copy, and the
  Events 7 thermostat with its topic given a value took past the worker's 1 GB and 15 s.
- Whether a `match`'s arms cover its value is now judged with what the arms around it say of
  lengths, as each arm's own test already was (`matching.rs`, `covered`): a copy one step ago,
  worked out inside the library's `match event`, has its own `send` checked there, and
  `_: Ping` is then known not to fit while `Init` is.
- A bare kind in a pattern already worked: a name in scope in a pattern is a test against its
  value (`[Closed, Push] => Open`), so `Init =>` is `_: Init =>`; a test says so.
- Programs whose own field was `state` (the doors, the garage) call it `status`; their Rust
  type is `Status`.

### 10.4 BrowserPage and the page's diff

```graph
page: BrowserPage: { inner: [h1: { inner: "Shopping" }, todos] };
```

- *Recommended:* the page is no element: it is the place the host shows its `inner` in, and
  every path on the page starts there. How the page takes the browser's events and sends its
  patches waits on question 134 and 136 C.
- *Recommended:* `frame` and `document` take what they show in `content`; their `title` is their
  own field.
- **The diff** walks `element`, the known attributes, `x_attrs`, `inner`, `on_removed`, and matches
  elements by their `key` (built: page data the program makes, written `data-key`; not HTML's
  `id`, OPEN_QUESTIONS 133 "Settled while building" 4), or the address of one that takes
  events (`data-at`). `shown_of`, the `view` arms of `nodes_of` and `plain_node`,
  `keyed_row`, `keyed_rows` and `NotAttr` go; "a row whose view is no one element" can no longer
  happen. The host's two walks (`graph-html/src/run.rs`, `commands.rs`) and the page lowering
  (`graph-codegen/src/events/page.rs`) lose their `view` arms.

### 10.5 Identity is the path; no `id`

The designer: "Can path be entirely identity? Like, everything is just nested structs, including
the program itself, the outermost program is a struct which holds a struct and so on. Each of
them has names." And: "What happens if we consider path identity and get rid of id?" Decided as
a direction: **a value's identity is the path where it is made, and there is no `id`.** `id`,
`id[k]`, `Id` and `to` go. Three parts are open (question 136 A, B, C).

**The program is one struct.** `graphlang.graph` holds the prelude, `main.graph` and the
postlude; each statement is a field of it. A value's **path** is the names, and keys in lists,
from the program down: `counter`, `counter.plus`, `todos.rows[4].box`. It tells two values apart,
names a clicked element to the browser (`data-at`), and names Rust's input.

**Braces make a value; a name reads one** (decided). A place makes a value when braces are
written there: `{ … }`, `Counter: { … }`, a copy `{ ..x, … }`, and each member a `for` makes. A
place that holds a name or a path reads a value made elsewhere and makes nothing. A field made
inside a definition's braces is made again in each value made from it, under that value's path.

```graph
// written in option 3 of question 134, the recommendation; not chosen yet
Tally: button: {
    count: match event { Init => 0, Click => state.count + 1 },
    class: ["btn"],
};
Counter: div: {
    minus: Tally: { inner: "−" },                // made inside every counter
    plus:  Tally: { inner: "+" },
    count: plus.count - minus.count,            // reads two fields
    inner: [minus, span: { inner: f"{count}" }, plus],
};
left:  Counter: {};          // makes a counter: left, left.minus, left.plus
right: Counter: {};          // makes another
same:  left;                 // reads left: no identity of its own
fresh: { ..left };           // makes a counter from left's fields
page:  BrowserPage: { inner: [left, right, same] };   // shows left twice
```

`left: Counter;` with no braces reads `Counter`: it is the definition's own value, and `left:
Counter; right: Counter;` is one counter under two names. *Recommended:* a lint when a definition
is used both to make values and as a value; identity is not in the value (`==` compares values,
nothing compares identities).

**Rows made while running** (decided): a member made by a `for` is at the list's path and its
place in the list; no key is written for identity.

```graph
rows: [Row: { n, words } for [n, words] in entry.entered.reversed.enumerated],
// the row the n-th Enter made: todos.rows[n]; its box: todos.rows[n].box
kept: [r for r: { deleted: false } in rows],     // reads: the rows keep their identities
```

*Recommended:* the place must not change while the program runs; a list made over what was
entered, oldest first, only grows at its end. The compiler warns (`W-PLACE-MOVES`) when the
members of a list that can lose or reorder members take events; the fix is to make the rows once
and filter or sort where they are shown. In an `OrderedMap` the place is the member's key.

**Rows that move: HTML's `id`, for the page's diff** (decided). The designer: "perhaps we just use
id for html and generate it with some logical handle, and the html lib does the diffs based on
that, it's a semantic thing not an identity thing."

```graph
Row: li: { n: Int, words: Str, id: f"todo-{n}", … };   // HTML's id attribute, made from n
Todos: div: {
    entry:    input: { entered: …, … },
    rows:     [Row: { n, words } for [n, words] in entry.entered.reversed.enumerated],
    open:     [r for r: { done: false } in rows],         // reads
    finished: [r for r: { done: true } in rows],          // reads
    inner:    [entry, ul: { inner: open }, ul: { inner: finished }],
};
```

Ticking row 4 moves it from the first `ul` to the second. Its identity stays `todos.rows[4]` and
its box's `data-at` stays `todos.rows.4.box`; its HTML id `todo-4` tells the diff that the `li`
that left one list joined the other. The id is page data, made from a handle the program has (a
todo's number, a product's code); `id` is no word of the language, only HTML's attribute.
*Recommended:* elements with no `id` are matched by position; an id that leaves one place and
appears in another anywhere on the page is one `Move`; commands address a node by its id (a step
`Id`); two elements with one id are an error the page reports; the id is given where the row is
made, never added by copying.

#### A. Which definitions are kinds (open)

Events need kinds: `Add: { title: Str }` and `Rename: { title: Str }` must be two sets, and
`Reset: {}` with nothing to mark it is every struct. Most named sets must stay "every value that
fits" (`3` is an `Int32`, a person aged 30 an `Adult`). *Recommended (136 A):* **only a definition
whose braces narrow exactly `Kind` is a kind, told apart by its path**; `Event` is `Kind` under
another name. This refines what the designer was told (a kind identified by its
definition's path with nothing written, like Haskell's `data`): with no mark, every set of the
language would be apart.

```graph
Kind:   { kind: Path };          // prelude: a value made from a kind carries its path
Event:  Kind;                    // no braces: reads Kind, makes nothing
Reset:  Event: {};               // a kind
Add:    Event: { title: Str };
Rename: Event: { title: Str };   // apart from Add, with the same fields
Mark:   Reset: { all: Bool };    // narrows Reset, not Kind: a refinement, no kind of its own
```

`kind` is an ordinary field the prelude gives, as a statement `graphlang.graph` makes about the
definitions it holds at any depth; in Rust a kind is a struct named from its path, its `kind` not
stored. The other options: every definition with braces a kind (then `origin: { x: 0, y: 0 }` is
not `{ x: 0, y: 0 }`, and `{ x: 1, y: 2 } is Point` is false); `{ id }` kept for kinds only; every
named definition a kind (breaks refinements).

#### B. Which places take events (open)

Every place has a path now, a definition such as `Thermostat` included.

```graph
// written in option 3 of question 134, the recommendation; not chosen yet
Thermostat: EventHandler: {
    temp:  match event { Init => 20, r: Reading => r.celsius },
    sends: match event { Init => TickRequest: { ms: 60000 }, Reading => None },
};
hall:   Thermostat: {};       // takes readings: In::Hall(Reading); asks for a tick at Init
cellar: Thermostat: {};       // another
```

*Recommended (136 B):* a place used only to make others is a definition and takes no events, so
`Thermostat` itself takes no readings and asks for no tick. The alternatives: every place runs
and the generator drops what nothing reaches; a mark on what runs.

#### C. How an event leaves the program with no `to` (open)

`to: pager` read the pager's `id`. With no `id`, no field holds a place. Where an event goes when
a value sends it, out to Rust (a pager, the clock, the files, the browser) or to another value
inside, is not decided. Ideas, none chosen: a door that lists the kinds it carries out (the
earlier pass's recommendation, written with its withdrawn `on`, and withdrawn with it); a door
that names the places it reads; no doors, everything a running place sends going to Rust, one
method per place; `to` kept for the outside only; something else, such as whatever question 134
settles for events inside the program. No recommendation stands.

#### Costs

- **Renaming changes paths**: `plus` to `add` changes `In::CounterPlus` to `In::CounterAdd` (the
  Rust that uses it stops compiling) and the button's `data-at` (a page open across a deploy
  sends clicks to a path that is gone: dropped, and the host reloads). Today's `id` was shown by
  the same paths.
- **Moving where a value is made** changes the path of every value made there: new values, as
  React remounts a component moved to another parent. Moving where it is shown costs nothing.
- **Saved state is by path**: a program that keeps state across versions needs a map from old
  paths to new; data the program writes, not designed here.
- Under 136 A's recommendation, `Reset: {}` written without `Event` is every struct; a warning
  when two alternatives of a choice are one set.

### 10.6 The generated Rust (recommended)

The shape `events/page.rs` already targets:

- **`In` by the path of the element that takes the event**: `In::CounterPlus(Click)`,
  `In::TodosRowsBox(u64, Change)` for `todos.rows[n].box`, the `u64` the row's place.
- **The state by path**: `App { left: Counter, right: Counter }`; rows a `BTreeMap<u64, Row>` keyed
  by the row's place, a deleted row dropped.
- **A kind is a Rust struct named from its path**; a choice of kinds is an `enum`.
- **`LISTEN`**: one entry per element and kind, with the tests of its pattern (`only: &[("key",
  &["Enter"])]`) and the fields read.
- **`browser`** is a `match (at, event)` from the `data-at` paths to `In`, then `handle`.
- **The page's ids** are the program's data: `id="todo-4"`, addressed `At::Id("todo-4")`.
- **`Init` is `App::new`**; the `Init` arm of each `match event` is what `new` writes.
- New generator rule: **counts read only as their difference are kept as one number**
  (`plus.count - minus.count` is one `i64`), found by the keep policy, not by names.
- How a sent event reaches Rust waits on 136 C.

The counter of 10.5 (minus and plus), as it should compile:

```rust
pub enum In { CounterMinus(Click), CounterPlus(Click), Connected(Connected) }
pub struct App { counter_count: i64 }         // plus.count - minus.count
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

Written in option 3 of question 134, the recommendation; **not chosen yet**. Each value takes the
events that happen to it; nothing lists its events and nothing reads another value's events,
only its fields. No `id` is written except HTML's attribute in program 4.

```graph
// 1. A button that counts its own clicks
Clicks: button: {
    count: match event { Init => 0, Click => state.count + 1 },
    class: ["btn"],
    inner: f"{count} clicks",
};
clicks: Clicks: {};

// 2. A counter: Tally and Counter of 10.5
counter: Counter: {};

// 3. A text box that saves on Enter
Notes: div: {
    box: input: {
        saved: match event { Init => "", k: KeyDown: { key: "Enter" } => k.value },
        placeholder: "Write, then press Enter",
    },
    inner: [box, p: { inner: box.saved }],
};
notes: Notes: {};

// 4. A todo list with rows
Row: li: {
    n:      Int,                              // given: which Enter made it
    words:  Str,
    box:    input: {
        type:    "checkbox",
        checked: match event { Init => false, Change => not state.checked },
    },
    remove: button: {
        pressed: match event { Init => false, Click => true },
        class:   ["btn", "btn-ghost", "btn-sm"],
        inner:   "×",
    },
    done:    box.checked,
    deleted: remove.pressed,
    id:      f"todo-{n}",                     // HTML's id attribute: the page's handle for this li
    on_removed: FadeOut: { ms: 200 },
    inner: [box, span: { inner: words }, remove],
};
Todos: div: {
    entry: input: {
        entered: match event {
            Init => [],
            k: KeyDown: { key: "Enter" } => [k.value, ..state.entered],   // newest first
        },
        placeholder: "What needs doing?",
    },
    rows:  [Row: { n, words } for [n, words] in entry.entered.reversed.enumerated],
    kept:  [r for r: { deleted: false } in rows],
    inner: [entry, ul: { inner: kept }],
};
todos: Todos: {};

// 5. A component used twice
left:  Counter: {};
right: Counter: {};          // left.plus and right.plus: two buttons, two counts

// 6. A daisyUI card (no events)
milk: { ..card, heading: "Milk",
    content: p: { inner: ["2 litres, ", b: { inner: "whole" }] },
    actions: { ..btn, color: "primary", inner: "Buy" } };

// 7. A page
page: BrowserPage: { inner: [
    h1: { class: ["text-3xl"], inner: "Shopping" },
    milk, todos,
    p: { inner: ["Made with ", i: { inner: "care" }] },
] };
```

### 10.8 Migration: size and order

Counted on `book-implementation-wip`, 2026-12-01, outside `target/` and vendored files. Rows that
wait on an open question say so.

| What changes | Programs (`.graph`, `.notebook`) | Book | Rust (tests' programs, targets, walks) | Notes (history, stay) |
| --- | --- | --- | --- | --- |
| `view:` lines | 141 (98 + 43, in 34 files) | 14 | 108 (41 files) | 51 |
| `Component:` narrowings | 97 | 10 | 42 | 24 |
| `BrowserPage:` | 26 | 2 | 15 | 11 |
| `body:` to `inner:` | about 324 | 52 | about 300 (some are not HTML) | — |
| `attrs` to `x_attrs`, or to the top level (HTML's table, or `htmx.graph`'s for `hx_…`) | most of the htmx examples | — | — | — |
| component fields renamed where they meet the table (`card`'s `title`, `size` on input-based components) | about 10 | a few | — | — |
| `f"` to `f"` (question 137) | 31 | 16 | 108 | — |
| `received` to `events` | 169 | 52 | 201 | — |
| `history[1]` to `state` | 57 | 24 | 52 | — |
| `history` to `states` (all uses, the row above among them) | 77 | 34 | about 166 | — |
| start arms `None =>` to `Init =>` | 56 | 12 | the programs' share | — |
| `receive:`/`receives:`: kept under option 2, gone under 3, `on…` fields under 1 (waits on 134) | 103 | 33 | 130 | — |
| `on…` fields: typed under option 1, gone under 2 and 3 (waits on 134) | 90 (52 in 14 `.graph` files + 38) | 9 | 34 (31 in programs, 3 Rust lookups) | 17 |
| `{ id }` and `id,`: gone; kinds marked as 136 A decides (recommended `Event:`) | 387 (58 files) | 135 | 494 | 189 |
| `id[k]` (gone: a row's place is its key) | 17 | 20 | 85 | 49 |
| `to:` on events: gone; what replaces it waits on 136 C | about 160 | about 45 | most of the programs' | — |
| `Entity`: waits on 136 C | 32 | — | — | — |

Order (each step leaves the tiers green):

1. **The names and `Init`**, alone: `events.graph`, the evaluator's protocol (`inputs.rs`,
   `events.rs`), the generator and the host; every program by a mechanical rename (`received`,
   `history`, `history[1]`, `None =>` start arms, `_: Kind =>` patterns to bare kinds).
2. **f-strings as templates** (question 137): `Template`'s fields `template`, `values`, `value`;
   `Html` a `Template`; `f"…"` renamed `f"…"`.
3. **`html.graph`**: the generated table of attributes and the command that makes it; `Element`
   with `inner`, the known attributes and `x_attrs`; `Component`, `view`, `NotAttr`,
   `handler_fields`, `shown_of`, the keyed-row helpers and the `view` arms go; the diff by HTML
   `id`; the daisyUI components rewritten as elements; `BrowserPage`, `frame`/`document`; an
   `htmx.graph` that adds htmx's attributes.
4. **The Rust walks**: the host's two walks and the page lowering lose `view`; `Step::Id`.
5. **Identity by path**, once 136 A and B are decided: `id`, `id[k]`, `Id` out of the evaluator
   (`E-ID-KEY`, the depth rule) and the library; kinds marked as decided; `W-PLACE-MOVES`. The
   book's Identity and Sameness pages rewritten.
6. **Events**, once question 134 and 136 C are decided: where a value's events are said; `to` and
   `Entity` replaced.
7. **The codegen targets first** (`events/page.rs`, `todomvc.rs`, `events_page.rs`), then the
   generator to match; then the programs (the event notebooks, TodoMVC, the board,
   `crates/graph/examples/state`, the demo, the tests' inline programs) and the book (the page
   chapter, `html-as-values`, `components-and-styles`, `passing-it-down`,
   `giving-the-database-once`, `state/the-page.md`, `style.md`; the State chapter's names;
   Identity, Sameness and brands, Handlers and topics).

### 10.9 Decisions

**Decided by the designer, as a direction** (OPEN_QUESTIONS 133, 134's final goal, 135, 137):

1. A component is the element it narrows (`Row: li: { … }`): a literal web component. No
   `view`, no `Component` set.
2. What is inside an element is `inner`: a text, one element or a list, lists inside flattened;
   it replaces `body` and `children`.
3. Well-known HTML attributes are top-level fields, typed by a table in `html.graph` generated
   from the standard; unknown ones in `x_attrs`; a library such as `htmx.graph` adds its
   attributes to the table; a component's own fields are in no table and never written out.
4. Bold and italic are elements; a markup template may come later; direct HTML is an escape
   hatch for trusted markup.
5. An f-string is a `Template { template, values, value }`; `f"…"` goes; an element's markup is
   `Html: f"<{element}…>{inner}</{element}>"`.
6. No single model: state stays with each handler.
7. One place where a value's events are said, never duplicated: the kinds its `match event`
   names (question 134, option 3, decided 2026-12-02 and built); a value that reads its events
   without matching them says them as the set of its `events`.
8. `event` (this step's, `Init` at the start), `events` (every event so far, `Init` not counted),
   `state` (the value before this event), `states` (all of those; today's `history`).
9. `Init` is the first event; a bare kind in a pattern is matched as that set; a name only to read
   the event's fields.
10. Identity is the path where a value is made; no `id`. Braces make, a name reads; rows made by
    a `for` are at their place; a row that moves is matched by the diff through HTML's `id`,
    made by the program from a handle it has: page data, not identity.

**Open for the designer:**

- **Question 136 A, which definitions are kinds.** *Recommended: only definitions narrowing
  `Event`/`Kind`.*
- **Question 136 B, which places take events.** *Recommended: a place used only to make others
  takes none.*

**Recommended here** (each can be revisited; none is the designer's):

1. A custom element only when its tag is written (`element: "todo-row"`).
2. The attribute (and event) tables generated from MDN's browser-compat-data, the WHATWG
   attribute index and W3C's webref by a `cargo graph` command; lints for a misspelt attribute and
   for a component field that meets the table.
3. `class` a list of texts; classes a user adds to a styled component in `more_classes` (*a
   departure if "you'd put them in class" meant the user's classes*: a copy that writes `class`
   replaces the component's own; the alternative is to write the classes outright); `on_removed`
   stays a field.
4. A component's parts are fields (`card`'s `heading`, `content`, `actions`), its `inner` worked
   out from them.
5. Browser events flat; a pattern that narrows a kind keeps other events in the browser.
6. `state` has no value at `Init`.
7. A bare name in an event `match` that names no kind is an error (`E-EVENT-KIND`; decided with
   option 3, built).
8. Identity is not in the value; `left: Counter;` with no braces gets a lint.
9. `W-PLACE-MOVES`.
10. The diff matches by HTML `id` anywhere on the page, by position otherwise; `Step::Id`.
11. The page is no element; `frame` and `document` take `content`.
12. The Rust of 10.6.
