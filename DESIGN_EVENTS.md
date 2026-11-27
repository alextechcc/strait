# Events In, Events Out: the design to build

Approved by the designer, 2026-11-27. The published page is "Events In, Events Out" (claude.ai artifact N9DHpx7DDJNESw8fgkX3EP); this file is its source. Where this file and the book differ, this file is the newer decision; the book is to be updated to match. Section 9 is a proposal, not yet built.

  Events In, Events Out
  The whole interface between a newlang app and Rust, and the names for everything inside it. The world is the stateful place; the program describes what should change.
  The design. Rust creates the app once, then hands it one event at a time; the app answers with the events it sends. Each says where it goes, in its to: a thing inside the program, or a thing outside it (files, clock, browser, a client). Receivers receive (their own mail, and whatever they listen to), Senders send, and only a Machine has last, written like a list's rest. Identity is one concept, id.
  Your call before it's built:
    Inside a for, you give the key: id[k] gives each member its own id from a key k you choose; a bare id there does not build. The spelling is a proposal (see "Identity").
    Indexing: xs[-1] counts from the end, and any index past either end is None: the newest event is events_in[-1], and before is None at Init.
    A Machine steps on Init and the events in on: one match on event gives its fields, Init's arm the start and the others { ..before, x: … }. front_door is now, front_door.before one event ago, states every value oldest first.
    events_out is what the newest event sends: a list, so any number of events or none. A sender sends each time its events_in gains an event; launch is the event Start.
    Watching values: the program never says when; it declares values (view, Watch), and after each handed-in event the runtime sends what changed. When sends once a condition becomes true (case 12). The page asks for commands per part, with hooks like on_removed (decided; section 4, "The page").
    What a step sees: the program as it was just after the event before its own in the log, so a step may read anything (decided; section 5).
    Proposed (section 9): events heard by indexing a map keyed by address; a fold written as a recursion with base cases using self (so Machine and Init go); Watch as library code over a "run done" event; only Sender stays (your own mail is events.at[self]).

## 0. The shape

Every piece is opted into with `:`, and each is a single idea. You choose what you hear once
(`listens_to`); you choose where each event goes every time (`to`, on each event).

**In is everything so far, because state needs the history. Out is only what the newest
event sends, because sending only ever needs now: it is what `app.handle(e)` returns.**

| | receiving (in): handed to you | sending (out): written by you |
| --- | --- | --- |
| the piece | `Receiver` | `Sender` |
| where | `listens_to: [Address; _]`, chosen once | `to` on each event sent, chosen each time |
| the field | `events_in`: every event received, oldest first; the newest is `events_in[-1]` | `events_out`: what the newest event sends, any number of events or none (`[]`) |
| when | as each event arrives | each time its `events_in` gains an event |

| Piece | Adds | One idea |
| --- | --- | --- |
| `Entity` | `id` | which thing |
| `Receiver` | `listens_to`, `events_in` | hears what is sent to it (when it has an id) and to each address it listens to |
| `Sender` | `events_out` | sends the events the newest one causes, each to the address in its `to` |
| `Watch` | `value`, `on_change` | asks the runtime to send `on_change: { old, new }` each time `value` changes |
| `Machine` | `on`, `event`, `before`, `states` | its value follows from the value before (`before`) and one event (`event`) |
| `Page` | `view` | what is shown: it watches `view` and sends the browser what changed |

**One way to send.** Whether what is sent follows from the event alone (case 9) or from what
the event changed (case 10), `events_out` is written for the newest event only.

## 1. The definitions (the library, `events.graph`)

```graph
// ---- what travels
/// Anything that happens: a value carrying the id of its kind (`Read: { id, path }`).
/// Sent, it also says where it goes: `Read: { to: files, path: "a.txt" }`.
Event: { id: Id };

// ---- identity and addresses
/// `Id`, built in like `Str`: every id in the program. Writing `id` makes one, unique to
/// where it is written: the path to it from a statement, through fields and keys
/// (`shopping → rows → 0`). Inside a `for`, `id[k]` gives one per key `k`, which you choose.
/// One particular thing.
Entity: { id: Id };
/// A named channel: any text.
Topic: Str;
/// Where an event goes: a thing, or a channel. A text is never a thing.
Address: Entity | Topic;
/// The log: every event sent so far, oldest first, with who sent it (`from`, `None` for
/// what the host hands in).
events: [{ from: Id | None, event: Event: { to: Address } }; _];

// ---- receiving
/// Receives what is sent to it, when it has an id, and to each address it listens to.
/// `listens_to` is `[]` unless given.
Receiver: r: {
    listens_to: [Address; _],
    events_in:  [l.event for l: { event: { to: { id: in [a.id for a: Entity in [r, ..listens_to]] } | in listens_to } } in events],
};

// ---- sending
/// Sends `events_out`, the events caused by the newest event it handles, each time it handles
/// one: a `Machine`'s steps (so `Init` too, and only the events in `on`), otherwise the
/// events it receives. Each goes where its `to` says, after the event that caused it; one
/// with no `to` goes back to the sender itself. A reply to a request goes back to whoever
/// sent the request (`from`), so no event carries its sender's address. (As built:
/// `handled: (Handling: { of: s }).handled`.)
Sender: s: { events_out: [Event: { to: Address }; _], handled: (Handling: { of: s }).handled };
```

```graph
// ---- what the runtime watches (section 4, "When things happen")
/// Asks the runtime: remember `value`, and after each handed-in event, if it changed, send
/// `on_change: { old, new }` to the thing that declared this watch. The first time, `old` is
/// `None`. `on_change` is a kind of event with `old` and `new` fields.
Watch: { value: _, on_change: Event };

/// Sends `send` each time `condition` becomes true: a `Watch`, read by ordinary `events_out`.
ConditionChanged: { id, old: Bool | None, new: Bool };
When: Receiver: Sender: {
    condition:  Bool,
    send:       Event: { to: Address },
    watch:      Watch: { value: condition, on_change: ConditionChanged },
    events_out: match events_in[-1] {
        c: ConditionChanged => match c.new { true => [send], false => [] },
        _                   => [],
    },
};
```

```graph
// ---- its own previous value
/// The first event every `Machine` steps on. Its arm gives the start, and is the only arm
/// with no value before it.
Init: { id };
/// A value that follows from itself one event earlier, as a list's `len` follows from `rest`.
/// It steps on `Init`, then on each event in `events_in` that fits `on`. `event` is the event
/// being handled. `states` holds this value after each step, oldest first: `states[-1]` is
/// this value, `states[0]` the value after `Init`, and `before` (`states[-2]`) the value the
/// event arrived to. A step may read anything: it sees every other thing as it was just
/// after the event before this one in the log (section 5, "What a step sees").
Machine: m: {
    events_in: [Event; _],
    on:        [Event; _],                 // the kinds it steps on (as built: a list; see question 95)
    steps:     [Init, ..[e for e: in on in events_in]],
    event:     steps[-1],
    before:    match steps { [_] => None, _ => { ..m, steps: ^steps[0..^steps.len - 1] } },
    states:    [..(before.states ?? []), m],
};
```

```graph
// ---- the outside world (io.graph, html.graph): entities that live outside the program
files:   Entity: { id };    // Read, Write
clock:   Entity: { id };    // StartTimer, StopTimer
browser: Entity: { id };    // Patch
/// Things the host makes while running (a client, a tab, an opened file) arrive as ids in events.
Connected: { id, conn: Id };
/// Handed in by `App::new()`, to the channel `"start"`: what is sent at launch answers it.
Start: { id };

/// The page, written in `html.graph`: it watches its own `view` and sends the browser the
/// difference. The first time, `old` is `None`, so the first page is the diff from `Empty`.
/// How the difference becomes commands: section 4, "The page".
ViewChanged: { id, old: Html | None, new: Html };
Page: Receiver: Sender: {
    view:       Html,
    watch:      Watch: { value: view, on_change: ViewChanged },
    events_out: match events_in[-1] {
        c: ViewChanged => [Patch: { to: browser, changes: (Diff: { from: c.old ?? Empty, to: c.new }).changes }],
        _              => [],
    },
};
```

**The host** carries out what is addressed to its entities and delivers everything else back
into the program, after the event that caused it. Things outside are addressed like things
inside: by id. A thing the host makes while running is reachable only through an id it was
given.

**The newest event is `events_in[-1]`**: a negative index counts from the end, and is `None` on an empty list, so `??` gives the start as everywhere else. Any index past either end is `None` (`before` at `Init`). (`xs[-1]` is not built yet.)

**In `html.graph`:** a member of a `body` that is `{ view: Html }` is shown as its `view`. A
handler holds an event. One with a `to` goes there (`onclick: Increment: { to: counter }`);
one without goes to the nearest `Entity` around the element.

## 2. Names, and why

| Name | Why |
| --- | --- |
| `Event` | What everyone calls a thing that happened. The id of its kind is all it needs; sent, it carries its `to`. No separate `Message`: where it goes is one more field. |
| `id`, `Id` | One concept for "unique": `id` is unique to where it is written, `Id` is every id. |
| `Entity` | One particular thing. It adds identity and nothing else. |
| `Address` | What goes in `to`, in any mail system. |
| `files`, `clock`, `browser` | The outside world is things, addressed like any thing. |
| `Receiver` / `Sender` | The plain pair: one receives, one sends. |
| `listens_to` / `to` | What you hear, chosen once; where each event goes, chosen each time. |
| `events_in` / `events_out` | Your pair: the events in, and the events out because of the newest. |
| `Machine` | A state machine: the next state from the last one and an event. `Stateful` is too wide (a count is stateful), `Fold` and `Reducer` are jargon. |
| `Init` | The first step of every `Machine`: its arm gives the start, as a list's start is `Empty`. |
| `event` | The event a step handles. Only a `Machine` has it: in a step there is always exactly one. |
| `before` | The value the event arrived to: `{ ..before, target: t.value }` is "as before, with the new target". Not `now`: the value being defined is now. |
| `states` | Every value it has had, oldest first like every list: `states[-1]` now, `states[0]` after `Init`. |
| `Page` | What it is. `App` stays the name of the Rust type. |

## 3. Identity

One concept: **`id` is a value unique to where it is written**, `Id` is every id in the
program, and `{ id }` is short for `{ id: id }`.

```graph
OnClick: { id, x: Int32 };      // on a definition: one id, shared by every OnClick: a kind
front_door: Door: { id };       // on an instance: its own id: one thing
rows: [Row: { id: id[n], text: adds[n].text } for n in 0..adds.len];   // in a for: one per key you give
```

- **Kinds and things are the same idea**, written in different places. `Event` and `Entity`
  are both `{ id: Id }`; which one a value is depends on where its `id` was written. A kind
  with no other fields is still a struct (`Increment: { id }`), so it can be sent.
- **In a `for`, you give the key.** A bare `id` inside a `for` would be one id for every
  member, so it does not build. Write `id[k]`, with a key `k` that stays with the member: the
  programmer knows what is stable (React's `key`, Elm's `Html.Keyed`). Two members with the
  same key are one entity, which is the duplicate-id error (section 4). The spelling
  `id[k]` is a proposal.
- **A copy keeps its ids.** An id is unique to the place it is written, and copying a value
  moves no place: `front_door.before` is the front door, and a `Machine`'s `before.rows` holds
  the same rows as its `rows`.
- **An id is a path.** "Where it is written" is the path to it from a statement, through
  fields and keys: `front_door`, or `shopping → rows → 0`. Two lists made by one definition
  (`shopping: Todos: { id }`, `chores: Todos: { id }`) have different rows: row 0 of each is
  written by the same `id[n]`, but at a different path. You never write a path out.
- **Address a thing by writing it.** `Toggle: { to: shopping.rows.at[0] }`, `to: counter`;
  `.id` is not needed.
- **Identity is not value equality.** `==` compares values: the front door before and after
  a `Push` are not `==`. They are the same *thing*: the same id. The two are kept apart; only
  the library compares ids (in `Receiver`), so a thing addressed while its count was
  0 still receives once its count is 1.
- **A thing never writes its own address.** It could not: a thing holding itself is a value
  without end. Instead, an event sent with no `to` goes back to its sender (`events_out:
  [Tick]`), and a reply to a request goes back to whoever sent the request: the log keeps
  each event's sender (`from`), and the host answers to it. Your code writes `id` only to
  make one (`{ id }`, `id[k]`); only the library reads ids.
- **Identity is where a thing is made.** A row built in another list has another path, so
  another id and an empty history. Make each thing in one place and choose what to show by
  filtering (case 8's `removed`), as React remounts a component that moves to another parent.
- **A receiver with an id hears its own mail.** `Receiver` compares each event's `to` with its
  own id and with each address in `listens_to`, so `counter: Counter: { id }` hears what is
  sent to it, and `door: Door: Receiver: { id, listens_to: [panel] }` hears itself and the
  panel. Being an `Entity` alone implies nothing; a receiver with no id (`log`) hears only
  what it lists.
- A thing with a kind id of its own (`Door: { id }`) cannot also give each door one: two ids
  in one field leave nothing. Things don't need kind ids: they are told apart by their shape,
  and only events are matched by kind.

## 4. What is live, and how the log grows

**An event addressed to a thing** is delivered by following its id's path: from the
statement, through fields and keys, to the thing, whose `events_in` gains it. A path never
goes through `states`, `before`, the log or `events_out`, so a copy never receives anything, and two
things can share an id only as siblings with one key (an `OrderedMap`'s `at` is then
`NotUnique`).

**A listener of a channel or of another thing's address** (`hello` on `"http"`, `log` on
`panel`, each todo row on `"all"`) has no path from the event, so it is found another way
(decided 2026-11-27): **the compiler lists the places listeners can sit, and the runtime
looks only there.** The compiler knows the program's shape: `todos.rows` holds `Row`s, and a
`Row` listens to `"all"`. So for `"all"` it generates "`log`, and each row of `todos.rows`":
a loop over that one list, not a walk of everything. Any value anywhere may listen, and no
program has to be read as a value. Where the compiler cannot see where listeners sit (a list
whose members may be of many kinds), the program does not build, and the error suggests
forwarding: the list hears the event and sends it on to each member,

```graph
Todos: Receiver: Sender: {
    listens_to: ["all"],
    events_out: match events_in[-1] { c: ClearAll => [{ ..c, to: r } for r in rows.values], _ => [] },
    …
};
```

The places it lists are the **live** values: those reachable from the program's statements
through their fields, with exceptions that depend only on where a value came from, all of
them known from definitions, so they are skipped without looking at values. The walk does
not enter:

- the log, or anything taken from it: `events`, and what a `Receiver` works out from it
  (`events_in`, `events_in[-1]`);
- what a sender sends: the members of `events_out`;
- a value made by copying a value that holds it: `states` and `before`.

None of these is about a set or a spelling. A value reached in two places is one live value:
in case 11, `viewer` is a statement and also a member of the page's body, and it sends once.

**How the log grows** (nobody inside reads it):

1. An event the host hands in is appended to `events`.
2. Each `Sender` whose `events_in` gained that event sends its `events_out`: the events are
   appended in order, after the event that caused them, as `{ from: the sender's id, event }`,
   with no `to` meaning the sender. A sender with no id
   that leaves out `to` does not build: "give it `{ id }`". Senders are taken in
   the order each is first reached: statements in written order, and within one,
   depth-first. Each appended event is delivered the same way in turn, so all answers to
   one event come before any answer to those answers.
3. What is addressed to the host's entities is what `app.handle(e)` returns, in log order,
   each with its `from`; the host sends its answer to that `from`.
4. Loops: a cycle the compiler can prove never ends does not build. Otherwise the host sets a
   limit for one handed-in event. Past it, the cascade stops and `app.handle(e)` returns an
   error in Rust naming the event that caused it: a bug in the program, not an event any
   program handles.
5. Two siblings with the same key do not build, or give `NotUnique` when the keys arrive
   while the program runs: "two rows in `shopping` have key 0".

A sender sends when its own `events_in` gains an event, so sending has no "when is this
evaluated": however often `events_out` is worked out, it is sent once, for the event that
caused it. Nothing is sent before an event; launch is the event `Start`.

**When things happen: three rules.** Events are tied to the runtime: an `onclick` says
"browser, when the user clicks this, send me `OnClick`", never *when*. So:

1. **Only the runtime decides when.** It delivers events: handed in, and between things.
2. **A thing may answer the newest event it received** (`events_out`), once per event.
3. **Anything that should hold for a while is declared as a value, and the runtime watches
   it.** After each handed-in event, once all its consequences are handled, the runtime
   compares each declared value with what it was the last time it looked, and acts on what
   changed:

| Declared | The runtime, on a change |
| --- | --- |
| `onclick` and other handlers in a `view` | listens for clicks; on one, sends the event to the thing |
| `watch: Watch: { value, on_change }` | sends `on_change: { old, new }` to the thing |
| `view`, through `Page`'s watch | the page sends `Patch`es, one command per changed part ("The page", below) |

A watch's event can change other watched values, which are sent next, in the order the
watches were declared: a chain of ordinary events, stopped by the host's limit if it never
ends. The "before" a watch compares with is the runtime's memory of what it last saw, as the
browser remembers a button; in the generated Rust it is one stored value per watch. Elm works
this way (`view` and `subscriptions` are values the runtime compares after each update);
Vue's `watch(source, callback)` is the same idea as `Watch`.

**Two primitives; everything else is library.** The runtime does only two things:

1. **It delivers events**: the ones handed in, and the ones things send each other.
2. **It runs `Watch`es**: it remembers each watched value and, after each handed-in event,
   sends `{ old, new }` to the thing that declared the watch if the value changed.

Everything that looks like a special event is library code over those two:

| What it looks like | Built from |
| --- | --- |
| `When` (a condition becomes true) | a `Watch` on a `Bool`, passed on when `new` is `true` |
| a text that changes → `SetText` | a `Watch` on the text |
| an attribute that changes → `SetAttribute` | a `Watch` on the attribute's value |
| a keyed list → `Insert`, `Remove`, `Move` | a `Watch` on the list's keys, with `ListChanges` between `old` and `new` |
| `on_removed: FadeOut` | not an event: a field the keyed-list code reads when a key leaves |
| a timer while the door is open | a `Watch` on a list of what should be running: `Start` for new members, `Stop` for gone ones, with `ListChanges` |
| `onclick` | not built here: an attribute in the HTML; the browser sends the click in as an ordinary event |

The keyed list and the running timers share one piece, written once in the library:

```graph
/// What changed between two lists: the members that are new, those that are gone, and
/// those still there whose position changed. Each is worked out from `old` and `new`.
ListChanges: { old: List, new: List, added: List, removed: List, moved: List };
```

**The page: each part asks for its own command** (decided 2026-11-27).

The page's meaning is plain: the page after a handed-in event compared with the page before.
Comparing the whole page for every event is slow, though, and a diff cannot say things like
"fade this row out". So, as Svelte and Solid do, each part of a view that can change has its
own `Watch`, and asks for exactly the command it needs:

| A part of the view | Its `Watch` is on | On a change it sends `browser` |
| --- | --- | --- |
| a text that reads `count` | the text | `SetText: { at, text }` |
| an attribute (`checked: done`) | the attribute's value | `SetAttribute: { at, name, value }` |
| a keyed list of rows (an `OrderedMap`) | its keys | from `ListChanges`: `Insert` per added key, the row's `on_removed` per removed key, `Move` per moved key |

Nobody writes these watches by hand. `html.graph` puts them on each element, and the
compiler tells it where the parts that can change are (a text or attribute that reads a
field that changes with events, a list built from one); a view with nothing that changes
gets no watches. You write a hook only for something other than the usual:

```graph
li: { key: n, body: [text] }                                     // leaves with Remove
li: { key: n, on_removed: FadeOut: { ms: 200 }, body: [text] }   // leaves with FadeOut
li: { key: n, on_removed: [AddClass: { name: "fading" }, RemoveAfter: { ms: 200 }], body: [text] }
```

`html.graph` reads the hook by matching on the element: `match e { { on_removed: c } => c,
_ => Remove }`; an element that has no `on_removed` falls to `_`. `Element` states the shape
with a condition: `(match e { { on_removed: c } => c is Command, _ => true }): true`. (Whether
it could instead declare `on_removed: Command | None` is question 95 in `OPEN_QUESTIONS.md`.)
The hook is not an event and not something the runtime knows about: it is a field the library
reads when the keyed list's `Watch` reports a key gone.

*The commands are the page's interface with the host.* `html.graph` declares them (`Insert`,
`Remove`, `Move`, `SetText`, `SetAttribute`, `FadeOut`, `AddClass`, `RemoveAfter`, …) and
the browser side carries them out.

*What it buys.*
- No whole-page comparison per event.
- Commands sized to the change: one `SetText` for a click on the counter.
- A natural place for what a diff cannot express, like animations on removal.
- Nothing about pages in the runtime: it runs `Watch`es, and `html.graph` does the rest.

*What stays.* The meaning is still the whole page before and after; a test checks that the
per-part commands give the same page as the diff. A leaving element (fading) is treated as
already gone, as Svelte and Vue do, so a quick re-add of the same key does not collide with
it.

## 5. `Machine` is a fold written like `len`

| list | `Machine` |
| --- | --- |
| `first` | `event`: the event a step handles |
| `rest` | `before`: this same value before that event (`states[-3]` two back) |
| `Empty: { len: 0 }` | `Init`: the first step, whose arm gives the start and reads no `before` |
| `len: rest.len + 1` | `{ total: Numeric }: match event { Init => { total: 0 }, p: Paid => { ..before, total: before.total + p.amount } }` |

`states[n]` is `{ ..m, steps: … }` over the first n + 1 steps, where `m` is the value's own
name (`m:` names the value being defined; `..m` copies its fields, and the field written
after replaces the copy's). `states[-1]` is the value itself. A copy copies the fields'
statements, so everything follows the shorter history: the instance's fields too. Its `id`
is the same: a copy keeps its ids.

**Writing a step.** The fields a `Machine` keeps are taken apart from one `match` on
`event`, and each field says its set: `{ target: Int32, temperature: Int32 }: match event
{ … }`. `Init`'s arm gives every one of them. Every other arm is the value the event leads
to, usually `{ ..before, x: … }`, "as before, with `x` changed"; an event that changes
nothing gives `before`. A `Machine` only steps on `Init` and the events that fit `on`, so its
`match` needs no arm for anything else, and no step ever runs without a value before it
except `Init`'s. Fields that only follow from the kept ones (`heating: temperature <
target`) are written plainly, and are never copied. (A count is not a `Machine` at all: it
is `events_in.len`.)

**What a step sees** (decided 2026-11-27). Every event has one place in the log: handed-in
events in the order they come, and what each causes after it, breadth first, senders in
written order. A step sees the program as it was just after the event before its own: its
own `before`, and every other thing with everything earlier in the log already done.

```text
panel sends [Increment → counter, Clicked → stats]
  counter steps on Increment: count 0 → 1
  stats steps on Clicked, reads counter.count → 1   (Increment came earlier in the log)
```

So a step may read anything, with no rule to check: a thermostat's step reads
`settings.target` as it is when its event arrives. The order of a sender's `events_out` means
something (`[Clicked, Increment]` would show `stats` 0); that is why it is a list. Views and
`Watch`es are worked out after the whole run, so they see every change the handed-in event
caused. Nothing extra is stored: this is what handling events one at a time does, and the
generated Rust updates each state in place (`&mut`) as each event is handled. Like a
JavaScript event loop or Erlang; a PLC scan instead shows every step the same snapshot from
the start of the scan, which was the other option.

`states` above is written as the definition worked out again over fewer steps, which says
the same for a `Machine` that reads only its own events. For one that reads other things,
`states[n]` is this thing as it was after its n-th step, with everything else as it was at
that point in the log; writing that in the language needs "the program as it was at an
event", and until then the evaluator steps through the events one at a time.

## 6. The twelve cases

**1. A click counter.**
```graph
Counter: Receiver: { count: events_in.len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
```

**2. A panel that turns clicks into `Increment`s for a counter.**
```graph
Increment: { id };
Panel: Receiver: Sender: {
    target:     Address,
    events_out: match events_in[-1] { _: OnClick => [Increment: { to: target }], _ => [] },
    view:       button: { onclick: OnClick, body: "+1" },
};
panel: Panel: { id, target: counter };
```
The kind does not know who hears it; the instance fills in `target`, an ordinary field.

**3. A log that hears a text channel and one panel.**
```graph
log: Receiver: { listens_to: ["all", panel], lines: [f"{e}" for e in events_in] };
```
It hears what is sent to `"all"` and to the panel: the panel's clicks, not the `Increment`s
the panel sends on. The log has no id, so nothing can address it.

**4. A door, several doors.**
```graph
Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: Machine: {
    on: [Push, Lock, Unlock],
    { state: Closed | Open | Locked }: match [before.state, event] {
        [_, Init]        => { state: Closed },
        [Closed, Push]   => { state: Open },
        [Open,   Push]   => { state: Closed },
        [Closed, Lock]   => { state: Locked },
        [Locked, Unlock] => { state: Closed },
        _                => before,
    },
};
front_door: Door: Receiver: { id };
back_door:  Door: Receiver: { id };

check: (Door: { events_in: [Push, Push, Lock] }).state;
check: Locked;
```
```graph
front_door              // now (front_door.states[-1])
front_door.before       // one event ago
front_door.states[-3]   // two events ago
front_door.states[0]    // after Init: Closed
```
The kind holds the logic and the instance opts into receiving, so a test gives a history by
hand (`Machine` puts `Init` first). `_ => before` is real logic: a `Push` while locked
changes nothing.

**5. An exponential filter.**
```graph
Reading: { id, value: Numeric };
ExpFilter: Machine: {
    on:        [Reading],
    smoothing: Numeric,
    initial:   Numeric,
    { value: Numeric }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20 };

check: (ExpFilter: { smoothing: 0.2, initial: 0, events_in: [Reading: { value: 1 }, Reading: { value: 1 }] }).value;
check: 0.96;
```

**6. A form with three independent fields.**
```graph
Typed: { id, text: Str };
Field: Receiver: { text: events_in[-1].text ?? "", view: input: { oninput: Typed, value: text } };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```
None is a `Machine`: none needs an earlier value of itself.

**7. A file viewer.**
```graph
Open:          { id, path: Str };
Read:          { id, path: Str };                     // to files
ReadCompleted: { id, request: Read, contents: Str };  // back, to whoever sent the Read
ReadFailed:    { id, request: Read, error: Str };

Viewer: Receiver: Sender: {
    events_out: match events_in[-1] {
        o: Open => [Read: { to: files, path: o.path }],
        _       => [],
    },
    view: pre: { body: match events_in[-1] {
        o: Open          => f"loading {o.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        _                => "",
    } },
};
viewer: Viewer: { id };
```
Waiting is a state: the newest event is an `Open`. There are no callbacks or `await`; a test
is a history (`[Open: { path: "a.txt" }, ReadCompleted: { … }]`). A late answer to an older
`Open` is shown here; comparing `r.request.path` with the newest `Open` fixes that.

**8. A todo list, rows with their own identity.**
```graph
Add: { id, title: Str };  // to the list
Toggle: { id };           // to a row
Delete: { id };           // to a row (not `Remove`: that is the page's command)

Row: Receiver: {
    title:   Str,
    done:    [t for t: Toggle in events_in].len % 2 == 1,
    deleted: events_in is [.._, Delete, .._],
    view:    li: { body: [input: { type_: "checkbox", checked: done, onclick: Toggle },
                          title, button: { onclick: Delete, body: "×" }] },
};
Todos: Receiver: {
    adds: [a for a: Add in events_in],
    rows: OrderedMap: { pairs: [[n, Row: { id: id[n], title: adds[n].title }] for n in 0..adds.len] },
    view: ul: { body: keyed_rows: { of: rows, shown: { deleted: false } } },
};
todos: Todos: { id };

todos.rows.values[2]   // the third row
todos.rows.at[5]       // the row with key 5
```
Each row is keyed by `n`, the number of its `Add`. `Add`s are only ever appended, so a row's
number never changes; showing the rows sorted would sort `rows.values`, not `adds`, and move
no id. The rows are in the page, so a click on a row's button goes to that row. The row's
field is `title`, not `text`: inside `li`'s braces, `text` would read the element's own field.
`keyed_rows` (html.graph) shows the rows with their keys, so the page moves and removes rows
by key (section 4, "The page"); its exact fields are as built.

`OrderedMap` is a library type (not part of the events library): values by key, kept in the
order they were added, as Python's `dict`, JavaScript's `Map` and Rust's `IndexMap` keep them.
A struct built with a `for` cannot be used for this: its fields are walked by name, numbers
first, not in the order they were made.
```graph
/// Values by key, in the order they were added. `at[k]` is the value for key `k`;
/// `values[i]` is the one added i-th. Two pairs with one key make `at` `NotUnique`.
OrderedMap: {
    pairs:  [[_, _]; _],
    keys:   [k for [k, _] in pairs],
    values: [v for [_, v] in pairs],
    at:     { k: v for [k, v] in pairs },
};
```
The lookup is `at[k]`, not `m[k]`, so that a key can never clash with `pairs`, `keys`, `values`
or `at`.

**9. An HTTP endpoint.**
```graph
Request: { id, conn: Id, method: Str, path: Str };   // in, on "http"; conn is the client
Reply:   { id, status: Int32, body: Str };            // out, to the client

hello: Receiver: Sender: {
    listens_to: ["http"],
    events_out: match events_in[-1] {
        r: Request => [Reply: { to: r.conn, status: 200, body: f"hello {r.path}" }],
        _          => [],
    },
};
```
Each reply goes to the client that asked, whose id arrived inside the request.

**10. A timer that runs only while a door is open.**
```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };   // to clock; Ticks go to whoever started it
StopTimer:  { id };

TimedDoor: Door: Receiver: Sender: {
    events_out: match [before.state, state] {
        [Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
        [Open, Closed] => [StopTimer: { to: clock }],
        _              => [],
    },
};
garage: TimedDoor: { id };
```
The change of state is the request, so nothing has to be cancelled by hand. `events_out` is
written for the newest event, so the state before it (`before.state`) and after it (`state`)
sit side by side. At `Init`, `before.state` is `None`, which no arm but `_` takes.

**11. The page.**
```graph
export page: Page: { view: div: { body: [counter, panel, viewer, todos] } };
```
```text
App::new()                 → [Patch: { to: browser, changes: [Insert: { at: root, html: "<div>…</div>" }] }]
app.handle(click → panel)  → [Patch: { to: browser, changes: [SetText: { at: …, text: "1" }] }]
app.handle(Open → viewer)  → [Read: { to: files, path: "a.txt", … }, Patch: { to: browser, … }]
```

**12. An alarm when the room gets too hot.**
```graph
TooHot: { id }; Cooled: { id };
pager: Entity: { id };                  // outside: someone's phone

hot_alert: When: { id, condition: room.value > 30,  send: TooHot: { to: pager } };
cooled:    When: { id, condition: room.value <= 30, send: Cooled: { to: pager } };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
door_log: Receiver: Sender: {
    id,
    watch:      Watch: { value: front_door.state, on_change: DoorMoved },
    events_out: match events_in[-1] { m: DoorMoved => [{ ..m, to: log }], _ => [] },
};
```
`room.value > 30` is a plain value, always valid, and knows nothing about sending. `When`
asks the runtime to watch it, as `onclick` asks the browser to watch a button: the program
never says *when*. `TooHot` is sent once when the filtered reading (case 5) crosses 30, and
`Cooled` once when it drops back, whichever event moved it. Nothing here hears the sensor or
redoes the filter's arithmetic. `Watch` itself works for any value (`door_log`), and `When`
is the common "becomes true" case, as a PLC's `R_TRIG` is built on remembering the last
value.

**Choosing where per event.** Each event sent says its own `to`, so a `match` can route, and
forwarding is a copy with a new `to`:

```graph
Router: Receiver: Sender: {
    events_out: match events_in[-1] {
        a: Alarm   => [{ ..a, to: pager }],
        r: Reading => [{ ..r, to: r.room }],
        e: Event   => [{ ..e, to: "log" }],
        _          => [],
    },
};
```
Sending one event to several places is a comprehension: `[{ ..e, to: t } for t in [a, b]]`.

## 7. Your four requirements

**1. Symmetric.** `Receiver` ↔ `Sender`, `events_in` ↔ `events_out`: both hold events, what
comes in and what goes out because of the newest (`events_in[-1]`). In is chosen once (`listens_to`); out is
addressed each time (`to`).

**2. Obvious names.** All everyday words, none invented.

**3. Nothing unwanted.**
- `Entity` gives only `id`. Being addressable gives no receiving.
- `Receiver` gives only what it hears. No history of itself.
- `Sender` takes only the events it sends, for the event it just got.
- `Machine` adds only `on`, `event`, `before` and `states`, the pieces every step reads.
- Of the twelve cases, only the door, the filter and the timed door are `Machine`s.

**4. A plain struct is the fold.** `before` is to `Machine` what `rest` is to `Cons`, and
`Init` is its `Empty`: the user writes plain fields, a `match` on `event`, and the start as
the `Init` arm.

## 8. Known weaknesses and open questions

A weakness here is something the design makes easy to get wrong without being told, or
cannot say at all. The open questions after
them need a decision before they are built; the last list is work the design implies, not a
weakness.

### Weakness 1. Equal values are one value

Two senders equal in every field are the same value, so the live walk finds one and it sends
once. Two `Receiver: Sender`s with the same `listens_to` and the same fields, written as two
statements, answer each event once between them, not twice. That is the language's meaning
of sameness, but it can surprise. Writing `{ id }` on each makes them two things.

### Open questions

**Order and loss.** The host must carry out the events it is handed in order and drop none.
If it reorders two patches, the page drifts from `view`; `Connected` lets a page be rebuilt
from scratch, but other effects (a file written twice, in the wrong order) cannot be
repaired, so the host must promise order.

**Events nobody takes.** An event sent to an address nobody listens to (a `Toggle` for a
removed row) goes into the log and is never received. Proposal: send it out as
`Unhandled: { event }`, for the host to log, so mistakes in addressing are visible.

**Indexing.** Build `xs[-1]` (counting from the end) and `None` for any index past either
end, so the newest event is `events_in[-1]` and `before` is `None` at `Init`.
One trap: a computed index that reaches `-1` counts from the end too. A list that reads its
earlier member with `xs[i - 1]` gets the *last* member at `i = 0`, not `None`. Decided
(2026-11-27): any negative index counts from the end, as in Python; treating a written `-1`
differently from a computed one would be a special-case rule. The book warns about
`xs[i - 1]`, and a list that reads its earlier members writes its first member separately
(`[start, ..[… for …]]`).

### Work the design implies

- **`html.graph`:** its own `Event: { name, value }` clashes with `Event` and is renamed;
  `OnClick` loses `target`, since where a click goes is now its `to`. Examples using either
  change.
- **`id` in a `for`:** build `id[k]`, and the error for a bare `id` there; today the
  compiler gives every member one shared id.
- **A copy keeps its ids:** check that the compiler's copies (`states`, `..m`) keep them, and
  test it.
- **`Diff` over `Html`** in `html.graph`: the meaning of the page's patches, and the test that
  the per-part commands give the same page.
- **"The program as it was at an event"** in the language, so `states` says in the library what
  a step sees (section 5); until then the evaluator steps through events one at a time.
- **Making it cheap:** as meaning, every `Receiver` filters the whole log and `states` re-works
  a definition over every shorter history. The compiler routes each event by its `to` (a
  generated `match`) and keeps only each step's last value ("The history doesn't grow",
  above).

## 9. Proposal: events by indexing, folds as recursion, `self`

Changes the designer asked to have written up (2026-11-27). `Init` goes (decided); `self`
comes back (decided). None is built yet. What is left of the event pieces: `Sender`, and `Watch`/`When` as library code. Everything
else is plain indexing and recursion.

| Piece | Kept? | Why |
| --- | --- | --- |
| hearing (`listens_to`, delivery) | **goes** | hearing is reading a key of the events map |
| `Receiver` | **goes** | your own mail is one more key: `events.at[self]` |
| `Sender` | **kept** | the declaration "what I send goes out"; collecting every field called `events_out` would be a rule about spelling |
| `Machine` | **goes** | a fold is a recursion with base cases, written plainly with `self` |
| `Watch`, `When` | **library code** | a fold over the runtime's "run done" events, plus a `Sender` |

### `self`

`self` is the value being defined, so a struct can recurse on itself. It needs no new language
word: the book already has **naming the value being defined** (`Room: r: { …, area: r.w * r.h }`),
so `self` is that name, `Total: self: { … }`. To have it without writing `self:` in each
definition, the library would give it: a piece the definition narrows names its value `self`,
and that name is seen in the braces that narrow it (today a name given by a piece is seen
only in that piece's own braces, so this is the one rule to settle). In `{ ..self, … }` the
`self` after `..` keeps its outer meaning (question 101's rule), so `{ ..self, events_in: rest }`
is "this, over a shorter history". A value cannot hold `self` in a field (it would contain
itself); it reads `self`'s fields and copies it.

### Events in: a map keyed by address, read by indexing

The log becomes a map from each address (a thing's id, or a channel) to the events sent there,
oldest first, each carrying its place in the whole log. Hearing something is reading its key;
nobody subscribes, and nothing delivers:

```graph
events: OrderedMap: { … };            // key: an id or a channel → [{ place: Nat, event: Event }; _]

log:  { lines: [f"{e}" for e in events.at["all"] ?? []] };                    // a channel: read its key
room: ExpFilter: { events_in: [r for r: Reading in events.at["sensor"] ?? []], smoothing: 0.2, initial: 20 };
```

A thing that wants only some kinds picks them with a comprehension where it reads the list.
**Your own mail is one more key**: the map's keys are addresses, compared by identity, so a
thing reads what was sent to it as `events.at[self]`. No piece is needed for it:

```graph
Counter: self: { count: (events.at[self] ?? []).len };
counter: Counter: { id };
```

A thing that reads both its own mail and a channel merges the two lists back into log order
by `place`: `(InLogOrder: { lists: [events.at[self] ?? [], events.at["all"] ?? []] }).events`.
Section 4's listener lists go; the compiler still knows which readers read which key, so an
event sent to `k` only steps the readers of `k`.

### Folds: a recursion with base cases

A thing whose value follows from its own earlier value is a **left fold** over its events
(Haskell's `foldl`, JavaScript's `reduce`), written as a recursion: a base case for each depth
of history too short to go on, and a case that takes the newest event off the end and reads
`self` over the rest:

```graph
Total: self: { events_in: [Paid; _], total: match events_in {
    []          => 0,
    [..rest, p] => { ..self, events_in: rest }.total + p.amount,
} };

ExpFilter: self: { events_in: [Reading; _], smoothing: Numeric, initial: Numeric,
    value: match events_in {
        []          => initial,
        [..rest, r] => { ..self, events_in: rest }.value * smoothing + r.value * (1 - smoothing),
    },
};

Thermostat: self: {
    events_in: events.at[self] ?? [],
    { target: Int32, temperature: Int32 }: match events_in {
        []                     => { target: 20, temperature: 20 },
        [..rest, s: SetTarget] => { ..{ ..self, events_in: rest }, target: s.value },
        [..rest, r: Reading]   => { ..{ ..self, events_in: rest }, temperature: r.value },
        [..rest, _]            => { ..self, events_in: rest },
    },
    heating: temperature < target,
};

Rate: { events_in: [Reading; _], rate: match events_in {
    [] | [_]    => 0,                    // fewer than two readings: no rate yet
    [.._, a, b] => b.value - a.value,
} };

Door: self: {
    events_in: events.at[self] ?? [],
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
```

- **The base cases say what each too-short history means** (`[]`, `[_]`), so several states
  without full information can each be written.
- **The deepest pattern says how much history is kept**: `[.._, a, b]` keeps two readings; a
  case reading `{ ..self, events_in: rest }` keeps one earlier value.
- **The compiler and runtime recognise the recursion as a fold**: a value reading itself over
  its own list without the newest member keeps that one earlier value and steps it, instead of
  working the recursion out again (the generator already recognises `before` this way, by
  meaning). That earlier value is the thing as it was then, which is what the runtime holds.
- If `{ ..self, events_in: rest }` repeated in every arm proves to be noise in real programs, a
  library name for it can come back as a one-line helper; start without it.

### Events out: collected into the same shape

Nothing can append to a shared map, and nothing needs to: each `Sender` says only what it
sends (`events_out`), and `graphlang.graph` collects every live sender's `events_out` for an
event, grouped by `to`, into the same shape as the input. The log is a fold written in the
library:

```text
log after event n = log before ++ [the handed-in event] ++ (each live sender's events_out for it, by key)
```

"Every live sender" is the list of the program's things that the compiler already makes. The
other option, a parent listing its children's outputs as Elm's `Cmd.batch` does, would be
wiring in every program.

### `Watch` without a mechanism of its own

The only thing a watch has that a fold does not is timing: it looks after each run, once all
the handed-in event caused has happened. If the runtime sends one ordinary event, `RunDone`,
to the channel `"runs"` at the end of each run, `Watch` is library code: a fold over
`events.at["runs"]` that remembers the value it saw and sends `on_change` when it differs. A
step at `RunDone` sees the program after the whole run, because everything else came earlier
in the log; a watch's own event starts a new run that ends with another `RunDone`, so chains
of watches work as now. `When` stays a library name on top of it.

### What it needs built

- `self` as the named value (built), and the one scoping rule above if the library is to give
  it without `self:` in each definition.
- Maps keyed by addresses (today a map's keys must be texts or whole numbers; `E-NOT-PAIR`,
  question 94 is near it): a thing is a key by its identity (its id), a channel by its text, so
  `events.at[self]` and `events.at["all"]` both read.
- List patterns matched from the end on a list that grows while the program runs (`[..rest, p]`,
  `[.._, a, b]`; TODO.md lists this as not built), and recognising the recursion as a fold.
- `InLogOrder` and `Watch` in the library; the runtime's `RunDone`.
