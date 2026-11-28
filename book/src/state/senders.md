# Sending: `On`

Nobody writes a list of what a thing emits. A thing holds **pieces** that say *when* an event
is emitted, as a button says `onclick: Increment`. The one piece the library starts from is
`On`:

```graph
On: { steps: [Event; _], send: Event | None };
```

Each time `steps` gains an event, `On` emits `send`, worked out with that event newest
(`None`: nothing). The event goes where its `to` says; with no `to`, into the input of the
nearest thing around the piece that has an id. A reply to an event sent outside goes back to
whoever sent the request.

```graph
Load:          { id, path: Str };
Read:          { id, path: Str };                     // to files
ReadCompleted: { id, request: Read, contents: Str };  // back, to whoever sent the Read

Viewer: {
    steps: [Event; _],
    read: On: {
        steps,
        send: match steps {
            [l: Load, ..] => Read: { to: files, path: l.path },
            _             => None,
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
because its button is in the page. An `On` can route by matching, and forwarding is a copy
with a new `to`:

```graph
Alarm:   { id, level: Int32 };
Reading: { id, room: Entity, value: Int32 };
pager:   Entity: { id };
notices: [Event; _];
hall:    { id, steps: [Reading; _] };

incoming: [Event; _];
route: On: {
    steps: incoming,
    send: match steps {
        [a: Alarm, ..]   => { ..a, to: pager },
        [r: Reading, ..] => { ..r, to: r.room },
        [e, ..]          => { ..e, to: notices },
        []               => None,
    },
};
```

`When` and `Watch` ([Watching values](watching.md)) are written on `On` in the library, and a
library makes more pieces the same way.
