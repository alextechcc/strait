# The page

A page in a browser is a thing outside the program too. It is not sent again each time
something changes: it is sent **commands** that change it where it changed
([Changing the page in place](../page/changing-the-page-in-place.md)). `html.graph` gives
`BrowserPage`: it sends the whole page when the program starts, and after that each part of
its `view` that can change asks for its own command, through an `EventOnChange` of its own on each
text, each attribute and each keyed list (its first look, `old: None`, asks for nothing).
Nobody writes those watches: `BrowserPage` finds the parts in its `view`. The page is a thing:
what its parts see goes into its input, and its `EventMapping`s send the browser a `Patch` for each.

## The first page, and a text that changes

```graph
include "html.graph";

Clicked: { id };
Clicks: Component: {
    steps: [Clicked; _],
    count: steps.len,
    view:  button: { onclick: Clicked, body: f"{count} clicks" },
};
clicks: Clicks: { id };
page:   BrowserPage: { id, view: div: { body: [h1: { body: "Clicks" }, clicks] } };
```

```text
App::new()                   → [Patch: { to: browser, changes: [Insert: { …, html: "<div>…</div>" }] }]
app.handle(Clicked → clicks) → [Patch: { to: browser, changes: [SetText: { …, text: "1 clicks" }] }]
```

The first page is one `Insert` of the whole page, the answer to `Start`. A click changes one
text, so the browser is sent one `SetText`. A thing shown on the page is a `Component`: it is
shown as its `view`. The page has an id of its own: its watches send their changes into its
input.

## A list of rows, an attribute, and how a row leaves

A keyed list is written as a member of a `body`, `ul: { body: keyed_rows: { rows } }`, and
watched as one part: a row added is one `Insert` of the row with its key, a row gone leaves
by its `on_removed`, a moved row is moved. The texts and attributes inside each row are
watched by the row's key, so a row put in or taken out changes nothing about the others:

```graph
Add:    { id, title: Str };
Toggle: { id };
Delete: { id };
Row: Component: {
    steps:   [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in steps].len % 2 == 1,
    deleted: steps is [.., _: Delete, ..],
    view: li: {
        on_removed: FadeOut: { ms: 200 },
        body: [
            input:  { type_: "checkbox", checked: done, onclick: Toggle },
            span:   { body: title },
            button: { onclick: Delete, body: "x" },
        ],
    },
};
Todos: Component: {
    steps: [Add; _],
    rows: OrderedMap: { pairs: [
        [added.place, Row: { id: id[added.place], title: added.title }]
        for added in steps.reversed
    ] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    view: ul: { body: keyed_rows: { rows: kept } },
};
todos:      Todos: { id };
todos_page: BrowserPage: { id, view: div: { body: [todos] } };
```

```text
app.handle(Add → todos)     → [Patch: { changes: [Insert: { at: […, { place: 0 }], html: "<li data-key=\"2\">…</li>" }] }]
app.handle(Toggle → row 2)  → [Patch: { changes: [SetAttribute: { at: […, { key: 2 }, { place: 0 }], name: "checked", value: true }] }]
app.handle(Delete → row 2)  → [Patch: { changes: [FadeOut: { at: […, { key: 2 }], ms: 200 }] }]
```

A `Toggle` changes one attribute, `checked`, so the browser is sent one `SetAttribute`. A
`Delete` takes the row out of `kept`, and the row leaves as its `on_removed` says: it fades
out over 200 ms instead of going at once. A row with no `on_removed` leaves with `Remove`.

(`added`, not `a`: with `html.graph` included, `a` is its link element, and a name something
says something about is read in a pattern, [Taking apart](../data/taking-apart.md); the
compiler warns, `W-PATTERN-READS`.)

## Clicks

An element's handler holds an event: `button: { onclick: Clicked }`. It is written alone in
the HTML (`<button onclick>`), so the browser knows the element listens; the event stays in
the program. The browser reports a click by where the element is (its path from the place
the page is shown in), the event's name and the element's value, and the host
(`graph_html::run`) finds the element in the page as it is now and hands its event in:

- to its `to`, when it has one (`onclick: Increment: { to: counter }`);
- else into the input of the nearest thing around the element: a value with an id of its own
  (`clicks` above, a row of a keyed list);
- given what the element sends as `value`, when the event has a field `value` nothing gave:
  the text typed (`oninput`, `onchange`, `onfocusout`), the first box of a form
  (`onsubmit`), or the key pressed (`onkeydown`).

```graph
include "html.graph";

Typed: { id, value: Str };
Greeting: Component: {
    steps: [Typed; _],
    typed: steps[0].value ?? "",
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
