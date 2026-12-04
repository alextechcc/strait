# The page

A page in a browser is a value outside the program too. It is not sent again each time
something changes: it is sent **commands** that change it where it changed
([Changing the page in place](../page/changing-the-page-in-place.md)). `html.graph` gives
`BrowserPage`, itself an `EventHandler`:

- at its first look (`event` is `Init`) it sends the whole page, and again each time a
  browser connects (the host adds a `Connected` to the topic `connected`);
- it watches each part of its `inner` that can change, each text, each attribute and each
  keyed list, with a `Changed` of its own (its `watched` the part, its `at` where the part
  is), and for each part that changed it sends the browser a `Patch` of that part's
  commands.

Nobody writes those watches: `BrowserPage` finds the parts in its `inner`, and its `match
event` names the changes of each in one arm, `c: in parts => …` (a set made of a list is its
members), so that is what it takes. The first look of each part (`old: None`) asks for
nothing, since the whole page has just been sent. The page is no element: it is the place the
host shows its `inner` in, so every path on the page starts there.

## The first page, and a text that changes

```graph
include "html.graph";

Clicks: EventHandler: button: {
    count: match event { Init => 0, Click => state.count + 1 },
    inner: f"{count} clicks",
};
clicks: Clicks: { id };
page:   BrowserPage: { id, inner: [h1: { inner: "Clicks" }, clicks] };
```

```text
App::new()                 → [Patch: { to: browser, changes: [Insertion: { …, html: "<h1>Clicks</h1>" }, Insertion: { …, html: "<button …>0 clicks</button>" }] }]
app.handle(Click → clicks) → [Patch: { to: browser, changes: [TextChange: { …, text: "1 clicks" }] }]
```

`Clicks` is a button that handles events: it is the element the page shows, and it takes the
browser's `Click`s on itself because its `match event` names `Click`. Its `count` is its own
field, which HTML never sees. The first page is the page's two nodes put in, what the page
sends at its first look; a click changes one text, so the browser is sent one `TextChange`.

## A list of rows, an attribute, and how a row leaves

A keyed list is written as a member of an `inner`, `ul: { inner: keyed_rows: { rows } }`, and
watched as one part: a row added is one `Insertion` of the row with its key, a row gone
leaves by its `on_removed`, a moved row is moved. The texts and attributes inside each row
are watched by the row's key, so a row put in or taken out changes nothing about the others:

```graph
Add:    { id, title: Str };
Toggle: { id };
Delete: { id };
Row: EventHandler: li: {
    words:   Str,
    events:  [Toggle | Delete; _],
    done:    [t for t: Toggle in events].len % 2 == 1,
    deleted: events is [.., _: Delete, ..],
    box: input: EventHandler: {
        id,
        type:    "checkbox",
        checked: done,
        send:    match event { Click => Toggle, Init => None },
    },
    remove: button: EventHandler: {
        id,
        send:  match event { Click => Delete, Init => None },
        inner: "x",
    },
    on_removed: FadeOut: { ms: 200 },
    inner:      [box, span: { inner: words }, remove],
};
Todos: EventHandler: ul: {
    events: [Add; _],
    rows: OrderedMap: { pairs: [
        [added.place, Row: { id: id[added.place], words: added.title }]
        for added in events.reversed
    ] },
    kept:  OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    inner: keyed_rows: { rows: kept },
};
todos:      Todos: { id };
todos_page: BrowserPage: { id, inner: todos };
```

```text
app.handle(Add → todos)         → [Patch: { changes: [Insertion: { at: […, { place: 0 }], html: "<li>…</li>" }] }]
app.handle(Click → row k's box) → [Patch: { changes: [AttributeChange: { at: […, { key: k }, …], name: "checked", value: true }] }]
app.handle(Click → row k's ×)   → [Patch: { changes: [FadeOut: { at: […, { key: k }], ms: 200 }] }]
```

A row is the `li` it shows. Its box and its × are buttons that handle events: each takes its
own clicks and sends one event of the program's own, with no `to`, which goes to the nearest
value around it that takes it: the row, whose `events` says it takes `Toggle` and `Delete`.
The row is known by `k`, the place of its `Add`. (Places count every event that went inside,
the `Changed`s the page hears among them, so on a page `k` is seldom 0.) A `Toggle` changes
one attribute, `checked`, so the browser is sent one `AttributeChange`. A `Delete` takes the
row out of `kept`, and the row leaves as its `on_removed` says: it fades out over 200 ms
instead of going at once. A row with no `on_removed` leaves with `Removal`. Its `words` are
its own field: named `title`, they would be written out as every element's tooltip.

(`added`, not `a`: with `html.graph` included, `a` is its link element, and a name something
says something about is read in a pattern, [Taking apart](../data/taking-apart.md); the
compiler warns, `W-PATTERN-READS`.)

## Clicks

The browser's events are made by the browser, outside the program, as the events Rust hands
in are: no field of an element makes one. The library's kinds of browser event are `Click`,
`DblClick`, `Input`, `Change`, `KeyDown`, `Submit` and `FocusOut`, each with the element's
`target` and the event's `time_ms`. An element takes them as any handler takes kinds: it is
an `EventHandler`, and they are the kinds its `match event` names (`saved: match event { Init
=> "", k: KeyDown: { key: "Enter" } => k.target.value }`), or, when it reads its events
without matching them, those its `events` says (`events: [Click; _]`). An `id` alone makes
nothing hear: it is identity only. Such an element is written with its address, so the
browser knows it listens.

The browser reports an event by where it happened, and it goes to the nearest value around
that element on the page, the element itself first, that takes it (the runtime refuses the
others, and the next one out is tried), as the browser's own events pass up to the elements
around. So a value that alone cares about the events inside it takes them itself, and no
element inside needs to handle anything:

```graph
include "html.graph";

Greeting: EventHandler: p: {
    typed: match event { typing: Input => typing.target.value, Init => "" },
    inner: [input: { value: typed }, f"Hello, {typed}"],
};
greeting: Greeting: { id };
```

The box is a plain `input`; what is typed into it goes to the `p` around it, which takes
`Input`. Three ways reach a value that cares about a click, and none of them makes an event
only to take it again:

- **it takes it itself**: the element the click is on, or a value around it, names `Click`
  in its `match event` (`Clicks`, `Greeting` above);
- **it reads a field**: a value elsewhere reads the field of the one that took it, as any
  value reads another (`total: clicks.count`);
- **it is sent the program's own event**: where it must tell several elements apart or step
  over events from several places in order, the element sends one with `send` (the row's box
  and ×). With no `to`, the event goes to the nearest value around the one that sent it that
  takes it, as the browser's do; with none, out to Rust. With `to`, it goes there.

The host reads the page as it is when the event arrives, so an event always means what the
page now says it means; an element no longer there hands nothing in.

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
