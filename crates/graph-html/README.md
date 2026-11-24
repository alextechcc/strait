# graph-html

The HTML library of the graph language and its Rust side.

- `html.graph`: elements as structs (`p: { class: "lead", body: … }`), each an `Html` whose
  `html` is its text made from what is inside it; `Component`, `document`, the daisyUI
  components, and the three **state contracts**.
- `src/patch.rs`: the tree of elements in Rust: written out, read back from an element's
  `html` (`parse`), and what changed between two trees, as ops; `vendor/graph-patch.js` does
  them in a browser.
- `src/app.rs`: **`App`, the runtime that keeps state** (below).
- `src/assets.rs`, `vendor/`: the files a page loads, vendored.

## State

The language keeps nothing between clicks. A component says how its state is kept by
narrowing with a contract; the host keeps it. The contracts are ordinary structs in
`html.graph`, told apart by their field `state`:

```graph
Fields:   Component: { state: "fields", start: {}, view: _ };
Reducer:  Component: { state: "reducer", model: _, start: _, update: { was: _, message: _, now: _ },
            keep_messages: Bool, messages: List, view: _ };
EventLog: Component: { state: "log", events: List, view: _ };
```

Any of them may also have a `key`. An element's handler is a field `on` + the event's name.
A handler holding a text is an attribute, and stays one (a script, for the browser). A handler
holding anything else is data for the runtime and is not written out:

| Contract | The handler holds | The runtime keeps | On the event |
| --- | --- | --- | --- |
| `Fields` | a struct of some of the component's fields | the fields in `start`, then those given | gives them (each replaces its field); `was: { … }` in the handler is compare-and-set |
| `Reducer` | a message | `model` (and `messages`, with `keep_messages: true`) | `model` becomes `(update: { was: model, message }).now` |
| `EventLog` | an event | `events` | the event is added at the end |

- **Routing.** An event goes to the nearest component around the element that has a
  contract. A component without one (a row that only shows) passes it out. When a component
  does not take it (its `update` has no `now` for that message, its `events` cannot hold it,
  its fields refuse it), it goes on out to the next component. When no component takes it,
  `handle` answers `AppError::Refused`, naming the event and why each component refused. It
  is never dropped silently.
- **Keys.** A component's state is kept by its path: the `key` of each component with a
  contract around it, and its own (`#n`, its place, when it has none). A path that is no
  longer drawn loses its state.
- **Addresses.** An element with handlers is drawn with `data-graph-key` (its component's
  path, the `key`s of the elements around it in that component, and its own `key` or `id`,
  else `#n`, joined with `/`) and `data-graph-on` (the events it handles). The handler itself
  never goes to the browser. The runtime reads it from the page as it last drew it, so a
  click means what the page now says. Two clicks before a browser has redrawn are both
  applied to the state as it is. Over a network, a `Fields` handler can still say what it was
  worked out from (`was`), and is refused when that no longer holds.
- **`value`.** A handler that waits for a field `value` (`oninput: { value: Str, draft: value }`,
  or a message `Add` with `value: Str`) is given what the element sends as `value`: the text
  typed (`input`, `change`, `focusout`), the first field of a form (`submit`), or the key
  pressed (`keydown`: `Enter`, `Escape`, `a`). A `Fields` component that has no field
  `value` is not given it. `graph-patch.js` sends `click`, `dblclick`, `input`, `change`,
  `submit`, `keydown` and `focusout`, one at a time in the order they happened, and after a
  change gives the focus to an element drawn with `autofocus` that was not there before.

```rust
use graph_html::app::{App, Event};

let mut app = App::from_file("counter.graph", "page")?;
let page = app.render();                            // { html, nodes: the tree }
let ops = app.handle(&Event::click("a/inc"))?;      // Vec<patch::Op>, for graph-patch.js
app.give("watching", "2")?;                         // an input Rust gives the page
app.undo("k")?; app.replay("k")?;                   // a Reducer that keeps its messages
app.state("a");                                     // Some(State::Reducer { model: "1", .. })
let kept = app.states();                            // what every component keeps, by path
app.restore(&kept)?;                                // given back (a new App, the program changed)
App::with_files(source, files, "page")?;            // includes read only from `files`
App::with_program(program, source, files, "page")?; // a program already worked out
```

`AppThread` holds an `App` on a thread of its own for a server whose handlers run on many
threads (`crates/htmx-demo`). `Event` and `State` are serde values with the feature `serde`,
for a host that sends them as JSON (the notebook). In a browser, `GraphPatch.events(url)`
posts each event as a form, and `GraphPatch.listen(url)` applies the ops a server sends.

Examples: `crates/graph/examples/state/*.graph` (one counter for each way, and one model for
the whole page) and `crates/graph/examples/state.rs`. Tests: `tests/app.rs`.

## Two ways to work a page out

`App` works a page out with the language's **evaluator** (`graph_compiler::book::data`): it
mounts the program's text, gives each component its state as a value written in the
language, and walks the evaluated page. That is right for the notebook and for a first
version, and it builds every page the book can write. It is not "pay for what you use": the
evaluator is in the binary, a page is compiled when it is mounted (about a second for a page
with the daisyUI components), and each event is worked out again by the evaluator.

The other way is **generated Rust**: `graph!` makes a Rust type for each exported struct
(book section 12), and the runtime would call it instead. `App`'s public API (`render`,
`handle`, `give`, `state`, `undo`, `replay`) says nothing about which way is used, so a
generated backend can be put behind it unchanged. What already goes through generated Rust:

- **A reducer's `update`** whose model and message have Rust forms. `examples/state.rs`
  exports the counter's step (`Count`, `Inc | Reset`) and runs +1, +1, reset, +1 as Rust,
  with the same answer as the runtime. A host can keep such a model itself today.

What blocks the rest (book section 16, "Not built yet"):

1. **A struct waiting for a field inside an output.** A placed component (`counter: { key:
   "a" }`, still waiting for its `model`), a handler that waits for `value`, and a view whose
   handlers hold messages are all outputs Rust cannot hold yet. The runtime needs, for each
   component, a Rust function from (inputs, state) to its view.
2. **Lists of elements from Rust, kept as state.** A `body` that is `[item: { todo: one }
   for one in model.items]` is written out by generated Rust (the reactive page's comments),
   but its handlers are not (point 5).
3. **`Bool` attributes given by Rust** (`checked: done`), and a part that is left out when a
   value from Rust says so (`card`'s `title`): a list part that may be there or not has no
   Rust form.
4. **A choice of messages as a stored field**: a model or message that is `Inc | Str`, a
   choice of a struct and a value, has no Rust form. `Inc | Reset` and structs told apart by
   a known field (`Add | Toggle`) do.
5. **Handlers as data in the tree.** Generated Rust gives an element as its `html`, which
   carries only attributes (texts). A generated view would also need each element's
   handlers, keyed by address: a second output next to the `html`.

Until those are built, a page whose state matters for speed or binary size keeps its model
in Rust and runs the exported `update` itself, and uses `App` where the evaluator is
acceptable (the notebook, tools, demos).

## What is not built

- An attribute given a `Bool` not known when compiling (`checked: todo.done`) does not
  build (`E-NOT-LIST` in `attrs_of`): choose between two elements with `match`.
- A `body` that is a `match` of two lists on a value not known yet runs the compiler out of
  memory; spread it (`body: [..match x { … }]`). A spread `match` followed by more members
  (`[..match n { 0 => [], _ => [a] }, b]`) is `E-NOT-LIST`; a single member chosen by
  `match` works. A `Component` whose `view` is a `match` of two elements overflows the
  compiler's stack; put the `match` inside an element. (Found writing TodoMVC:
  `IMPLEMENTATION_LOG.md`.)
- A `match` over a list not known yet with an arm `[.._, last]` is not seen to cover every
  list (`E-MATCH`); `[0, ..[at + 1 for at in resets]].max` says the same as the event log's
  `since`.
- The runtime compiles the program again after it has made a million terms or been asked
  twenty thousand expressions (each a state it was given): the evaluator only adds to what
  it has made. States are kept as text, so nothing is lost.
