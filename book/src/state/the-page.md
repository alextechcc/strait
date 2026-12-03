# The page

A page in a browser is a value outside the program too. It is not sent again each time
something changes: it is sent **commands** that change it where it changed
([Changing the page in place](../page/changing-the-page-in-place.md)). `html.graph` gives
`BrowserPage`, itself an `EventHandler`:

- at its first look (`event` is `Init`) it sends the whole page, and again each time a
  browser connects (the host adds a `Connected` to the topic `connected`);
- it watches each part of its `view` that can change, each text, each attribute and each
  keyed list, with a `Changed` of its own (its `watched` the part, its `at` where the part
  is), and for each part that changed it sends the browser a `Patch` of that part's
  commands.

Nobody writes those watches: `BrowserPage` finds the parts in its `view`, and its `match
event` names the changes of each in one arm, `c: in parts => …` (a set made of a list is its
members), so that is what it takes. The first look of each part (`old: None`) asks for
nothing, since the whole page has just been sent.

## The first page, and a text that changes

```graph
include "html.graph";

Clicked: { id };
Clicks: EventHandler: Component: {
    events: [Clicked; _],
    count:  events.len,
    view:   button: { onclick: Clicked, body: f"{count} clicks" },
};
clicks: Clicks: { id };
page:   BrowserPage: { id, view: div: { body: [h1: { body: "Clicks" }, clicks] } };
```

```text
App::new()                   → [Patch: { to: browser, changes: [Insertion: { …, html: "<div>…</div>" }] }]
app.handle(Clicked → clicks) → [Patch: { to: browser, changes: [TextChange: { …, text: "1 clicks" }] }]
```

The first page is one `Insertion` of the whole page, what the page sends at its first look.
A click changes one text, so the browser is sent one `TextChange`. A value shown on the page
is a `Component`: it is shown as its `view`. `clicks` is both: a handler, with an input of
its own, shown as its view.

## A list of rows, an attribute, and how a row leaves

A keyed list is written as a member of a `body`, `ul: { body: keyed_rows: { rows } }`, and
watched as one part: a row added is one `Insertion` of the row with its key, a row gone
leaves by its `on_removed`, a moved row is moved. The texts and attributes inside each row
are watched by the row's key, so a row put in or taken out changes nothing about the others:

```graph
Add:    { id, title: Str };
Toggle: { id };
Delete: { id };
Row: EventHandler: Component: {
    events:  [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in events].len % 2 == 1,
    deleted: events is [.., _: Delete, ..],
    view: li: {
        on_removed: FadeOut: { ms: 200 },
        body: [
            input:  { type: "checkbox", checked: done, onclick: Toggle },
            span:   { body: title },
            button: { onclick: Delete, body: "x" },
        ],
    },
};
Todos: EventHandler: Component: {
    events: [Add; _],
    rows: OrderedMap: { pairs: [
        [added.place, Row: { id: id[added.place], title: added.title }]
        for added in events.reversed
    ] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    view: ul: { body: keyed_rows: { rows: kept } },
};
todos:      Todos: { id };
todos_page: BrowserPage: { id, view: div: { body: [todos] } };
```

```text
app.handle(Add → todos)     → [Patch: { changes: [Insertion: { at: […, { place: 0 }], html: "<li>…</li>" }] }]
app.handle(Toggle → row k)  → [Patch: { changes: [AttributeChange: { at: […, { key: k }, { place: 0 }], name: "checked", value: true }] }]
app.handle(Delete → row k)  → [Patch: { changes: [FadeOut: { at: […, { key: k }], ms: 200 }] }]
```

The row is known by `k`, the place of its `Add`. (Places count every event that went inside,
the `Changed`s the page hears among them, so on a page `k` is seldom 0.) A `Toggle` changes
one attribute, `checked`, so the browser is sent one `AttributeChange`. A
`Delete` takes the row out of `kept`, and the row leaves as its `on_removed` says: it fades
out over 200 ms instead of going at once. A row with no `on_removed` leaves with `Removal`.

(`added`, not `a`: with `html.graph` included, `a` is its link element, and a name something
says something about is read in a pattern, [Taking apart](../data/taking-apart.md); the
compiler warns, `W-PATTERN-READS`.)

## Clicks

An element that hears events is an `EventHandler` that takes the library's kinds of browser
event (`Click`, `DblClick`, `Input`, `Change`, `KeyDown`, `Submit`, `FocusOut`, each with the
element's `target` and the event's `time_ms`) as any handler takes kinds: those its `match
event` names (`saved: match event { Init => "", k: KeyDown: { key: "Enter" } => k.target.value
}`), or, when another value reads its events, those its `events` says (`title_box: input:
EventHandler: { id, events: [Change | (KeyDown: { key: "Enter" }); _] }`). An `id` alone makes
nothing hear: it is identity only. Such an element is written `hears`, and the host hands what
the browser reports on it, or on an element inside it, to the nearest `EventHandler` around
that takes it (the runtime refuses the others, and the next one out is tried). From Rust that `graph!` generates, the browser listens only for the kinds
and keys each element says, and only the fields the program reads cross.

An element's handler field holds an event: `button: { onclick: Clicked }`. It is written
alone in the HTML (`<button onclick>`), so the browser knows the element listens; the event
stays in the program. The browser reports a click by where the element is (its path from the
place the page is shown in), the event's name and the element's value, and the host
(`graph_html::run`) finds the element in the page as it is now and hands its event in:

- to its `to`, when it has one (`onclick: Increment: { to: counter }`);
- else into the input of the nearest `EventHandler` around the element (`clicks` above, a
  row of a keyed list);
- given what the element sends as `value`, when the event has a field `value` nothing gave:
  the text typed (`oninput`, `onchange`, `onfocusout`), the first box of a form
  (`onsubmit`), or the key pressed (`onkeydown`).

```graph
include "html.graph";

Typed: { id, value: Str };
Greeting: EventHandler: Component: {
    typed: match event { t: Typed => t.value, Init => "" },
    view:  p: { body: [input: { oninput: Typed, value: typed }, f"Hello, {typed}"] },
};
greeting: Greeting: { id };
```

Since the host reads the handler from the page as it is when the click arrives, a click
always means what the page now says it means; an element no longer there hands nothing in.

**Not built yet**: an element that hears the browser's events itself, narrowed by
`EventHandler` and taking the browser's kinds (`title_box: input: EventHandler: { id, events:
[Change; _] }`), is being built separately; a
plain element (`span: { id, … }`) hears nothing. Until then the handler fields above are how
a page hears the browser.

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
