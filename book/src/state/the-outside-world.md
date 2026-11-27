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

A thing shown on the page is a `Component`: it is shown as its `view`. What is inside an
element is watched as one part when it is one text, nothing, or a keyed list of rows
([Changing the page in place](../page/changing-the-page-in-place.md)): a row added is one
`Insert`, a row that leaves goes by its `on_removed`. Give elements that come and go a
`key`, so that what is inside their element is followed this way ([Not built
yet](../limits/not-built-yet.md)).

## Clicks

An element's handler holds an event: `button: { onclick: Clicked }`. It is written alone in
the HTML (`<button onclick>`), so the browser knows the element listens; the event stays in
the program. The browser reports a click by where the element is (its path from the place
the page is shown in), the event's name and the element's value, and the host
(`graph_html::run`) finds the element in the page as it is now and hands its event in:

- to its `to`, when it has one (`onclick: Increment: { to: counter }`);
- else to the nearest thing around the element: a value with an id of its own (`clicks`
  above, a row of a keyed list), or the page itself;
- given what the element sends as `value`, when the event has a field `value` nothing gave:
  the text typed (`oninput`, `onchange`, `onfocusout`), the first box of a form
  (`onsubmit`), or the key pressed (`onkeydown`).

```graph
include "html.graph";

Typed: { id, value: Str };
Name: Receiver: Component: {
    typed: events_in[-1].value ?? "",
    view:  p: { body: [input: { oninput: Typed, value: typed }, f"Hello, {typed}"] },
};
```

Since the host reads the handler from the page as it is when the click arrives, a click
always means what the page now says it means; an element no longer there hands nothing in.

## Hosts

Three hosts run programs on events with the evaluator's runtime:

- **The web REPL**: a cell whose answer is a `BrowserPage` runs its program, and its page
  is clicked in the cell's frame. What comes back for `browser` is carried out on the frame
  (`GraphPatch.apply`), a `Read` for `files` is answered with a file the notebook can include,
  and a `StartTimer` for `clock` is kept by the page, which sends a `Tick` back each time it
  fires. The page's Graph view is the log. Run again after an edit, the notebook starts the
  page afresh and hands it the events handed in before (an event that no longer fits is left
  out).
- **`cargo graph run <file>`**: each line typed is an event handed in, and what it sends is
  printed; `:log`, `:show expr` and `:tick` are the host's own.
- **The web demo** (`crates/htmx-demo`): a page shared by every browser that has it open;
  each browser's clicks are handed in, and every browser is sent the commands.
