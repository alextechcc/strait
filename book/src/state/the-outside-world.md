# The outside world

The world is the stateful place; the program describes what should change. Things outside
the program are addressed like any thing, by id:

```graph
files:     Entity: { id };    // Read, Write
clock:     Entity: { id };    // StartTimer, StopTimer
browser:   Entity: { id };    // Patch
Connected: { id, conn: Id };  // a thing the host made while running, arriving as an id
Start:     { id };            // handed in by `App::new()`, to the channel "start"
```

An event sent to a thing that no receiver of the program is goes out: `app.handle(e)`
returns it, with `from`, the id of the thing that sent it, and the host sends its answer
there. Input and output are events like any other: a request goes out, and the answer comes
back in.

## A file read

```graph
Load:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };

Viewer: Receiver: Sender: {
    events_out: match events_in[-1] {
        l: Load => [Read: { to: files, path: l.path }],
        _       => [],
    },
    shown: match events_in[-1] {
        l: Load          => f"loading {l.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        _                => "",
    },
};
viewer: Viewer: { id };
```

```text
app.handle(Load: { to: viewer, path: "a.txt" })  → [Read: { to: files, path: "a.txt" }], from viewer
app.reply(read, ReadCompleted: { … })            → []    viewer.shown is the contents
```

The `ReadCompleted` comes back to the viewer because the viewer sent the `Read`: the host
answers to `from`. Waiting is a state: the newest event is a `Load`. There are no callbacks
or `await`, and a test is a history (`[Load: { path: "a.txt" }, ReadCompleted: { … }]`).
A late answer to an older `Load` is shown here; comparing `r.request.path` with the newest
`Load` fixes that.

## A timer while a door is open

A garage door, the door of [Machines](machines.md), asks the clock for a tick each second
while it is open:

```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };
StopTimer:  { id };

TimedDoor: Door: Receiver: Sender: { events_out: match [before.state, state] {
    [Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
    [Open, Closed] => [StopTimer: { to: clock }],
    _              => [],
} };
garage: TimedDoor: { id };
```

The change of state is the request, so nothing has to be cancelled by hand. `events_out` is
written for the newest step, so the state before it (`before.state`) and after it (`state`)
sit side by side. A machine sends for each of its steps: `Init`, when the program starts
(where `before.state` is `None`, which only `_` takes), and each event in `on`. The `Tick`s
the clock sends back come to the garage, which asked for them; they are heard but are not
steps, so a tick sends nothing.

## Clients

```graph
Request: { id, conn: Id, method: Str, path: Str };  // in, on "http"; conn is the client
Reply:   { id, status: Int32, body: Str };          // out, to the client

hello: Receiver: Sender: {
    listens_to: ["http"],
    events_out: match events_in[-1] {
        r: Request => [Reply: { to: r.conn, status: 200, body: f"hello {r.path}" }],
        _          => [],
    },
};
```

Each reply goes to the client that asked, whose id arrived inside the request: an id is an
address. A host makes the ids of its clients; a test stands one in with
`client: Entity: { id }`, and hands in `Request: { to: "http", conn: client.id, … }`.
