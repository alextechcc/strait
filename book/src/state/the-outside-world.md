# The outside world

The world is the stateful place; the program describes what should change. Things outside
the program are addressed like any thing, by id: a thing with no input is outside, and what
is sent to it is what `app.handle(e)` returns.

```graph
files:   Entity: { id };  // Read, Write
clock:   Entity: { id };  // StartTimer, StopTimer; Ticks go back to whoever started one
browser: Entity: { id };  // Patch: the page's commands
start:   [Start; _];      // the runtime adds one `Start` here when the app is made
Start:   { id };
```

Each event sent out carries `from`, the id of the thing around the piece that sent it, and the
host's answer (`app.reply`) goes into that thing's input. A request goes out, and the answer
comes back in.

## A file read

The viewer of [Sending: `EventMapping`](senders.md) sends `Read: { to: files, path }` on each `Load`:

```text
app.handle(Load: { to: viewer, path: "a.txt" })  → [Read: { to: files, path: "a.txt" }], from viewer
app.reply(read, ReadCompleted: { … })            → []    viewer.shown is the contents
```

There are no callbacks or `await`, and a test is a list of steps
(`[ReadCompleted: { … }, Load: { path: "a.txt" }]`, newest first).

## A timer while a door is open

A garage door, the door of [Recurrence](machines.md), asks the clock for a tick each second
while it is open:

```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };  // to clock; Ticks go to whoever started it
StopTimer:  { id };

TimedDoor: Door: {
    start_timer: EventOnChange: {
        value: state,
        send:  match new { Open => StartTimer: { to: clock, every_ms: 1000 }, _ => None },
    },
    stop_timer: EventOnChange: {
        value: state,
        send:  match new { Closed => StopTimer: { to: clock }, _ => None },
    },
};
garage: TimedDoor: { id };
```

The change of state is the request, so nothing has to be cancelled by hand. The `Tick`s the
clock sends back go into the garage's input; a tick changes no state.

## Clients

```graph
Request: { id, conn: Entity, method: Str, path: Str };  // conn is the client
Reply:   { id, status: Int32, body: Str };              // to the client

http: [Request; _];
hello: EventMapping: {
    each: http,
    send: match event {
        r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
        _          => None,
    },
};
```

Each reply goes to the client that asked, which arrived inside the request. A host makes its
clients; a test stands one in with `client: Entity: { id }`, and hands in
`Request: { to: http, conn: client, … }`.
