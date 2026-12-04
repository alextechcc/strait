# graph-web: the web REPL

    cargo run -p graph-web -- 0.0.0.0:8790

**Show definition.** Ctrl+click (⌘+click on a Mac) a word in a cell, or press Alt+Enter with
the caret in it, or the **ⓘ** beside the name at the caret (the way on a phone; a long press
stays the browser's selection): a peek shows where it is defined (a cell, with **go to** and **back**;
the library's source and its Library entry; or a field the compiler provides, or a word of
the language) and its value. Plain clicks place the caret as before. `POST /api/definition`
answers with the compiler's own name resolution (`src/definition.rs`,
`graph_compiler::book::definition`), in the sandboxed worker; tests in `tests/definition.rs`.

## Notebook files

The REPL opens and saves notebooks as `.notebook` files (the format of
`graph_syntax::notebook`, as the examples are stored: `//!` prose, code cells as typed) in
its **notebooks folder**: `--notebooks DIR`, else `GRAPH_NOTEBOOKS`, else `~/notebooks`,
made when missing (`./run-repl.sh on PORT` passes `GRAPH_NOTEBOOKS` through when it is set).

- **Open…** lists the folder's notebooks, the newest first, and opens one as the cells (with
  a tab for each library it includes, as an example opens). **New** starts an untitled one.
- **Save** (Ctrl+S, ⌘S on a Mac) writes the notebook to its file; with no file yet it asks
  for a name in the page. **Save as…** (Ctrl+Shift+S) writes it under another name.
- The file's name is in the toolbar and the tab's title, with **•** while there are unsaved
  changes; leaving the page then asks first. The browser remembers the file (`graph.file`), so
  a reload keeps it, and opens it again when the server has no cells for the page (after a
  restart).
- A link opens a notebook: `/?open=trip.notebook` or `/#open=trip.notebook`.
- A file changed on disk since it was opened is not overwritten: the page asks to
  **Overwrite** or **Reload from disk**. A name already taken asks to **Replace**.
- Only the notebook's cells are kept in the file: a tab of a library opens again from its
  `include`; a tab of your own is not saved (the page says so).

The server is strict, as it listens on every address (`src/files.rs`): only plain file names
ending in `.notebook` in the folder itself (no separators, no `..`, no hidden files), no
symbolic links read, written or followed, at most 512 KiB, written to a temporary file and
renamed (never half a file), and a save must come from a page with a session (a page of
another site sends no cookie). Routes: `GET /api/files`, `GET /api/files/open?name=`,
`POST /api/files/save` (`name`, `cells`, `modified`: the version opened, `overwrite=1`).
Tests: `tests/all/files.rs`, and in a browser `tests/browser/files.mjs` (desktop and phone).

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
with nothing selected the Rust is the whole expansion. A program Rust sees nothing of (no
`name.build.visible: true;`) is shown as if each of its names that has a Rust form were
visible, a comment first saying so and naming each name that has none with the compiler's
reason (`graph_repl::repl::rust_as_if_visible`). When a name Rust sees has no Rust form
(the lowering refuses a construct it does not build yet), both panes say so with the
compiler's message (Rust: Impls says it once: its runner section is left out then; the
Application tab's link says "no Rust yet"): the values the notebook shows are then the
evaluator's.

**View Rust implementation** (`/api/rust_for?name=…`): the Rust `graph!` writes for one name
as if the program made it visible (the program with `name.build.visible: true;` added, through the same code
generator as `cargo graph expand`): the items about it (its struct, its `impl`s, its
`Inputs`/`Outputs`) and every item of the expansion they name, followed in turn; or the
compiler's reason it has no Rust form. A crumb goes to the whole expansion with its items
marked; **pin as tab** opens it as a read-only `name.rs` tab. Kept for the program it was
made from. Tests: `tests/rust_for.rs`.

**Hover cards.** Over a word of the code, after a short rest (so passing over text opens
nothing): its definition as written and where, what it is worked out to (with the
values given; a struct's fields open and close), and the first paragraphs of its doc comment,
with go to, uses, docs and Rust. Over a value after ⟶: the whole value. A card stays while
the pointer rests on the word, the value or the card, and goes when the pointer has left them
all for a moment, or on Esc or a click elsewhere; a click on a value pins its card. It never
moves the caret. A touch screen has no hover: a tap places the caret and keeps the keyboard,
and no tap, scroll or swipe opens a card; the **ⓘ** just above the name at the caret opens
its card as a sheet across the bottom (a swipe down or a tap outside closes it). Tests:
`tests/browser/touch.mjs` (DESIGN_TYPES §8, "The hover card").

Nothing that happens because values changed scrolls the notebook or the page: a redraw
keeps the selection without scrolling to it, and the Rust pane, the peek and the tab bar
scroll only themselves. `tests/browser/examples.mjs` loads every example in both modes, at
desktop and phone width, and checks that no error reaches the page and that each input has
its editor. Only what you do (go to definition, find uses, a node picked in the
graph, an example tried) scrolls to what it shows.

**A card's fields.** The card shows a value as the view does: its own data fields, those
its definition writes and those of what it narrows (`kitchen: Room: { w: 3, h: 4 }` shows
`w`, `h` and `area`). Left out are the fields that back the language's notation (`add`,
`sub`, `mul`, `div`, `rem`, `eq`, `cmp`, `repr`, `display`), the fields every value of its
kind has (a list's `len`, `sum`, …), and `suffix` (a literal maker's). The card's **all fields** toggle (kept in the browser) lists every field the value
has, each with its value and where it comes from: written by its definition, from another
definition of the program (`from Room`), from the prelude (`prelude.graph:122 (Template)`:
of the library's structs that write it, the one that writes most of the value's fields), or
provided by the compiler. `/api/definition` gives them as `fields` (`origin`, `at`, `value`).

**The language's own tools.** Where a word is defined and every use of it, and the card's
name, doc comment, sets and definition as written, are answered first by `tooling.graph`
(the language's tools, written in the language), in the worker (`src/tools.rs`, over
`graph_tool_host`, the host the language server shares; the answers' shapes in
`repl_tools.graph`); the compiler answers where they have none (a field of a kind,
`xs.len`) or go past the budget, and each answer says which (`answered_by`). After each run
the page asks what is wrong with the cells' names (`/api/diagnostics`: marked under the
name, with the message and its help on hover; the right-click menu offers each fix) and the
names each cell defines (`/api/symbols`, which the Docs pane follows); completion in a cell
asks `/api/complete_at` first. The library's outline the tools read is made once by the
server, in a child, and kept in `GRAPH_WEB_CACHE` (else the user's cache, `graph-web/`).
Tests: `tests/all/tools.rs`; times: `tests/all/tool_speed.rs` (`--ignored`, release).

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

## The Book

The **Book** panel is the book of the language (`book/src`, the mdBook), in the page: from
the Panels menu, the Docs pane's **Book** button, or the welcome text's link. Like every panel
but the notebook, it is open by default in the right-hand group (on a phone, beside the
notebook); the Application panel is the one shown first. The contents (`SUMMARY.md`) sit beside the page, each chapter
folding, the page shown marked and its chapter open; where the pane is narrow (under 620px:
a phone, a narrow side group) they open over the page from ☰ and close when a page is
picked. A page is drawn with the notebook's Markdown renderer and theme: ```` ```graph ````
blocks highlighted as cells are, each with **copy to a new cell** (into the notebook's last
cell when that is empty, else a new one at the end, and run); ```` ```rust ```` blocks
highlighted as Rust; `{{#include …}}` replaced by the file it names (whole, by lines, or by
anchor, as mdBook does). Links between pages (and to a page's headings) stay in the pane;
links to the web open a new tab. Previous/next pages, back and forward (Alt+←/→), and a search
over the book (the assistant's `search_book` scoring, `book::search`) with its words marked;
a result opens its page at the first place that has them. The page last read is kept in the
browser; `#book-<path>` or `#book-<path>@<heading>` in the address (or in a Markdown cell's
link) opens the pane there, and each page's **link** is that address.

The pages are built into the program (`build.rs`: every page `SUMMARY.md` lists,
`SUMMARY.md` itself, and every file an include names, built again when one changes;
`book::tests::the_pages_are_the_books_files` checks they are the files on disk). Endpoints:
`GET /api/book/summary`, `GET /api/book/page?path=…` (a page, or a chapter by its
directory; its text with the includes resolved, its chapter and the pages before and after;
404 for a page the book does not have), `GET /api/book/search?q=…`. Tests:
`tests/book.rs`, and in a browser `tests/browser/book.mjs` (desktop and phone).

## The preview

**What a cell shows** follows IPython's rule: only what its last line leaves without a `;`
(`x: 3` shows 3, `x: 3;` nothing, `x + 1` its value), under the cell. A cell that shows a set
(a definition such as `Item: { name: Str }`, an input, a set nothing reads) shows it as
written, in both modes; only what follows from the inputs (a question, or a name whose
statements use an input or a name that follows from one) says "waiting for its inputs…"
until they are given, and which ones: each input it follows from that is not one value yet,
with why (not given; what its editor holds is not taken by the program; what it was given
leaves it a set of many values). A name there is a button that goes to the input's control.
A name inside a struct that is one of its fields is that field, not the program's name
spelt the same (`^name` looks one struct further out). Every input whose value the program
does not take says so beside its editor (`refusals` of `/api/tree`), not only the one
given last. The inputs are the program's own whether or not the runner builds. Tests: `tests/waiting.rs`, and in a browser, on a phone
and a desktop, every example with every input given: `tests/browser/waiting.mjs`.
A statement written
last without its `;` is still a statement: the notebook puts the `;` back (`.graph` files
end every statement with `;`). That `;` is the whole rule: a cell typed, a cell of an
example and a cell copied from the Book pane show their value exactly when their last
declaration has none (OPEN_QUESTIONS 91). Tests: `tests/shown.rs`.

**A long value starts collapsed.** What shows is decided by the `;` alone; how it is drawn
is the page's. A value of more than 12 lines laid out (or 800 characters), such as a struct
of many fields, is drawn as its outline, its kind and the names of its fields
(`banner: { current, show_user, view, … } ▸ 10 lines`), opened by a click on it or the
cell's ▸ (`outlineOf` in `page.html`), as Jupyter collapses a long output.

**The editor.** Every text of code (a cell, Markdown or code, and the Rust tab's cell) is a
CodeMirror 6 editor (`src/vendor/codemirror`, one bundle served from `/vendor/`; its README
says how it is built): Tab and Shift+Tab indent and unindent by four spaces, a selection of
lines too; Esc leaves the text for the cell (command mode), where Tab moves on; Enter keeps
the line's indentation and adds a level after an opening bracket, and a closing bracket
typed alone on its line goes back one; brackets are matched and closed; Ctrl+Z undoes, Ctrl+F
searches. It is coloured by the page's own highlighter (`hl`, the same as the Book's and the
Docs'), and a value worked out from the inputs is a widget in the text (`paintHints`).

**Format.** A code cell's **Format** button (and its ⋯ menu, and Alt+Shift+F) lays its text
out by the language's one layout (book: Style; `graph_syntax::notebook::format`, the same as
`cargo graph fmt` on a notebook: each block laid out, the cell's last `;` or its lack and its
REPL commands as they are) through `POST /api/format`, which answers only when the cell reads
as code and the laid out text reads as the same program. The text is changed only when the
layout differs, as one edit (one Ctrl+Z takes it back), the caret kept before the same
character of code; a cell that does not read is left as it is, with a short note beside the
button. The examples are laid out that way, and the Docs panel and the hover cards lay a
definition out by it (`pretty`). Tested by `tests/browser/cells.mjs`.

**Always live.** There is no running and paused, and no Runtime button. The cells are
always written in; each input has its control at the cell that declares it; a value given runs the runner again and
narrows every set that follows from it, at once; a cell edited is checked and run again
about a third of a second after typing stops, the caret and the scroll where they were.

**Runtime state inline.** A value narrowed by the values given is written right where its
set is, as one more `:` with the value faded: `n: Int32` given 7 reads `n: Int32: 7`,
`total: price * qty` reads `total: price * qty: 15`, and a field of a struct written in
braces gets it after its own set (`{ element: Str: "foo" }`). Only runtime state is shown:
what the program decides by itself (`ann: Adult: 30`, `whole: third * 3`) never gets an
inline value. Which is which is the compiler's: with values given, `/api/tree` gives each
node its `base`, its value without them; a node whose value differs from its `base` is
runtime state. A value is a decoration of the highlighted copy of the text, never text (the
caret, a selection and a copy do not take it); what follows it on its line is drawn again
after it. In the cell being typed in, the values are taken away until it has been worked out
again. One that changes flashes (its old value is in its tooltip). `/api/tree` gives each
name's place (`lines`). Tests: `tests/inline.rs`, the unit tests of `definition.rs`.

**Pages on events are clicked in place.** A cell whose answer is a page on events
(`html.graph`'s `BrowserPage`) runs its program on the evaluator's event runtime
(`graph_html::run`), and its page in the cell's frame can be clicked, typed into and sent:
`live.js` listens to the frame's elements that have handlers (written `<button onclick>`),
reads each event as `graph-patch.js` does (`GraphPatch.events`: the element's path from the
frame's body, the event's name, its value), and posts it to `/api/page_event`. The host finds
the element in the page as it is now and hands its event in; the answer is the commands the
page sent `browser`, carried out on the frame with `GraphPatch.apply` (a text set, a row put
in by its key, a row fading out by its `on_removed`; what was typed elsewhere stays), and the
log, the page's Graph view. A `Read` for `files` is answered with a file the notebook can
include (its tabs, the libraries); a `StartTimer` for `clock` is kept by the page, which posts
a `Tick` back each time it fires. The session keeps the program and the events handed in;
the program itself runs in a child process of the server's own program (`graph-web --page`,
memory as a compile's, 300 s of processor time in all, one per session, started again with
the events handed in when it is gone). A notebook run starts the page again with the events
handed in before (for at most 8 s; an event that no longer fits is left out, and the cell
says how many), so the todos stay while the program around them is edited. The values of the
inputs are not given to such a page. `src/live.rs`, `src/live.js`; the Examples menu's
**TodoMVC** (`examples/todomvc.graph`) is one. Tests: `tests/todomvc.rs` (the example clicked
through `/api/page_event`, and run again), `tests/browser/todomvc.mjs`,
`tests/browser/events.mjs` (a counter click is one `TextChange`, a todo added one `Insertion` by
key, a row deleted fades).

The **Application** tab has an **Events** section while a cell shows a page on events: each
event handed in since the page was loaded, with what it sent (the commands for `browser` by
kind, and anything else sent outside), the log, and a box to hand an event in as the program
writes it (`NewTodo: { to: todomvc, value: "Milk" }`): it is answered as a click is, and the
cell's page changes with it. The Rust the tab builds and runs has no events yet (its kinds
Steps and Messages keep state as before), so a program on events runs on the evaluator.

## The inputs, and the Application tab

**One store of the inputs.** An input of the program (a name written as a set and nothing
more that the program takes as a value) has one value on the page. A field written
`{ name }` (`name: ^name`) is one value with the name, which is so taken; one written
`{ field: name }` is narrowed by the name: in a struct a computation is given
(`(Card: { id: who }).view`) the name is taken; in a struct a statement's value is made of,
only when the program reads that value and uses the name as no set elsewhere
(`values::roles`). So a set used
as a type is no input: in `step: { was: Count, now: Count: … }` `Count` narrows `now` and
nothing reads `step`, and so are TodoMVC's `Id`, `Filter`, `Theme` and `Message`; in
`comments: [{ user: author }; _]`, read by `comments.len`, `author` is an input. The value
is kept in the browser
(`graph.flow.inputs`, by path, with the set it was given for). Every editor of it is a view
of that value: the **control at the cell that declares it** (under the cell's code), and its
row in the **Application** tab (when a struct Rust sees lists it). Editing one sets the others (not the one being written in). A cell
that only reads an input has a small read-only chip (`id = 7`) that goes to its control.

**An editor cannot give a value outside the set.** Each editor is drawn from the input's
whole set as the program says it (`/api/flow`, `src/flow.rs`): a pick where the set can be
listed (tags, a range of few numbers, `author: in users` as the users given now), number
boxes that keep their bounds (`> 0`: what is typed below 1 is not taken, and becomes 1 when
the box is left), a text box that checks a pattern, and a part another value decides
(`user: author`) shown, not edited. A set no widget keeps a value in (`% 2 == 0`, a
condition across fields) is marked `checked`: what is typed is checked live by the
evaluator and not used until it is in the set; the editor says the language's reason and the
last good value stays in use. A refusal is painted on every view of the input, at its place
(`comments[0].author`). To try a value outside a set, the program says a wider input
(`Int32`) and takes it apart with `match`. An input whose set's start is outside it (a text
matching a pattern) is not given until a value of it is typed.

**The strip and the Application tab.** At the top of the notebook a one-line strip says
the names Rust sees and how many inputs the program has ("Thermostat · 3 inputs", "Sensor ·
steps · step 11 · 4 inputs", "Rust sees nothing · 1 input"), and whether its Rust does not
build; **Application ↗** opens the tab (closed at first; the Panels menu opens it too).

The tab is the structs Rust sees (`flow` gives them, as `exports`: each name Rust sees,
the fields it lists and the inputs it reads), one section each, named as in the program (`Thermostat: { … };
Thermostat.build.visible: true;` is a section "Thermostat"). When Rust sees nothing, the tab says how to make a struct visible (`App.build.visible: true;` after `App:
{ n, total: … };`).

- **Inputs:** exactly the visible struct's inputs: its own fields nothing decides and the inputs of
  the program its fields read (as lowering says them, the struct's inputs; for a visible
  struct with no Rust form yet, `exports[].inputs`: the inputs of the program its steps read), in
  the program's order. The inputs and the outputs are one form: a column of names, as wide
  as the longest name, and right beside each name its control or its value (a narrow pane:
  under it). An input's name is a button that goes to its control at its cell, with its
  set small and muted under it; beside it is the same editor the cell has: a view of the
  one store, so the two stay in step. A kept input (Steps, Messages) is marked "↺ kept"
  after its control, explained in its tooltip; after the first step it is read-only and
  says what it is now, there too. A cell's controls are laid out the same way.
- **Outputs:** the fields the visible struct lists that are worked out (a kept field given back is
  its input's row). Each is shown as a cell shows a value, with the same code (`drawResult`,
  `outputViews`, `graphOutputs.renderers`) and its tab bar (Pretty/Compact, Page/Source/
  Graph, …); an `Html` is the live page (a page on events is clicked in its cell: the
  Rust the tab runs has no events yet). The values are
  the notebook's answers to `Name.field`, asked with the cells as questions of their own
  (`asks` of `/api/notebook` and `/api/tree`, ids `app:Name.field`, never cells of the
  notebook), so they follow the inputs at once; with a kind that keeps state, an output is
  what the last step (message) gave. A number written with many digits is rounded (four
  figures), the whole value in its tooltip. Hovering (tapping) an output lights the inputs
  it reads (`reads`); there are no lines.
- **The kind** (Steps, Messages) is picked in the first section's header ("what keeps state
  between runs"; those that do not fit greyed, with why); its controls sit in a bar under
  the header (Steps: Step, ×10, every so many ms ▸/❚❚, Reset; Messages: the composer, Send,
  Undo, Reset), what was done in a fold-out under the outputs (the last steps; the
  messages sent, each with "replay to here"). The header says how far it is ("· steps ·
  step 11").
- **What the runner takes besides** (shown only when there is something): a parameter of
  the Rust that runs the program that is no input of the program (a Custom cell's own; a
  field of a struct the runner runs for a program Rust sees nothing of, as the room's
  `wide.h`) is a row of its own, "The runner also takes", labelled whose it is. A struct's
  field that is an input of the program (`page.name` of the plain page, `page: { name, … }`,
  is `name`; `flow::input_at` follows it) is that input: `structs[].inputs[].input` says
  which, and the parameter `run` takes for it is given that input's value (`paramInput`).
- **What a run gave**, under the structs Rust sees and outside the Rust: a refusal at a door, a panic,
  what it keeps (`state`), the cells a run filled, what it printed. Where the last run of
  the Rust gave an output another plain value (a number, a text, a truth value, a tag) than
  the notebook's answer with the same values, the output says so under its value ("the Rust
  gave …, not the notebook's value").
- **The Rust** is not in the tab: its top bar says what runs the program ("run by the
  generated Rust ↗", "run by your own Rust ↗", "no Rust yet ↗"), a link to **Rust: Impls**,
  whose last section, after the program's own impls, is **the runner: how the app is run**
  (`#rprust`; the pane's header has "runner ↓" to it). It holds only the Rust: how it was
  built (generated or your own, the time), its errors and warnings, and the cell, read-only
  and highlighted, with **Edit** (it becomes your own: Custom), **Back to the generated
  Rust**, and, when the generated Rust a Custom one was made from changed, the change and
  **Take the generated one**. Picking a kind (in the Application tab's top bar) puts a
  Custom cell aside, to restore. A page on events whose runner is not generated yet says so
  there, in one line. When it does not build, the visible struct's header says "doesn't build: …"
  (one line; "no Rust form yet: …" when the compiler cannot write it yet).

**How long it takes.** `/api/flow` is asked on every edit; it is one worker job
(`flow_job`) that compiles each program text once (the program alone, with the values
given, with the other inputs given for a set said with them), asks every probe of a widget
(`(widget) is (set)`) of one base in one program, and lowers the program with its `build.visible` lines for the
structs Rust runs. What stays while the program does (the structs Rust runs, what each
output reads, the probes answered) comes back as `known`, which the server keeps and gives
the next job of the same program: an edit of a value costs about one compile (TodoMVC
0.9 s, the page 0.6 s, the others under 0.1 s in a release build; the first question of a
program 0.2 to 3 s). The runner's Rust (`runner_rust`) is worked out once for each
program; it tries the names for a `build.visible` line together, putting aside the one the
compiler names, and is given four times a job's time (TodoMVC 13 s). The same job makes the
Rust panes' expansion (`panes`), from the same lowering (`graph_repl::repl::expand_text`
keeps the expansions of a worker by text), and `/api/rust` answers from it, kept for the
program. When only the Application tab's questions are new (the cells as they were run
last), `/api/notebook` is asked with `only_asks=1` and answers those alone; the cells'
answers, the Rust and the runner stand. A notebook run compiles the program with its
questions once: when that builds, every cell does, and no check of the cells comes first.
A warm worker past its memory lets go of the programs it keeps, the oldest first, and gives
the memory back (`malloc_trim`) before it ends for its memory. One question at a time
is out from the page: one asked meanwhile is asked when it is back; a slow answer shows
"still working it out…" over the last one, and one given up (the server busy, a time limit)
leaves the last one, says why, and is asked again. Errors of that kind are never kept as
the answer. `tests/flow_speed.rs` times every example (`FLOW_SPEED=1` prints the times;
`FLOW_TIMES=1` on a worker prints where a `flow` job spends them).

**Kinds.** Plain (no kind): every change runs it. **Steps** (a struct with kept fields):
Step, ×10, every so many ms ▸/❚❚, the last 20 steps in a table, Reset; a kept field is
where it starts until the first step, then read-only, showing what it is now. **Messages**
(a struct in the prelude's `run.update`): a composer for the message (its variant, then its
fields), Send, Undo, the messages sent with replay to here (reset, then each again),
Reset; the model is the visible struct's output `now`; a runner built again is given its model back
(`restore`).

## The runner cell

The runner is ordinary Rust (crate `graph-ui`): a struct `App`, which holds whatever is kept
from one run to the next, with `impl Default` (yours, or derived) and

```rust
#[runner]
impl App {
    pub fn run(&mut self, celsius: f64, mode: Mode) -> Out { … }
}
```

Every parameter of `run` after `&mut self` is a run-time input: one named as an input of the
program is given that input's value (the program's editor); any other has an editor drawn
from its Rust type (`Interface::interface()`). What `run` gives is what the Application tab's outputs show while a kind keeps state;
`#[runner(state)]` (with `App` an `Interface`) shows the struct after each run. What `run`
prints is its log ("what the run printed"), never taken for its answer. **reset inputs**
(the notebook's header) puts every input back where it starts.

**What it can name.** `use notebook::*;` brings what the cells make visible (book, "Rust"): the
Rust `graph!` writes for them, with `Interface` derived for the types a caller writes
values of (every `…Inputs` and `…Outputs`, the enums and tags:
`graph_codegen::interface`). A program Rust sees nothing of gets a `build.visible` line for each
of its names that is a struct Rust runs; the cell's header says which
(`thermo.build.visible: true;`). Hovering the header says why a struct has no Rust form yet.

**The generated cell.** A notebook that has not written the cell has one generated from
its program (`graph_repl::runner`): `run` takes one parameter for each input of the structs
Rust runs, and keeps each of those structs from one run to the next (`Option<Thermo>`, made
with `new` at the first run). Each run gives a struct its inputs in one `update(|i| { i.a =
a; … })`, tested once as one change (refused, the struct and its outputs stay as they were),
and reads its outputs through its getters, so that what reads only inputs that did not change
is not worked out again. A run's answer says which steps kept in cells it filled (`ran`:
`{"thermo": ["view"]}`, from `graph_runtime::worked_out`, which only looks at the cells), and
the Runner panel shows it under the outputs. Steps calls `step()` and then gives the inputs
that are not kept in one `update`; Messages gives the message and the model in one `update`.
It also takes the program's inputs that no such struct takes (a top-level
name that is a set and nothing more, which the program takes as a value), each with a Rust
type its set's values fit (`ui::rust_type`: a struct or an enum declared in the cell; a set
with no such type is `graph_ui::Written`, a value written in the language). It follows the
program as the cells change. **Edit** makes it your own; **Back to the generated cell**
takes the generated one back.

**The program is given the same values.** The cells are worked out with the same values,
so they show their runtime state inline. A value from a real Rust caller outside a struct's
set is refused at its door (`new` or `update` returns the struct's `Refusal`; the server reads
it back, `runner::refusal`, and the page says "refused at the door" and marks the input);
the page's own editors never send one.

**How it is built and run** (`src/runner.rs`, `POST /api/runner`). For a session the server
writes a crate: `notebook.rs` (the program's Rust), `cell.rs` (the cell as written) and a
`main.rs` and `Cargo.toml` of its own, so a cell cannot add a dependency or a build script.
It is built with `cargo build --offline`, one build at a time, all sessions into one target
folder: the libraries (graph-ui, graph-std, graph-runtime, kept in the server's program and
written out once) are built once, and a cell edited takes a fraction of a second. The
compiler's errors are shown on the cell as rustc writes them, their places underlined in
the text. The runner is one long-lived process for a session: requests as lines of JSON on
its stdin (`describe`, `run`, `reset`), answers on a file descriptor of their own.

Both steps run in **bubblewrap**. The build: no network; the toolchain, the registry and the
libraries read-only; only the session's folder and the target folder writable; memory capped
(a cgroup through `systemd-run --user --scope`, when the server can make one), lowest
priority, two jobs, a time limit. The run: nothing writable at all, no network, no `/proc`,
`/home` or `/etc`, an empty environment; memory and tasks capped; a request that takes
longer than 3 s stops the process, and the state starts again at its `Default`. At most
eight runners live at once (the one unused longest is stopped). Before the compiler sees a
cell, one that writes `unsafe`, reads a file into itself (`include!`, `mod name;`,
`#[path]`) or links other code (`extern`, `#[link]`) is refused, and a cell is at most 64 KB.
**Without `bwrap` on the server nothing is built or run**, and the cell says so. The server
needs a Rust toolchain and the crates of `Cargo.lock` in cargo's registry (it builds
offline). `NEWLANG_RUNNER_DIR` says where runners are built (default: the user's cache
folder, `newlang-runner`).

Tests: `tests/runner.rs` (the generated cell built and run; a cell with state, a panic, a
run that does not end, what it prints; the compiler's errors and what is refused; what the
sandbox shows a runner), `crates/graph-ui/tests`, the tests of `graph_repl::runner`, the
target `crates/graph-codegen/tests/targets/thermostat_ui.rs`, and in a browser
`tests/browser/application.mjs`.

Not done: a Custom runner's text is not in the `.graph`
export; the Assistant does not read or change it; a struct's own field whose set no widget
keeps all of (`% 2 == 0`) is marked `checked`, but what is typed into it is not checked live
by the evaluator as an input's is; the Page and Sources kinds are not built.

## The editors of the inputs

Every editor is drawn by one renderer (`make` in `page.html`), by recursion, over a `Ui`
schema of the crate `graph-ui`: what a Rust type gives with `Interface::interface()`, and
what the server makes from the compiler's description of an input's set
(`graph_compiler::book::view::InputShape`; `src/ui.rs`, sent as `ui` by `/api/tree`, beside
the older `shape`). Each kind is drawn the same wherever it is, at the top or inside a
list, a struct or a choice:

- `str` (`Str`, a regex, `String`): a box between double quotes, always; what is typed is
  the text itself, so quotes and backslashes typed are part of it, and new lines too: the box
  is a textarea, where Enter is a new line of the text (in a list's row too; in the Events
  pane's form, Ctrl+Enter sends). It starts one line tall, grows with its lines up to 8, then
  scrolls, and its corner makes it taller; lines are not wrapped, so a line seen is a line of
  the text (`tests/all/inputs.rs`, `a_text_given_with_new_lines_is_that_text`). In a cell's
  inline slot it stays one line tall. `char`: between single quotes;
- `int`: a number box with its set or type after it, within its bounds; fewer than 16
  members (`in 0..=9`) is a list to pick from; `float`: a box that takes a number, `NaN`,
  `inf` (the language does not write those, so the program refuses them); `bool`: a checkbox;
- `oneof` (a choice of texts or numbers, `"a" | "b"`) and `enum` with nothing more to give
  (tags, `Red | Green`): a list to pick from, a text shown quoted;
- `option` (`T | None`, `Option<T>`): None or Some, then the editor; `enum` (`Int32 |
  "auto"`, a choice of structs, a Rust enum): the variant, then its body;
- `list` (`[T; <= n]`, `Vec<T>`, `[T; N]`), `map`, `set`: a row a member (its index, the
  member's editor, ×), and after the last an empty row to type into: what is typed there
  is a new member (a pick or a tick there too). Enter goes to the next row (from the last,
  to the empty one); Backspace in an empty row takes it out; a row moves by its handle
  ⠿ (dragged, by mouse or touch; or tapped, then the handle of the place it goes) or with
  Alt+↑/↓. The limit is shown quietly ("3 / 8") and the empty row is shut at it. Lines
  pasted into a list of texts or numbers are a member each. A list of structs whose fields
  are each one box or pick is a table (a column a field; lines pasted with tabs fill the
  columns), of larger members cards. A list or set of a few choices (tags, a small range,
  a pick) is chips: a set's toggle; a list's members are chips (× takes one out, Alt+←/→
  moves one) followed by a chip per choice that adds it. A map's name given twice, or a
  set's member, is marked as it is typed, and not taken. `struct`, `tuple`: its fields;
- `ref`: a type inside itself (`struct Tree { kids: Vec<Tree> }`), made as deep as asked;
- `expr`, anything else: a value written in the language.

What an editor holds travels as JSON in the schema's form (a given value of kind `"ui"`),
and the server writes it in the language for the program (`ui::shape_text`). A value given
another way (a form of a page, kind `"Str"`, `"F64"` or `"value"`) is taken as before.

**A page's own controls.** A form control of a page shown in a cell or in the Application
tab whose `name` is an input's (`<input name="count">` of the plain page) edits that input
(`bindPage`, `pageGives`): what it holds is read by an editor of the input's set (made for
it, not shown) and offered to the store as a value typed into one of its editors is, so the
input's control at its cell, its row in the tab and every output follow. A value the control
or the set refuses is not taken. A page that keeps state (TodoMVC) sends its events itself
(`live.js` → `/api/page_event`). Tests: `tests/browser/pages.mjs`.
Tests: `tests/inputs.rs`.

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
scripted browser check of cells, previews, Markdown and the values given:
`tests/browser/cells.mjs` (headless Chromium through playwright-core; see its header). The
faults a bug hunt found (the Docs pane loading, the read-only tabs changing
nothing, a cell moved, completion, number boxes,
list rows, the marks after a resize) are checked by `tests/browser/regressions.mjs`.

**Outputs.** Each answer comes with a Jupyter MIME bundle (`bundle`: `text/plain` always,
`text/html` for a page). The output area shows the text, a page in a sandboxed frame, and
any of the richer kinds a bundle carries: `application/vnd.vegalite.v5+json` (drawn by
vega-embed when the page has `window.vegaEmbed`, else its spec), `image/svg+xml` and
`image/png` (as images), `text/markdown`. The hook for more is `window.graphOutputs`:
`renderers[mime] = (box, data) => …`, `order` (richest first), and `htmlHead` (put in the
head of every HTML output's frame, for a vendored stylesheet). What a cell's value maps to
is meant to come from the HTML components' notes (`docs/notes/NOTEBOOK_OUTPUTS.md`).

**Output tabs.** Every way a value can be shown is a tab over its output; the richest is
picked first, and the tab picked is kept for the cell (by its label) when it runs again. A
page has **Graph** (its value as the language writes it; for a page that keeps state, what
its components keep, `state`, which follows each click), **Page** (the frame) and **Source**
(its HTML laid out one element a line, indented, and highlighted: tags, attribute names,
values, text, comments; a short element with no block in it stays one line as written, and
the insides of `<pre>`, `<textarea>`, `<script>` and `<style>` are kept exactly; copying it
copies the laid-out text). A plot, a picture or Markdown has its view, **Source** and
**Graph**; a plain template its **Text** and **Graph**. Any other value has **Pretty** (a
struct of more than one field, and a list that holds structs or lists or is long, an entry
a line) and **Compact** (the one-line view), when the two differ. With each, the value's own
**Display** and **Repr**: its `display` and `repr`, read like any field (`views` in a cell's
result), when they are texts that say something the view does not. One view alone has no
tabs. The layout is the page's own (`prettyHtml`, `prettyValue`, `hlHtml`): it adds or takes
away only whitespace that means nothing. Tested by `tests/browser/outputs.mjs`.

The **Examples** menu opens an example stored as a notebook (`.notebook`; the format is
`graph_syntax::notebook`'s, and `examples::example_notebook` reads it): a run of `//!` lines
is a Markdown cell, and runs parted only by empty lines are one cell; every other block is a
code cell exactly as a reader types it, its `///` doc comments on the statements they
document (the Docs pane and hover show them) and its `//` comments kept. The author decides
per cell what shows, by leaving off or keeping the `;` of its last declaration; the loader
changes nothing. The program a notebook stands for (each cell's last `;` put back, REPL
commands made comments, line for line) is written beside it as `x.graph` by
`cargo graph program`, for the tools that read programs (`cargo graph lint`, the tests, Rust's
`graph!`); `cargo-graph`'s `tests/examples.rs` checks it is up to date. `/api/example`
gives the cells as the file writes them (`cells`, the prose as `//!` lines) and as the
notebook does (`notebook`, `{ code }` or `{ code, type: "markdown" }`). `tests/examples.rs`
checks that every comment is kept and every cell builds; a result an example pins is pinned
by a second statement about the same name (`whole: 1;`), which does not build when wrong.
Tests of the inputs: `tests/inputs.rs`, and in a browser `tests/browser/application.mjs`.

**A parser: inferred error sets and type assertions** (`examples/error_sets.graph`) shows
three distinct parsing failures, prints the inferred result and error sets with `:type`,
and checks the exact alternatives with `:assert-type expression = expected_set`. The
assertions inspect the compiler's inferred sets without narrowing the parser's result.
Its notebook (`examples/error_sets.notebook`) shows the results by leaving their `;` off;
the definitions keep theirs.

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
logic (impls, functions, the macros that write impls), and after it the runner, the Rust
that runs the app (see the Application tab); `/api/rust` and `/api/rust_for` give both
(`graph_repl::repl::split_kinds`). A selection, or View Rust implementation, brings the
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
