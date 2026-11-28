# Sending: `EventMapping`

Nobody writes a list of what a thing emits. A thing holds **pieces** that say *when* an event
is emitted, as a button says `onclick: Increment`. The one piece the library starts from is
`EventMapping`:

```graph
EventMapping: { each: [Event; _], event: each[0], send: Event | None };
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

`EventOnChange` ([Watching values](watching.md)) is written on `EventMapping` in the library,
and a library makes more pieces the same way.
