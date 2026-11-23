# htmx-demo: a shared to-do list

A small web application whose page is a program in the graph language. Open it in two
windows: what one does, the other sees, and only what changed is sent.

```
cargo run -p htmx-demo                  # http://127.0.0.1:8123
cargo run -p htmx-demo -- 0.0.0.0:9000  # another address
cargo test -p htmx-demo
```

What to click:

- **Add** something to do. The new row arrives in every window, at the top.
- **☐ / ☑** ticks an item. The numbers at the top change: each number that moved is one
  `text` op, and the row's box and line-through one op each.
- Type a note into a row's box, then press **↑** on it or on the row below. The row moves
  and the note is still in its box: the row in the browser was moved (one `move` op), not
  written again, because it has a `key`.
- **✕** deletes an item.
- Open a second window and watch "Watching" count it.

## How it is put together

| File | What it is |
| --- | --- |
| `src/board.graph` | The page, in the graph language: HTML elements and daisyUI components written as structs, and the list as a `Reducer` (book, "State"): its model, its messages (`Add`, `Toggle`, `Up`, `Delete`), and `step`, what each message does. A `check` at its end runs a list of messages when compiling. |
| `src/main.rs` | The server: a `graph_html::App` holding the page, a route for events, a stream of changes, the assets. |
| `src/tests.rs` | The routes asked as a browser asks them. |

The page is not a template with holes and nobody escapes anything: `span & { body:
todo.words }` is an element with a text inside, and a text is escaped where it is written.

Each button holds a message as plain data, `onclick: Toggle & { id: todo.id }`; it is not
written into the HTML. The button is drawn with its address (`data-graph-key="board/3/toggle"`)
and `graph-patch.js` (`GraphPatch.events('/event')`) posts the address and the event's name.
The server hands it to the app:

```rust
async fn event(State(server): State<Server>, Form(event): Form<Event>) -> (StatusCode, String) {
    match server.with_app(move |app| app.handle(&event)).await {
        Ok(ops) => { server.publish(ops); (StatusCode::NO_CONTENT, String::new()) }
        …
```

The app finds the button's message in the page as it last drew it, gives it to the list (the
nearest component with a contract: a row has none), keeps `(step & { was: model, message
}).now` as the new model, draws the list again and answers the ops that change the page.
Every open browser is sent them over one server-sent event stream (`/changes`); the first
thing a browser is sent there is the list as it is, to morph into.

How many browsers are watching is the one thing Rust gives the page (`app.give("watching",
…)`); the list keeps its model when it is given.

The app works the page out with the language's evaluator, on a thread of its own
(`graph_html::AppThread`; the evaluator is not `Send`). Mounting takes about 40 ms and an event
about 3 ms in a debug build. `crates/graph-html/README.md` says what generated Rust would
need instead.

Everything the page loads is served by the application from the copies in
`crates/graph-html/vendor` (daisyUI, Tailwind's browser build, htmx, idiomorph); nothing is
fetched from a CDN. Versions and checksums are in `crates/graph-html/vendor/VENDOR.md`.

## Limits

- The model is in memory: it is a demo.
- A new item goes first: appending it, `[..was.items, new]`, inside `Model & …` does not build
  yet (`crates/graph-html/README.md`, "What is not built").
