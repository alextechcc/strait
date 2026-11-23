# htmx-demo: a shared to-do list

A small web application whose page is a program in the graph language. Open it in two
windows: what one does, the other sees, and only what changed is sent.

```
cargo run -p htmx-demo                  # http://127.0.0.1:8123
cargo run -p htmx-demo -- 0.0.0.0:9000  # another address
cargo test -p htmx-demo
```

What to click:

- **Add** something to do. The form is posted by htmx; the new row arrives in every window.
- **☐ / ☑** ticks an item. The numbers at the top change: the server sends one `text` op
  for each number that moved, not the summary again.
- Type a note into a row's box, then press **↑** on it or on the row below. The row moves
  and the note is still in its box, with the caret where it was: the row in the browser was
  moved, not written again, because it has an `id`.
- **✕** deletes an item.
- Open a second window and watch "Watching" count it.

## How it is put together

| File | What it is |
| --- | --- |
| `src/board.graph` | The page, in the graph language: HTML elements (`li`, `form`, `main`) and daisyUI components (`btn`, `stat`, `text_input`) written as structs, with htmx attributes as fields (`hx_post`, `hx_swap`). |
| `src/main.rs` | The server: the state, six small axum handlers, and `publish`, which tells every browser what changed. |
| `src/tests.rs` | The routes asked as a browser asks them. |

The page is not a template with holes and nobody escapes anything: `span & { body:
todo.words }` is an element with a text inside, and a text is escaped where it is written.
`hx_swap: "none"` is one of a set of texts, so a misspelt one does not build.

`graph!` turns the program into a Rust type, `Board`. Rust gives it the items and calls
`settle`, which works out only what reads what changed and says which parts of the page did:

```rust
let page = self.board.settle();
if page.summary_nodes_changed() {
    messages.push(Message::ops("#summary", before.as_slice(), page.summary_nodes().as_slice()));
}
if page.list_changed() {
    messages.push(Message::html("#items", page.list()));
}
```

Two kinds of change go to the browsers, over one server-sent event stream (`/changes`):

- **Ops**, where the shape of a part is fixed (the summary): its nodes before and after the
  settle are compared (`graph_html::patch::diff`), and what comes out is exact, for example
  `{"op":"text","path":[0,1,0],"text":"2 of 4"}`. Moving an item changes no number, so
  nothing is sent for the summary at all.
- **HTML to morph into**, where a part is as long as the data (the list): the browser
  changes the list it has into the new one with idiomorph, which keeps the elements whose
  `id`s are in both and moves them.

`graph-patch.js` (a small script, in `crates/graph-html/vendor`) applies both. htmx is used for
what it is good at: posting forms and clicks without a line of JavaScript in the page.

Everything the page loads is served by the application from the copies in
`crates/graph-html/vendor` (daisyUI, Tailwind's browser build, htmx, idiomorph); nothing is
fetched from a CDN. Versions and checksums are in `crates/graph-html/vendor/VENDOR.md`.

## Limits

- The list is sent as HTML and not as ops because a list of elements whose length arrives
  while the program runs has no Rust form yet (book section 16). When it has, the list's
  nodes will be compared like the summary's, and a moved row will be one `move` op.
- The state is in memory, and one lock guards it: it is a demo.
