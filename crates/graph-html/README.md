# graph-html

The HTML library of the graph language and its Rust side.

- `html.graph`: elements as structs (`p: { class: "lead", body: … }`), each an `Html` whose
  `html` is its text made from what is inside it; `Component`, `document`, the daisyUI
  components, the page's commands, and **`BrowserPage`**, a page on events.
- `src/patch.rs`: the tree of elements in Rust: written out, read back from an element's
  `html` (`parse`), and what changed between two trees, as `html.graph`'s commands; `vendor/graph-patch.js` does
  them in a browser.
- `src/commands.rs`: the commands a program works out (a `Patch`'s `changes`), read as
  `patch::Command`s.
- `src/run.rs`: **`Running`, a program on events with its pages** (below).
- `src/assets.rs`, `vendor/`: the files a page loads, vendored.

## Pages on events

The language keeps nothing between clicks: a program runs on events (book, "State: events in,
events out"). A page is a `BrowserPage`, a thing that sends the browser the whole page at the
start, then, after each event handed in, one command per part that changed (`TextChange`,
`AttributeChange`, `Insertion`, `Removal`, `Move`, an element's `on_removed`: `FadeOut`, …).

`run::Running` is the host's side, on the evaluator's event runtime
(`graph_compiler::book::events::App`):

```rust
use graph_html::run::{BrowserEvent, Out, Running};

let (mut run, first) = Running::from_file("todos.graph")?;   // `Start`: the first page
let (handed, out) = run.interact("page", &BrowserEvent::from_json_path(at, "click", None)?)?;
for o in out {
    match o {
        Out::Patch { page, commands } => { /* CommandsJson(&commands) to the browser */ }
        Out::Other(sent) => { /* a Read for files, a StartTimer for clock: run.reply(&sent, …) */ }
    }
}
run.page_html("page")?;   // the page now, for a browser that connects later
run.log();                // every event so far
```

- **Handlers.** An element's handler is a field `on` + the browser's event's name holding an
  event (`onclick: Toggle`). It is written alone in the HTML (`<button onclick>`): the
  browser knows the element listens, and the event stays in the program.
- **What a browser reports.** `GraphPatch.events(url)` posts each event on an element that
  listens: its path from the place the page is shown in (`at`, the steps of a command's `at`:
  `[{"place":0},{"key":"3"}]`), the event's name and the element's value. `Running::interact`
  finds the element in the page as it is now, reads its handler, and hands it in: to its
  `to`, else to the nearest thing around the element (a value with an `id` of its own), given
  the element's value as `value` when the event has a `value` nothing gave. An element no
  longer there, or one with no handler for the event, hands nothing in.
- **Hosts.** `OnThread` keeps a `Running` on a thread of its own (the evaluator is not
  `Send`) for a server whose handlers run on many threads (`crates/htmx-demo`). The web REPL
  runs its pages in a child process (`crates/graph-web/src/live.rs`).

Examples: `crates/graph/examples/state/*.graph` (two counters, a to-do list whose rows are
things and fade out, a file viewer) and `crates/graph/examples/state.rs`. Tests:
`tests/run.rs`, `tests/page_events.rs`, `tests/commands.rs`.

## Rust that `graph!` generates

The runtime above works the program out again with the evaluator for each event: right for
the notebook, tools and demos, not "pay for what you use". The generated `App` of a program on
events (book, "State", "In Rust") keeps only what each part needs, updated in place; the
generator does not write it yet. Rust that `graph!` generates gives an `Html` as its finished
text, read back as its tree (`patch::parse`) and compared (`patch::diff`).
