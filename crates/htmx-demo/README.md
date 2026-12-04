# htmx-demo: a shared to-do list

A small web application whose page is a program in the graph language. Open it in two
windows: what one does, the other sees, and only what changed is sent.

```
cargo run -p htmx-demo                  # http://127.0.0.1:8123
cargo run -p htmx-demo -- 0.0.0.0:9000  # another address
cargo test -p htmx-demo
```

What to click:

- **Add** something to do. The new row arrives in every window, at the bottom: one `Insertion`
  of that row, by its key.
- **☐ / ☑** ticks an item. The numbers at the top change: each text that changed is one
  `TextChange`, and the row's box and line-through one command each.
- Type a note into a row's box, then press **↑** on it or on the row below. The row moves
  and the note is still in its box: the row in the browser was moved (one `Move`), not
  written again, because it is known by its key.
- **✕** deletes an item.
- Open a second window and watch "Watching" count it.

## How it is put together

| File | What it is |
| --- | --- |
| `src/board.graph` | The program, in the graph language: HTML elements and daisyUI components written as structs; each item a thing of its own (it takes the `Toggle` its first button sends); the board, whose order is a rule over the topic `moves` (`Add`, `Up` and `Delete`) read at it; and the page, a `BrowserPage`. A `check` at its end reads the rule at moves written by hand when compiling. |
| `src/main.rs` | The host: the program on events (`graph_html::run::Running`), a route for events, a stream of changes, the assets. |
| `src/tests.rs` | The routes asked as a browser asks them. |

The page is not a template with holes and nobody escapes anything: `Span: { inner: words }`
is an element with a text inside, and a text is escaped where it is written.

No button holds an event (there is no `onclick`): each button is an element that takes its own
clicks (`Button: EventHandler: { …, send: match event { Click => Toggle, Init => None } }`),
and sends the program's own event for each: `Toggle` with no `to`, which goes to the nearest
thing around the button that takes it (the item), or `Up: { to: moves, which: n }` (a topic
the board's order is worked out from). The form takes the browser's `Submit` and sends `Add`.
Each is written into the HTML with its address (`data-at`), so the page script knows it
listens: `graph-patch.js` (`GraphPatch.events('/event')`) posts the path of the nearest such
element around the one clicked, the event's name and the element's value. The server finds
the element in the page as it is now and hands in the browser's event (`Click`, `Submit`) to
the nearest thing around it (the element itself first) that takes it:

```rust
async fn event(State(server): State<Server>, Form(posted): Form<Posted>) -> (StatusCode, String) {
    let e = BrowserEvent::from_json_path(&posted.at, &posted.name, posted.value)?;
    … run.event_for("page", &e) … run.handle(&text) …
```

What comes back for `browser` is the commands that change the page; every open browser is
sent them over one server-sent event stream (`/changes`). The first thing a browser is sent
there is the board as it is, to morph into.

How many browsers are watching is the one event Rust hands in of its own
(`Watching: { to: watching, now: 2 }`, into the topic `watching`); `viewers` reads the newest.

The program runs on the language's evaluator, on a thread of its own
(`graph_html::run::OnThread`; the evaluator is not `Send`). It keeps the program for the
whole run, its inputs growing in it, and an event takes a few seconds in a debug build (each
part of the page is watched, and looks at the end of each run); the generated `App` of a
program on events is to replace it.

Everything the page loads is served by the application from the copies in
`crates/graph-html/vendor` (daisyUI, Tailwind's browser build, htmx, idiomorph); nothing is
fetched from a CDN. Versions and checksums are in `crates/graph-html/vendor/VENDOR.md`.

## Limits

- The log is in memory, and grows with every event: it is a demo.
