# Web REPL: rounds of use-and-fix

Each round: every example used as a new visitor would, at 1400×900 and 390×844 (phone), in
headless Chromium; what was confusing or broken is listed with what was done. The reactive
page example (section 15) is left to the agent fixing its compile cost.

## Round 1

- The Runtime panel was a second copy of the program. It is now the notebook's **Values**
  view (Cells | Values toggle in the notebook header, remembered). Inputs are edited there;
  what changed flashes in the tree, in HTML previews (only the changed elements) and in the
  Visualizer's steps. Saved layouts naming the Runtime panel are migrated (panel taken out,
  emptied rows/columns folded, Library added next to the Visualizer).
- The Definitions drawer is now a **Library** panel: groups (kinds, numbers, texts, lists,
  sets/maps, structs, format/Template/Html, operators, stores), search, for each entry what
  you give / what you read, one line from the book, and an example with **try**, which puts it
  in a new cell and runs it. A test runs every example.
- Bug: "new session" then an example could lose the example's first cells (the reset's answer
  came back late, behind a slow tree request, and cleared what was being typed). The page
  now clears at once and ignores answers for the old notebook.
- Loading a second example appended to the first, and their names clashed. An example now
  starts a notebook of its own (asks first if you wrote cells yourself).
- A text input showed `""` and typing `ada` into a regex-typed input (`code: Str & r"…"`)
  was read as a name (`nothing called ABC`). Text inputs are now edited without quotes,
  wherever they appear (tree, structured editors, `T | None`).
- Leaving an input (blur) re-sent its value, so a refused value was refused again after
  every other edit and the error stuck to the wrong field. Only a new value is sent now.
- Refusals read `E-NEVER: … its set is empty (never)`; they now say `abc is not
  Str & r"[A-Z]{3}"` next to the input (the compiler's words in the tooltip), not twice.
- `Rational | Float64` was offered as a drop-down of two "tags". Only tag choices are.
- Lists like `names` took one line per member; a value that fits on one line is now written
  on one line (open it with ▸ to see entries).
- Units/sensor Values said "nothing defined yet" for two seconds while the tree was worked
  out. A "working…" mark shows while the server works.
- "least member" was jargon: notes say "starts at its Default", "starts at its first
  value", "give a value".
- An empty notebook gave no hint what to do: a short welcome under the first cell.
- Phone: the top bar took three rows and the saved desktop split was reused on the phone.
  The title and "run all" hide on a phone (each cell has ▶), "reset layout" moved into the
  Panels menu, and the phone keeps its own layout.
- Visualizer: Enter now shows; names are suggested; its note no longer runs off the side;
  it follows the notebook when the program changes.

## Round 2

- Writing the book's own REPL lines (`age: Int32 & >= 18;` then `age + 1`) answered with a
  red `E-NOT-KNOWN` error, and `age` could not be given a value anywhere. A name that is
  still a set is now an input of the Values view (given with `age: 40;`), starting at its
  Default or first value; a question that waits for inputs says "waiting for its inputs…"
  (not red) until the Values answer arrives, and an answer worked out with the inputs is
  marked "with the inputs in Values" (a link to them). Server test added.
- Inputs inside a struct the tree shows closed (`pace.taken.amount` in units) could not be
  reached; what holds an input now starts open.
- The Visualizer's input box looked unlike the others; the empty-text placeholder was cut.
- The cells hint named Ctrl+Enter, which does nothing new (cells run as you type): it now
  says "cells run as you type · Shift+Enter: next cell · Tab completes".
- Phone: the Examples menu was squeezed to an arrow by the other controls; it now takes the
  first row of the top bar. Rust code wraps on a phone.
- Dark mode, completion chips, deleting a cell, the Rust panel and export checked: no fault
  and no console error.
- Seen, not changed: an edit in the Values view of the units example takes about 2 s (the
  tree is compiled again with the inputs), shown by the "working…" mark.

## Round 3

- The Notebook could be closed, taking the program and its Values view with it, and a
  panel reopened from the Panels menu landed on top of the notebook (hiding it). The
  notebook can now be moved and maximised but not closed; a reopened panel joins the stack
  of the other panels.
- An input's note pushed its `,` onto a line of its own (structured editors, phone): the
  `,` now follows the value, before the note.
- Checked again at both widths, every example (but the section 15 page): no console error,
  no cell error, examples load whole after "new notebook", the Values view is remembered
  across a reload, the toggle works with the arrow keys, "try" from the Library lands in the
  notebook (and switches to it on a phone), preview edits flash only what changed.

## Still rough

- Values edits on the units and sensor examples take about 2 s each (the program is
  compiled again with the inputs); the page says "working…" meanwhile.
- In the units example some fields of the same struct start at their Default and others
  ask for a value (the server starts inputs one at a time when all at once is refused).
- Long set texts in notes (`Int & >= 1 & <= 2147483647`) are exact but noisy.
- The Visualizer draws small graphs well; a large one (sensor `monitor`) is a wide strip.
