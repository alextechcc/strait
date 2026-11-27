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

An event sent to a thing no receiver of the program is goes out: `app.handle(e)` returns it,
with `from`, the id of the thing that sent it, and the host answers to that.

## A request out, a reply in

```graph
Open:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };

Viewer: Receiver: Sender: {
    events_out: match events_in[-1] {
        o: Open => [Read: { to: files, path: o.path }],
        _       => [],
    },
    shown: match events_in[-1] {
        o: Open          => f"loading {o.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        _                => "",
    },
};
viewer: Viewer: { id };
```

```text
app.handle(Open → viewer)          → [Read: { to: files, path: "a.txt" }], from viewer
app.reply(read, ReadCompleted …)   → []              viewer.shown is the contents
```

Waiting is a state: the newest event is an `Open`. There are no callbacks or `await`, and a
test is a history (`[Open: { path: "a.txt" }, ReadCompleted: { … }]`). A late answer to an
older `Open` is shown here; comparing `r.request.path` with the newest `Open` fixes that.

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
address.

## The page

A page is a thing too: it is sent to `browser`, as commands that change the page in place
([Changing the page in place](../page/changing-the-page-in-place.md)). `html.graph` gives
`BrowserPage`: it sends the whole page when the program starts, and after that each part of
it that can change asks for its own commands, through a `Watch` of its own on each text and each
attribute. Nobody writes those watches: `BrowserPage` finds the parts in its `view`.

```graph
include "html.graph";

Clicked: { id };
Clicks: Receiver: Component: {
    count: events_in.len,
    view:  button: { onclick: Clicked, body: f"{count} clicks" },
};
clicks: Clicks: { id };
page:   BrowserPage: { id, view: div: { body: [h1: { body: "Clicks" }, clicks] } };
```

```text
App::new()                   → [Patch: { to: browser, changes: [Insert: { …, html: "<div>…</div>" }] }]
app.handle(Clicked → clicks) → [Patch: { to: browser, changes: [SetText: { …, text: "1 clicks" }] }]
```

A thing shown on the page is a `Component`: it is shown as its `view`. A keyed list of rows,
which `keyed_changes` moves and removes by key, is not watched as one part yet ([Not built
yet](../limits/not-built-yet.md)): its rows' texts and attributes are, by their places.
