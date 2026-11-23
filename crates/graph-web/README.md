# graph-web: the web REPL

    cargo run -p graph-web -- 0.0.0.0:8790

**Show definition.** Ctrl+click (⌘+click on a Mac) a word in a cell, or press Alt+Enter with
the caret in it, or a cell's **def** button (the way on a phone; long-press stays the
browser's selection): a peek shows where it is defined (a cell, with **go to** and **back**;
the library's source and its Library entry; or a field the compiler provides, or a word of
the language) and its value. Plain clicks place the caret as before. `POST /api/definition`
answers with the compiler's own name resolution (`src/definition.rs`,
`graph_compiler::book::definition`), in the sandboxed worker; tests in `tests/definition.rs`.

## The selection, hover cards, the menu

One selection drives the editor, the Rust and the graph. A click, a tap or a move of the
caret onto a name or field selects it (not typing); the compiler resolves it
(`/api/definition`, which answers with `uses`, every place in the cells that writes the same
thing by the compiler's resolution, `graph_compiler::book::definition::uses_at`, so a field
`count` of one struct is not a use of another's; `doc`, the doc comment where it is
defined; and `tree`, what a name of the program is worked out to). Every use is marked in
the cells; the **Rust · Graph** panel (beside the notebook: the Rust above, the graph
below, a divider between them that is dragged or moved with the arrow keys and kept; on a
phone a Rust | Graph switch) shows the name's Rust and centres it in the graph, lighting
what it reads and what reads it and dimming the rest, without a new layout. Esc clears it;
with nothing selected the Rust is the whole expansion.

**View Rust implementation** (`/api/rust_for?name=…`): the Rust `graph!` writes for one name
as if the program exported it (the program with `export name;` added, through the same code
generator as `cargo graph expand`): the items about it (its struct, its `impl`s, its
`Inputs`/`Outputs`) and every item of the expansion they name, followed in turn; or the
compiler's reason it has no Rust form. A crumb goes to the whole expansion with its items
marked; **pin as tab** opens it as a read-only `name.rs` tab. Kept for the program it was
made from. Tests: `tests/rust_for.rs`.

**Hover cards.** Over a word of the code, after a short rest (so passing over text opens
nothing): its definition as written and where, what it is worked out to (in Runtime, with the
values given; a struct's fields open and close), and the first paragraphs of its doc comment,
with go to, uses, docs and Rust. Over a value after ⟶: the whole value. A card stays while
the pointer rests on the word, the value or the card, and goes when the pointer has left them
all for a moment, or on Esc or a click elsewhere; a click on a value pins its card. It never
moves the caret, and the same holds in Runtime. On a phone a tap opens it.

Nothing that happens because values changed scrolls the notebook or the page: a redraw
keeps the selection without scrolling to it, and the Rust pane, the peek and the tab bar
scroll only themselves. `tests/browser/examples.mjs` loads every example in both modes, at
desktop and phone width, and checks that no error reaches the page and that each input has
its editor. Only what you do (go to definition, find uses, a node picked in the
graph, an example tried) scrolls to what it shows.

**A card's fields.** The card shows a value as the view does: its own data fields, those
its definition writes and those of what it narrows (`kitchen: Room & { w: 3, h: 4 }` shows
`w`, `h` and `area`). Left out are the fields that back the language's notation (`add`,
`sub`, `mul`, `div`, `rem`, `eq`, `cmp`, `repr`, `display`), the fields every value of its
kind has (a list's `len`, `sum`, …), and the ones the compiler works out (`fields`, `type`,
`graph`). The card's **all fields** toggle (kept in the browser) lists every field the value
has, each with its value and where it comes from: written by its definition, from another
definition of the program (`from Room`), from the prelude (`prelude.graph:122 (Template)`:
of the library's structs that write it, the one that writes most of the value's fields), or
provided by the compiler. `/api/definition` gives them as `fields` (`origin`, `at`, `value`).

**Right click** (a long press on a phone) on a name: Go to definition (F12), Find all uses
(Shift+F12, with a count), Show docs, View Rust implementation (Alt+R), Show in graph, Peek
definition (Alt+Enter). Shift+right-click, or a place that is no name, keeps the browser's
own menu. Ctrl+click and the peek work as before.

## Docs

The **Docs** pane reads doc comments (book section 2: `///` documents the statement or
field after it, `//!` the file) and lays them out as rustdoc lays out a crate: a sidebar of
the items of the file open (sets, names, tags), a page for a file (its overview and a table
of its items with their first lines) and a page for an item (its definition as written, its
docs, its fields), crumbs (libraries › file › item), back and forward (Alt+←/→), and a
search over every book. It covers the library (`library`), the libraries this page has
(`units.graph`, `html.graph`, `notebook.graph`) and the notebook's own cells and tabs, which
it follows as they are written; a cell clicked shows its items. Examples are shown, not run:
to try one, write it in a cell. Endpoints:
`GET /api/docs?file=…` and `POST /api/docs` (a tab's text), `GET /api/libraries`.

**+ library** (the notebook's header) lists the libraries, each with the first line of its
`//!` doc comment, searchable; picking one writes `include "name.graph";` at the top of the
cell last written in (or a new first cell) and opens it as a tab, with the files it includes
(`/api/library_tabs`); the library every program has opens its docs. A file that is only a
part of an example (`pace.graph`) is put into the notebook as cells, not a tab.

## The preview and Runtime

**What a cell shows** follows IPython's rule: only what its last line leaves without a `;`
(`x: 3` shows 3, `x: 3;` nothing, `x + 1` its value), under the cell. A cell that shows a set
(a definition such as `Item: { name: Str }`, an input, a set nothing reads) shows it as
written, in both modes; only what follows from the inputs (a question, or a name whose
statements use an input or a name that follows from one) says "waiting for its inputs…"
until they are given. A statement written
last without its `;` is still a statement: the notebook puts the `;` back (`.graph` files
end every statement with `;`). Tests: `tests/shown.rs`.

**Runtime state inline.** In Runtime, a value narrowed by the values given is written right
where its set is, as one more `:` with the value faded: `n: Int32` given 7 reads
`n: Int32: 7`, `total: price * qty` reads `total: price * qty: 15`, and a field of a struct
written in braces gets it after its own set (`{ element: Str: "foo" }`). Only runtime state
is shown: what the program decides by itself (`ann: Adult & 30`, `table: { element:
"table" }`, `whole: third * 3`) never gets an inline value, in either mode, and while
writing there are none at all. Which is which is the compiler's: with values given,
`/api/tree` gives each node its `base`, its value without them; a node whose value differs
from its `base` is runtime state. A value is a decoration of the highlighted copy of the
text, never text (the caret, a selection and a copy do not take it); what follows it on its
line (`,`, `;`, a comment) is drawn again after it. One longer than the room on its line is
cut, and hovering shows it whole. `/api/tree` gives each name's place (`lines`: its cell,
the lines of its statement, where its expression ends, and the same for each field written
in braces). Tests: `tests/inline.rs`, the unit tests of `definition.rs`. A value that cannot
be drawn is left out and never stops the notebook. Comments are only comments: nothing reads
them.

**Runtime** (the big ▶/⏸ button left of the file tabs; its name says "Runtime: on" or "off")
is the same editor, with the text read-only. A cell that defines inputs of the program has
an **Inputs** box on top of its code: each input by name with its editor (a list's rows
added and taken away, a struct's fields, a choice's alternatives). Everything else works as
while writing: hover cards, the caret, the marked uses, the menu, F12, the Rust and the
graph following the selection. An input is a name the program writes as a set and nothing more, and takes as a value:
read by a computation (`total: qty * price`, `f"hi {name}"`, a question such as `age + 1`)
or given whole to a field of a value of the program (`order: { qty, name }`). Once given, its
value shows after its set; every value it narrows shows after its own, flashing when it
changes (its old value is in its tooltip), on every line of every cell it reaches. A name
used only as a set (beside `&` or `|`, as a list's members, in a pattern, or as a field of a
definition such as `Order: { mode: Mode }` used with `&`) is a definition, not an input; a
name computed from others is not an input either (`values::roles`). The program's inputs
are plain names, so an example puts them in its first cells and gives them to its structs
(`examples/inputs.graph`, `plain_page.graph`, and the notebook versions of the book's case
studies, `page_notebook.graph` and `sensor_notebook.graph`; the book's own files stay as
they are).

An input not given is its set, and so is everything that follows from it. Its editor is
shown faded, at where it could start (the `Default` of its store when that is in the set,
else the least member that can be named; the language has no way to write a set with a
starting value, so nothing is started), with **give**; editing it, or **give**, gives what
it holds, and ✕ takes it back. An empty text is a value like any other. A value given
narrows every set that follows from it, down to one value, in the same place: what narrowed
flashes, with the set it was beside it for a moment (and in its tooltip). Runtime off: the
values given are kept but not applied.

Every editor is drawn by one renderer (`make` in `page.html`), by recursion, over a `Ui`
schema of the crate `graph-ui`: the schema a Rust type gives with `Interface::interface()`.
For an input of the program the server makes it from the compiler's description of the
input's set (`graph_compiler::book::view::InputShape`; `src/ui.rs`, sent as `ui` by
`/api/tree`, beside the older `shape`), not from how the set is written. Each kind is drawn
the same wherever it is, at the top or inside a list, a struct or a choice:

- `str` (`Str`, a regex): a box between double quotes, always; what is typed is the text
  itself, so quotes and backslashes typed are part of it;
- `int`: a number box with its set after it, within the set's bounds; fewer than 16 members
  (`in 0..=9`) is a list to pick from; `float`: a box that takes a number (`NaN` and `inf`
  can be typed, and are refused: the language does not write them); `bool`: a checkbox;
- `oneof` (a choice of texts or numbers, `"a" | "b"`) and `enum` with nothing more to give
  (tags, `Red | Green`): a list to pick from, a text shown quoted;
- `option` (`T | None`): None or Some, then the editor; `enum` (`Int32 | "auto"`, a choice
  of structs): the alternative, then its editor or its fields;
- `list` (`[T; <= n]`), `map`, `set`: rows of the member's editor, no more than the set
  allows; `struct`: its fields;
- `expr`, anything else: a value written in the language.

What an editor holds travels as JSON in the schema's form (a given value of kind `"ui"`),
and the server writes it in the language for the program (`ui::shape_text`); `/api/tree`
gives back what each editor holds (`value`). A value given another way (a form of a page,
kind `"Str"`, `"Float64"` or `"value"`) is taken as before.

A value the program refuses is not taken: the last one taken stays, and the editor says why
in the compiler's words, with the lines of the values given called "the value given" (the
program's lines are not the cells' lines, so they are left out), and a list refused for one
of its members naming that member (``member 2 of `tags` (`tags[1]`)``).

**Tabs.** A notebook holds files as tabs beside its own cells. `include "units.graph";` in
a cell reads the tab named `units.graph` (a tab's own includes too), so an include is a file
you can open. An example that includes files opens a tab for each, and for what those
include (`examples::example_tabs`; the bundled files' includes are written by name). A
tab's cells are edited like the notebook's, and the notebook is worked out again; **+ file**
adds a tab, and the tab's **rename** (what includes it follows) and **✕** change or close
it. The tabs stay with the session (`/api/notebook` sends and gives them as `tabs`), and are
the files of every compile, set in the worker from its job. Show definition on a name of an
included file opens its tab at its line. The library's docs are in the Docs pane. Tests in
`tests/tabs.rs`.

**Cells, as in Jupyter.** Esc leaves a cell's text with the cell picked (command mode);
then A adds a cell above it, B one below, D D deletes it, M makes it a Markdown cell and Y
a code cell again, ↑/↓ or K/J pick the cell above or below, Enter writes in it again, and
Shift+Enter runs and goes to the next (in a cell's text too; everything is checked again
anyway). A cell is added one way: the **+** in the gap above a cell (on hover or focus)
or after the last cell, or A/B in command mode. Each cell's toolbar has M↓/{ } (Markdown or
code), ▾/▸ (hide or show the output), ⋯ (insert above or below, move up or down, show
definition, run every cell) and ✕ (delete; D D in command mode); always shown on a phone.
Cells are bounded boxes on the page's background: a bar on the left is the accent when the
cell is picked (command mode, Esc) and the editor lights up while it is written (edit mode);
the code colours have at least 4.5:1 contrast on the editor's background in both themes. A **Markdown** cell shows its text rendered (headings, paragraphs, lists, quotes,
tables, rules, inline code, emphasis, links to the web or this page; nothing in it is
taken as HTML: every text is escaped first) and is written on double-click or Enter, and
rendered again on Shift+Enter or when it loses focus. A fenced code block is an example in
the language, highlighted as a cell is (unless its info string names another, as
```` ```text ````). The
server keeps it with the session (`type: "markdown"`) and the program sees it as empty. A
scripted browser check of cells, previews, Markdown and Runtime:
`tests/browser/cells.mjs` (headless Chromium through playwright-core; see its header). The
faults a bug hunt found (the Docs pane loading, Runtime and the read-only tabs changing
nothing, a cell moved, .ipynb files that are not quite notebooks, completion, number boxes,
list rows, the marks after a resize) are checked by `tests/browser/regressions.mjs`.

**Outputs.** Each answer comes with a Jupyter MIME bundle (`bundle`: `text/plain` always,
`text/html` for a page). The output area shows the text, a page in a sandboxed frame, and
any of the richer kinds a bundle carries: `application/vnd.vegalite.v5+json` (drawn by
vega-embed when the page has `window.vegaEmbed`, else its spec), `image/svg+xml` and
`image/png` (as images), `text/markdown`. The hook for more is `window.graphOutputs`:
`renderers[mime] = (box, data) => …`, `order` (richest first), and `htmlHead` (put in the
head of every HTML output's frame, for a vendored stylesheet). What a cell's value maps to
is meant to come from the HTML components' notes (`docs/notes/NOTEBOOK_OUTPUTS.md`).

**.ipynb.** **save .ipynb** writes the notebook as a Jupyter notebook (nbformat 4.5): code
and Markdown cells, each code cell's output (`execute_result` with its bundle, or `error`),
collapsed outputs, and the file tabs in the notebook's metadata (`metadata.graph.tabs`);
**open .ipynb** reads one back (raw cells as Markdown). Tests: `tests/jupyter.rs`.

The **Examples** menu opens an example as a literate notebook (`examples::example_notebook`):
a run of `//!` lines (the file's doc comment, which the program means the same without) is a
Markdown cell, and runs parted only by empty lines are one cell; every other block is a code
cell as written, its `///` doc comments on the statements they document (the Docs pane and
hover show them) and its `//` comments kept. A code cell shows the value of its last
statement: the loader writes that statement without its `;`, which the notebook reads as the
same statement, shown (not after `tag`, `include`, `export` or `extern`). `/api/example`
gives the cells as the file writes them (`cells`, the prose as `//!` lines) and as the
notebook does (`notebook`, `{ code }` or `{ code, type: "markdown" }`). `tests/examples.rs`
checks that every comment is kept and every cell builds; a result an example pins is pinned
by a second statement about the same name (`whole: 1;`), which does not build when wrong.
Tests of the inputs: `tests/inputs.rs`, and in a browser `tests/browser/inputs.mjs`.

## The Visualizer panel

The graph (the lower half of **Rust · Graph**) draws the steps left when the program runs for a
name (`/api/steps?name=…`: each step's operation, text, the steps it reads, its statement and
the field it computes) as a directed graph. Wheel or pinch zooms, dragging pans (on a step
too, so a phone pans wherever the finger lands), and the buttons zoom, **fit** the whole
graph, change the direction (**auto** picks whichever of left-to-right or top-to-bottom
shows the graph larger in the panel; **→** and **↓** fix it) and **reset** (open every group,
lay out again, fit). **find a step…** fades all but the matching steps; Enter goes to the
next one (Shift+Enter back). **groups** frames the steps of each statement; tapping a frame
closes it into one box, and tapping that opens it again.

Inputs, outputs (the fields of the value asked for, and steps nothing reads), computed
steps, known constants, tests (`<`, `==`, `is`, `has`, …) and choices are drawn each in
their own shape and colour (the key is under the graph), in the page's light or dark
colours. A step that is a field shows its value from the cells' previews; clicking a step opens
it there, and clicking a row there selects its steps here. When an input is edited, the
steps whose value changed flash and take their new values without moving. When the program
changes, steps keep their identity (made from what they are and what they read): what
stayed moves to its new place, what is new appears next to what it reads, and the zoom
stays where you put it (until then the graph is kept fitted).

**Panels.** [Dockview](https://dockview.dev) 8.8.3 (`dockview-core`, MIT, no dependencies;
vendored in `src/vendor/dockview` with its checksums) docks the panels: Notebook, Rust:
Types, Rust: Impls, Graph, Docs and the Assistant. Any tab can be dragged into another
group's tabs, to a group's edge or the window's (a new split); the layout is kept in the
browser and read back at the next visit (one that cannot be read gives the default:
the notebook, and the others as tabs on its right, Rust: Types in front); Panels… →
Reset the layout gives it again. A pane is kept whole while its tab is behind another or closed,
and the page finds a pane's parts by id wherever the docking holds them, so the page starts
whichever pane is in front (`tests/browser/startup.mjs`: each pane in front, desktop and
phone, then every pane opened). On a phone the panels are tabs of one group and are not dragged. Rust: Types holds
the data shapes of the expansion (structs, enums, type aliases, constants), Rust: Impls its
logic (impls, functions, the macros that write impls); `/api/rust` and `/api/rust_for` give
both (`graph_repl::repl::split_kinds`). A selection, or View Rust implementation, brings the
pane that holds the name's own items to the front when a Rust pane is in front; a redraw
because values changed never does. Tests: `tests/browser/dock.mjs` (a tab dragged to the
bottom edge and onto another group's tabs, closed and opened again, the layout over a reload,
a broken saved layout, a phone).

**The prelude.** `prelude.graph` is a read-only tab, always first after the notebook: the
source of the library every program has (`/api/prelude`), highlighted, with hover cards. Go
to definition on a library name (`sorted`, `Html`) opens it at that name's line; the docs
are a click away on the card.

**Examples** open with their Markdown cells rendered (`notebook` from `/api/example`).

**Libraries.** [Cytoscape.js](https://js.cytoscape.org/) 3.34.4 (MIT) draws the graph and
[elkjs](https://github.com/kieler/elkjs) 0.12.0 (EPL-2.0) places it with ELK's `layered`
algorithm, in a Web Worker. Both are vendored in `src/vendor/` (with their licenses and a
README saying where they come from and how to update them), compiled into the binary and
served from `/vendor/` (cached by the browser for a day), so the page works offline on the
LAN. Why these:

- ELK `layered` is the strongest open layered (Sugiyama) layout for directed dataflow
  graphs: crossing minimisation across layers, Brandes–Köpf node placement, nested groups
  laid out with the edges between them (`INCLUDE_CHILDREN`), separate pieces packed to the
  panel's shape, and a model-order option that keeps a relayout close to the last one.
  dagre (the usual alternative, through `cytoscape-dagre`) is smaller but has weaker
  crossing minimisation, poor support for groups, and has seen little maintenance.
- Cytoscape.js draws on a canvas, so hundreds of nodes zoom and pan at 60 fps (a 363-step
  graph: laid out and drawn in about 0.3 s, 16 ms a frame while zooming), with touch
  gestures built in and styles given per kind of node. ELK is called directly (no
  `cytoscape-elk` adapter), so the page decides how positions are applied: animated, and
  not at all when only values change.
- The cost is size: `elk-worker.min.js` is 1.6 MB (fetched once, by the worker, then cached),
  `cytoscape.min.js` 0.4 MB.

A graph whose steps mostly read the same one or two inputs (a struct of many fields each
worked out from `a` and `b`) is still long in one direction; zoom, **find** and **groups**
are the way around it.

## The Assistant panel

The **Assistant** panel (Panels… → Assistant) is a chat with a local model about the
notebook. Ask it for a change ("add a field doubling x") or a question about the language.
It reads the cells, the book and the library, tries its change in the same sandbox every
compile runs in, and makes it: there is no Accept. A change is made in the notebook at
once, as your own edit would be, so the notebook runs again. Each one is a line in the
conversation, folded ("edited cell 3 (+4 −1)", "added a cell after cell 2 (+5)", "deleted
cell 4 (−3)"); opened, it shows why, whether the notebook still runs with it, the diff, and
**undo this change** (the cell as it was before, a new cell out again, a deleted one back
in its place). Checked in a browser, with the chat answered by the test, by
`tests/browser/assistant_changes.mjs`. The undo is not an approval: nothing waits for it. A change read again (the
stream opened again, the page loaded again) is not made twice. **Stop** ends an answer. The conversation is
kept in the browser for the notebook's session; **clear** forgets it.

What it can do: read the cells, run a changed copy of the notebook in the sandbox (same
limits as any compile, `include` refused), search and read the book (the pages of `book/`,
built into the program, by chapter and page), read the library's entries, and edit, add and delete cells (the tools are still named `propose_edit`, `propose_new_cell` and `propose_delete`; for the rest of an answer they read the notebook with the changes made).
What it cannot do: change anything without you, read or write files, run commands, or
reach the network. Its only way out is the changes to cells, each of which you see and can undo.

### Starting the model

The model is Swift Bonsai 2, served by llama.cpp's server in Docker
(`deploy/llm/docker-compose.yml`, container `newlang-llm`, on `127.0.0.1:8091` only):

    NEWLANG_LLM_KEY_FILE=/path/to/api_key docker compose -f deploy/llm/docker-compose.yml up -d

Then start the REPL with the same key file:

    NEWLANG_LLM_KEY_FILE=/path/to/api_key cargo run -p graph-web -- 0.0.0.0:8790

The key is read from that file at each request, sent only to the model server, and never
logged or sent to the browser. Other settings, as environment variables or flags:

| Variable | Flag | Default |
| --- | --- | --- |
| `NEWLANG_LLM_KEY_FILE` | `--llm-key-file` | none (the panel says the key is missing) |
| `NEWLANG_LLM_URL` | `--llm-url` | `http://127.0.0.1:8091` |
| `NEWLANG_LLM_MODEL` | `--llm-model` | `swift-bonsai-2` |
| `NEWLANG_LLM_EFFORT` | `--llm-effort` | `medium` (`low`, `medium`, `high`, `xhigh`) |

The panel's dot says how the model is: ready (green), asleep or loading (amber: the server
sleeps after 15 minutes idle, and the next request wakes it, which takes a little while),
busy with someone else's request (with your place in the queue), or offline (red, with the
command to start it).

### A request runs on the server, not on the connection

A request is a job of the server. Sending starts it (`POST /api/assistant/chat` answers
`{ "turn": N }` at once, or `{ "error" }` with 400, 409, 429 or 503), and it runs to its end
(an answer, **Stop**, or a limit) whether or not a browser is listening. Every event it
gives is kept in order, numbered, in the turn's log. The panel reads the log as a stream,
`GET /api/assistant/events?turn=N&after=K`: server-sent events with `id:` lines, first the
ones after `K`, then the rest as they come, ending after `done` (`Last-Event-ID` works in
place of `after`). When the stream breaks (a phone's screen going off, a tab put away, the
network dropping), the panel says "reconnecting…" and opens it again after the last event
it has. It retries with backoff (1 s up to 15 s), and right away when the page is shown
again, comes back online, gets focus or comes back from the back/forward cache. A stream
that has sent nothing, not even its ping every 3 s, for 12 s is taken as dead. Nothing is
missed and nothing comes twice. Only **Stop** (`POST /api/assistant/stop`) ends a turn; a
lost connection does not.

The conversation stays in the browser's storage. The server keeps each session's last turn
for 30 minutes after it ends, so a page that is reloaded, during the turn or after it, asks
`GET /api/assistant/turn` for the session's turn and reads it again from the start, with
its changes (those made already are not made again). A turn whose log is gone (it ended over half an hour ago, or the server
restarted) is marked as no longer kept. Turn numbers start from the server's start time,
so a restarted server does not reuse them.

### Limits

One request per notebook session at a time, and one at the model at a time (the others
wait in a queue of at most 6, told their place); 40 requests per client in ten minutes; a
message of at most 8000 characters; at most 12 model steps per request, each at most 8192
tokens; each tool result at most 6000 characters; old tool results and then old turns are
cut to keep the prompt within the model's 32k window. Waiting for the first token allows 5
minutes (the model may be waking), 90 s between tokens, 20 minutes for a whole request.
While the server loads (503) or is not up yet, the request is tried again with backoff for
up to 5 minutes.
A model answer with nothing in it (all its room spent on thinking) is asked again, twice
at most, as a step. A `run_cells` that gives errors the notebook did not have is a failed
tool result, which the model is told to fix. Neither one ends the request.

The server keeps at most 200 sessions' last turns; one turn's log is at most 8 MB (past
that the turn is stopped); thinking and text are logged a few times a second, as one event
each time. At most 24 event streams are open at once, 4 on one turn (a newer stream pushes
out the oldest), and each stream lasts at most 5 minutes before the panel opens the next
one. Streams count against the server's 64 connections. Every write still has the 20 s
write timeout: a stalled reader ends its stream, never the turn.

The code is `src/assistant.rs` (the endpoints, the turn's job and log, and the agent loop), `src/assistant/llm.rs`
(the HTTP client and the streamed answer), `src/assistant/tools.rs` (the tools, their
schemas and checks), and `src/assistant.js` / `src/assistant.css` (the panel). Tests:
`tests/assistant.rs`, against a mock server (a stream broken again and again gives every
event once, a turn runs with no one listening and a reload finds it, Stop, expiry, the
queue, the turns kept, the streams per turn); `real_model_proposes_a_field` there runs
against the real one when `NEWLANG_LLM_KEY_FILE` is set (`cargo test -p graph-web --test
assistant -- --ignored`).
