# Sending: `EventMapping`

Nobody writes a list of what a thing emits. A thing holds **pieces** that say *when* an event
is emitted, as a button says `onclick: Increment`. The one piece the library starts from is
`EventMapping`:

```graph
EventMapping: { each: [Event; _], event: each[0], send: Event | None };   // and a rate, below
```

For each event the list `each` gains, `EventMapping` sends `send` (`None`: nothing), worked out
with `event`, the newest. The event goes where its `to` says; with no `to`, into the input of
the nearest thing around the piece that has an id. A reply to an event sent outside goes back
to whoever sent the request.

`event` is `each[0]`, so before any event it is `None`, as a position past the end of a list
is. `send` is a field like any other and has a value then too: a `send` that reads the event's
fields matches on it, and one that does not (`send: Point: { to: score }`) needs no `match`.

```graph
Load:          { id, path: Str };
Read:          { id, path: Str };                     // to files
ReadCompleted: { id, request: Read, contents: Str };  // back, to whoever sent the Read

Viewer: {
    steps: [Event; _],
    read: EventMapping: {
        each: steps,
        send: match event {
            l: Load => Read: { to: files, path: l.path },
            _       => None,
        },
    },
    shown: match steps {
        [l: Load, ..]          => f"loading {l.path}",
        [r: ReadCompleted, ..] => r.contents,
        _                      => "",
    },
};
viewer: Viewer: { id };
```

`read` says when a `Read` goes out: on each `Load`. The reply comes back into the viewer's
input. Waiting is a state: the newest event is a `Load`.

A piece counts because it is reachable from the program's statements, as a click counts
because its button is in the page. An `EventMapping` can route by matching, and forwarding is
a copy with a new `to`:

```graph
Alarm:   { id, level: Int32 };
Reading: { id, room: Entity, value: Int32 };
pager:   Entity: { id };
notices: [Event; _];
hall:    { id, steps: [Reading; _] };

incoming: [Event; _];
route: EventMapping: {
    each: incoming,
    send: match event {
        None       => None,
        a: Alarm   => { ..a, to: pager },
        r: Reading => { ..r, to: r.room },
        e          => { ..e, to: notices },
    },
};
```

## Rates: `quiet`, `at_most`, `in_groups_of`

Some events come faster than what answers them should go out: a key per letter typed, a
move per pixel the pointer goes. A **rate**, written on the piece, says which of the events
`each` gains it answers. Each is written only when wanted: a field not written does not
apply, and there is no default.

| Written | Sends | `event` |
| --- | --- | --- |
| `quiet: 300` | once `each` has been quiet that many milliseconds | the newest event |
| `at_most: 50` | at most once each that many milliseconds, by the events' own times | the event that passed |
| `in_groups_of: 10` | once each that many events; `events` is the group, newest first | the group's newest |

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

search: EventMapping: { each: typed, quiet: 300, send: match event {
    t: Typed => Query: { to: finder, text: t.text },
    _        => None,
} };
follow: EventMapping: { each: pointer, at_most: 50, send: match event {
    m: Moved => Point: { to: screen, x: m.x, y: m.y },
    _        => None,
} };
summed: EventMapping: { each: samples, in_groups_of: 3, send: match events {
    [c, b, a] => Total: { to: totals, celsius: a.celsius + b.celsius + c.celsius },
    _         => None,
} };
```

- **`quiet`** needs the clock. For each event the piece sends the clock an `After: { ms }`,
  which asks for one `Tick` that many milliseconds later; a new `After` from the same piece
  replaces the one waiting, so the `Tick` that comes answers the newest event, and the piece
  sends with it. Typing `a`, `ap`, `app` quickly sends one `Query` for `"app"`.
- **`at_most`** reads each event's own time, its field `time_ms` (milliseconds): an event
  passes when that many milliseconds have gone by since the newest one that passed, and the
  first passes. A browser's events carry `time_ms` when their kind has one nothing gives; an
  event of a kind with no `time_ms` cannot be throttled (reading it is `E-NO-FIELD`).
- **`in_groups_of`** sends when a group is whole: before that (and before any event) `events`
  is `[]`, so a `send` that takes the group apart matches on it, as one that reads `event`
  does.

One rate a piece. Each is library code over a list piece of its own, which any program can
use as a list: `(Debounce: { list, ms }).settled`, `(Throttle: { list, ms }).passed`,
`(Batch: { list, size }).groups`; the field `heard` of an `EventMapping` is the list whose
new members it answers, `each` or what its rate leaves of it.

```graph
check_batch: (Batch: { list: [5, 4, 3, 2, 1], size: 2 }).groups;
check_batch: [[4, 3], [2, 1]];
```

In Rust each rate is plain state: the newest event waiting and the clock's `Tick` an `In` of
its own (`quiet`), the time of the newest event that passed (`at_most`), a fixed buffer and
a count (`in_groups_of`: an array, no allocation).

`EventOnChange` ([Watching values](watching.md)) is written on `EventMapping` in the library,
and a library makes more pieces the same way.
