# Sending: `send`

Nobody writes a list of everything a handler emits. A handler writes **`send`**: what this
step sends, worked out from the event the step is about (`event`), as any field is. It is
an event, `None` (nothing), or a list of events, sent in written order; a handler that sends
nothing writes no `send` at all. The library keeps **`sent`**, every event the handler sent,
newest first (`[..send, ..state.sent]`): it is read-only and only grows at the front.

```graph
Load: { id, path: Str };

Viewer: EventHandler: {
    event: Init | Load | Opened | Chunk | Ended | Failed,
    send:  match event { l: Load => files.read[{ path: l.path }], _ => None },
    shown: match event {
        l: Load   => f"loading {l.path}",
        c: Chunk  => c.text,
        f: Failed => f"could not read: {f.message}",
        Init      => "",
        _         => state.shown,
    },
};
viewer: Viewer: { id };
```

On each `Load` the viewer sends a request to `files` (`files.read[{ path }]` is `ReadFile: {
to: files, path }`); the file's answers (`Opened`, a `Chunk` for each part, `Ended`, or
`Failed`) come back into the viewer's input, and the viewer shows them ([The outside
world](the-outside-world.md)). Waiting is a state: the newest event is a `Load`.
`send` has a value at the start too (`event` is `Init`, and the arm `_` sends nothing): what
it is then is sent at the handler's first look ([A run](a-run.md)).

## Where an event goes

| `to` names | The event goes |
| --- | --- |
| a handler (an `EventHandler` with an input of its own) | into its `events`, in the same run |
| a topic (`notices`) | into the topic |
| a value outside the program (an `Entity` nobody handles: `files`, `clock`, `browser`, `pager`, a client) | outside: `app.handle(e)` returns it |
| nothing (no `to`) | into the nearest handler around the sender that takes it; with none, outside, to the host |

A handler that sends to another names it, as a button's handler names a counter:

```graph
OnClick:   { id };
Increment: { id };

score: EventHandler: { id, event: Init | Increment, points: events.len };
panel: EventHandler: {
    id,
    send: match event { _: OnClick => Increment: { to: score }, _ => None },
};
```

**An event with no `to` goes to the nearest handler around the one that sent it that takes
it**, as the browser's events go to the nearest around the element they happen on ([The
page](the-page.md)): a button inside a row sends `Toggle`, and the row, which takes `Toggle`,
has it. "Around" is where the sender is made: the row's box is made inside the row. With no
handler around that takes it, it goes outside, to the host. To send to itself, a handler
names itself. Inside a
definition with several instances, each instance sends to itself, the whole value the
definition's braces describe ([The whole value: `self`](../names/naming-the-value.md)):

```graph
Pressed: { id };
Ding:    { id };
Rang:    { id };

bell: EventHandler: {
    id,
    dings: [d for d: Ding in events].len,
    send: match event {
        _: Pressed => Ding: { to: bell },
        _: Ding    => None,
        Init       => None,
    },
};
loud: EventHandler: { id, send: match event { _: Pressed => Rang, _ => None } };

Bell: EventHandler: { send: match event {
    _: Pressed => Ding: { to: ^self },
    _: Ding    => None,
    Init       => None,
} };
front_bell: Bell: { id };
back_bell:  Bell: { id };
```

In `Ding`'s braces `self` is the `Ding`, so the bell is `^self` (a `match` arm is no struct).
A press of `bell` sends the bell a `Ding`, which sends nothing, so it ends there; a press of
`loud` sends `Rang` outside. A reply to an event sent outside goes back into the input of
whoever sent the request ([The outside world](the-outside-world.md)).

## Stepping over another list

`events` narrowed to another list makes a handler step over that list: it takes a step for
each event the list gains, and has no input of its own (an event sent to it is refused,
`E-EVENTS`). A handler routes by matching, and forwarding is a copy with a new `to`:

```graph
Alarm:   { id, level: Int32 };
Reading: { id, room: Entity, value: Int32 };
pager:   Entity: { id };
notices: [Event; _];
Room:    EventHandler: { last: match event { r: Reading => r.value, Init => 0 } };
hall:    Room: { id };

incoming: [Event; _];
route: EventHandler: {
    events: incoming,
    send: match event {
        Init       => None,
        a: Alarm   => { ..a, to: pager },
        r: Reading => { ..r, to: r.room },
        e: Event   => { ..e, to: notices },
    },
};
```

`route` takes what goes into the topic `incoming`: an alarm goes on to the pager outside, a
reading into the room it names (`hall` takes `Reading`s), anything else into `notices`.

## Rates: `quiet`, `at_most`, `in_groups_of`

Some events come faster than what answers them should go out: a key per letter typed, a
move per pixel the pointer goes. A **rate**, written on the handler, says which of the events
of `events` it takes a step on. Each is written only when wanted: a field not written does
not apply, and there is no default.

| Written | Takes a step | `event` |
| --- | --- | --- |
| `quiet: 300` | once `events` has been quiet that many milliseconds | the newest event |
| `at_most: 50` | at most once each that many milliseconds, by the events' own times | the event that passed |
| `in_groups_of: 10` | once each that many events | the group, newest first |

```graph
Typed:  { id, text: Str };
Query:  { id, text: Str };
Moved:  { id, x: Int32, y: Int32, time_ms: Int64 };
Point:  { id, x: Int32, y: Int32 };
Sample: { id, celsius: Int64 };
Total:  { id, celsius: Int64 };
finder: Entity: { id };
screen: Entity: { id };

typed:   [Typed; _];
pointer: [Moved; _];
samples: [Sample; _];
totals:  [Total; _];

search: EventHandler: {
    events: typed,
    quiet:  300,
    send:   match event { t: Typed => Query: { to: finder, text: t.text }, _ => None },
};
follow: EventHandler: {
    events:  pointer,
    at_most: 50,
    send:    match event { m: Moved => Point: { to: screen, x: m.x, y: m.y }, _ => None },
};
summed: EventHandler: {
    events:       samples,
    in_groups_of: 3,
    send: match event {
        [c, b, a] => Total: { to: totals, celsius: a.celsius + b.celsius + c.celsius },
        _         => None,
    },
};
```

- **`quiet`** needs the clock. For each event the handler sends the clock a
  `TickRequest: { ms }`, which asks for one `Tick` that many milliseconds later; a new
  `TickRequest` from the same sender replaces the one waiting, so the `Tick` that comes
  answers the newest event, and the handler takes its step with it. Typing `a`, `ap`, `app`
  quickly sends one `Query` for `"app"`.
- **`at_most`** reads each event's own time, its field `time_ms` (milliseconds): an event
  passes when that many milliseconds have gone by since the newest one that passed, and the
  first passes. A browser's events carry `time_ms` when their kind has one nothing gives; an
  event of a kind with no `time_ms` cannot be throttled (reading it is `E-NO-FIELD`).
- **`in_groups_of`** takes a step when a group is whole: the newest events that do not make
  a group yet wait for the next.

One rate a handler. `steps` is what it steps over: `events`, or what its rate leaves of it.
Each rate is library code of its own, which any program can use on any list:
`(Debounced: { list, ms }).settled`, `(Throttled: { list, ms }).passed`,
`(Batched: { list, size }).groups`.

```graph
check_batch: (Batched: { list: [5, 4, 3, 2, 1], size: 2 }).groups;
check_batch: [[4, 3], [2, 1]];
```

In Rust each rate is plain state: the newest event waiting and the clock's `Tick` an `In` of
its own (`quiet`), the time of the newest event that passed (`at_most`), a fixed buffer and
a count (`in_groups_of`: an array, no allocation).
