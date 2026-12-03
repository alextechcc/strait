# The outside world

The world is the stateful place; the program describes what should change. Values outside the
program are addressed like any value with an identity, by id: an `Entity` nobody handles is
outside, and what is sent to it, or sent with no `to` when no handler around the sender takes
it, is what `app.handle(e)` returns. The
library names the usual ones:

```graph
files:   Entity: { id };  // Read, Write
clock:   Entity: { id };  // StartTimer, StopTimer, After; Ticks go back to whoever asked
browser: Entity: { id };  // Patch: the page's commands
```

A program names its own the same way (`pager: Entity: { id }`), and a client arrives as data
inside the request it sent. Each event sent out carries `from`, the id of the handler that
sent it, and the host's answer (`app.reply`) goes into that handler's input. A request goes
out, and the answer comes back in.

## A file read

The viewer of [Sending](senders.md) sends `Read: { to: files, path }` on each `Load`:

```text
app.handle(Load: { to: viewer, path: "a.txt" })  → [Read: { to: files, path: "a.txt" }], from viewer
app.reply(read, ReadCompleted: { … })            → []    viewer.shown is the contents
```

There are no callbacks or `await`, and a test gives the viewer its events by hand
(`(Viewer: { events: [ReadCompleted: { … }, Load: { path: "a.txt" }] }).shown`, newest
first).

## A timer while a door is open

A garage door, the door of [Step by step](machines.md), is watched by a timer that asks the
clock for a tick each second while the door is open:

```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };  // to clock; Ticks go to whoever started it
StopTimer:  { id };

garage: Door: { id };
timer: EventHandler: {
    id,
    send: match event {
        Changed: { watched: garage.status, new: Open } => StartTimer: {
            to:       clock,
            every_ms: 1000,
        },
        Changed: { watched: garage.status, new: Closed } => StopTimer: { to: clock },
        Tick => None,
        _ => None,
    },
};
```

The change of status is the request, so nothing has to be cancelled by hand. At the start the
door is closed, so the first look sends a `StopTimer`. The `Tick`s the clock sends back go
into the timer's input, which takes them (its `Tick =>` arm names them); a tick changes no
status.

## Clients

```graph
Request: { id, conn: Entity, method: Str, path: Str };  // conn is the client
Reply:   { id, status: Int32, body: Str };              // to the client

http: [Request; _];
hello: EventHandler: {
    events: http,
    send: match event {
        r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
        _          => None,
    },
};
```

The host adds each request to the topic `http`, and `hello` steps over it. Each reply goes
to the client that asked, which arrived inside the request. A host makes its clients; a test
stands one in with `client: Entity: { id }`, and hands in
`Request: { to: http, conn: client, … }`.
