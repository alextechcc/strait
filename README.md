# newlang

A pure, lazy, reactive language embedded in Rust through the `graph!` macro. It is made of
one thing: saying what set a name lies in. Nothing is called; a struct with computed fields
is used by giving it its fields with `:`.

```rust
graph::graph! {
    scale: { a: F64, b: F64, double: a * 2.0, triple: b * 3.0 };
    scale.build.visible: true;
}

let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
assert_eq!(g.double(), 2.0);          // worked out when read, and kept
g.update(|i| i.a = 4.0);              // forgets `double` only
assert_eq!(g.double(), 8.0);
```

`a` and `b` are given by Rust; `double` and `triple` follow from them. Inside the language
the same struct is used by giving its fields: `(scale: { a: 1f64, b: 2f64 }).double`.

**[The book](book/src/SUMMARY.md) (`book/`) is the book of the language**, an
[mdBook](https://rust-lang.github.io/mdBook/) of chapters and pages like the Rust book:
statements, narrowing and combining with `:`, copying with `..`, lists and structs, `match`,
compile time and run time, `for`, names that mention themselves, operators read from fields,
the library, a units case study, how a program meets Rust, and state. Its last chapter says
what the compiler does not build yet. `OPEN_QUESTIONS.md` lists the places where the book is
not settled. The book was once one file, `Language.md`; code and notes that cite its section
numbers ("section 5") are mapped to pages by
[`book/src/section-numbers.md`](book/src/section-numbers.md).

To read it as a site, build or serve it with mdBook (`cargo install mdbook`, version 0.5):

```sh
mdbook serve book        # http://localhost:3000, rebuilt on every change
mdbook build book        # the site in book/build/
```

Its `graph` code blocks are coloured by `book/theme/highlight.js`, mdBook's highlight.js with
the language added. `mdbook test` does not apply (the blocks are not Rust):
`crates/graph/tests/book_examples.rs` and `crates/graph-syntax/tests/book_parse.rs` read
the pages instead.

## The Rust side

Rust sees only what the program says it sees, a setting of each name (its `build`):
`name.build.visible: true;` makes `name` a Rust item of the same name, its Rust form chosen
by the compiler; `Name.build.rust: "rust::Path";` chooses its Rust type (the set's store).
What a visible item needs comes with it (a struct Rust runs brings the types of its inputs
and outputs); nothing else is generated.
`extern` is only for Rust items the program does not define.

- A known number, text or Bool is a constant.
- A struct definition whose fields are all given is a Rust struct (its *store*) of the
  fields not known to one value; a choice of structs with a field that tells them apart is
  an `enum`. `Name.build.rust: "path";` makes a Rust type of your own keep a set.
- A struct with computed fields left for run time becomes a type that runs it, named in
  upper camel case (`scale` → `Scale`), implementing `graph::Graph`. Its inputs are what
  its outputs read that nothing decides (`new`, `update(|i| …)`), its outputs the computed
  fields (getters, each worked out when first read and kept until an input it reads
  changes). An input whose set is narrower than its Rust type is of the set's own type
  (`Count::new(v)`); a condition over several inputs makes `new` and `update` return a
  `Result`. Kept fields are named in `next`, and `step()` moves to the next instant.
- `extern name: fn (A, B) => C = path;` names a Rust function; in the language it is a
  struct with `inputs` and `value`.

What cannot be given a Rust item (an output with no Rust form, or one that may be empty) is
left out, with the reason in the expansion's `__graph_notes`; a program that does not build
is a compile error at the macro. Names keep their source spans, so go-to-definition from a
generated item lands on its statement.

## Examples

**New here? Read [`examples/WALKTHROUGH.md`](examples/WALKTHROUGH.md).** It goes from
nothing through every example below in plain words, with what each one prints.

To try a program, load it into the REPL and ask about its names:

```
cargo run -q -p cargo-graph -- repl examples/tour/01_hello.notebook
```

After `cargo install --path crates/cargo-graph` the same is `cargo graph repl <file>`, which
is how the examples write it. `cargo graph lint <file>` prints a program's errors (nothing
when it builds), `cargo graph expand <file>` the Rust written for the names Rust sees, and
`cargo graph dot <file>` a Graphviz picture of each struct Rust sees. In a browser, the web
REPL (below) has every example in its Examples menu.

Start with **the tour**, [`examples/tour/`](examples/tour/): eleven small notebooks, one idea
each, each building on the one before.

| File | The idea | Book |
| --- | --- | --- |
| [`01_hello.notebook`](examples/tour/01_hello.notebook) | names; statements have no order; exact numbers | 1, 2 |
| [`02_narrowing.notebook`](examples/tour/02_narrowing.notebook) | a name is a set; `:` narrows; `:`, `\|`, `is`, `never` | 2, 3 |
| [`03_structs.notebook`](examples/tour/03_structs.notebook) | structs; a computed field; giving fields with `:`; `..` | 3, 4 |
| [`04_lists.notebook`](examples/tour/04_lists.notebook) | lists, ranges, `[items; n]`, taking apart, sets of lists, `in` | 4 |
| [`05_for.notebook`](examples/tour/05_for.notebook) | walking a list with `for`; `sorted`, `enumerated`, `sum` | 7, 10 |
| [`06_match.notebook`](examples/tour/06_match.notebook) | `match`; narrowing with an arm; an id for what went wrong | 5 |
| [`07_self.notebook`](examples/tour/07_self.notebook) | names that mention themselves: the one way to repeat | 8 |
| [`08_operators.notebook`](examples/tour/08_operators.notebook) | `+` reads the field `add` | 9 |
| [`09_texts.notebook`](examples/tour/09_texts.notebook) | `f"…"` (a `Template`), regexes as sets, and `Html` | 2, 10 |
| [`10_rust.notebook`](examples/tour/10_rust.notebook) | `export`; inputs, outputs and `update`; `next` and `^` | 12 |
| [`11_units.notebook`](examples/tour/11_units.notebook) | `include`; the units library at work | 11, 12 |

Each is stored as a notebook (`.notebook`, the format of `crates/graph-syntax/src/notebook.rs`):
`//!` prose between code cells written as typed, and examples to try in the prose. A cell
shows the value of its last declaration when it has no `;`. The program each notebook stands
for is beside it (`01_hello.graph`), written by `cargo graph program` for the tools that read
programs; edit the notebook, not the program. Step 10 is also run
from Rust: `cargo run -p graph --example tour_rust`. Then the case studies:

- `cargo run -p graph --example units_book` runs `pace` from the book's units case study
  (book: [Case study: units](book/src/units/README.md)): the units library is `crates/graph/examples/units/units.graph`, the book's
  blocks as written, and `units_book/pace.graph` includes it and exports `pace`. Rust gives
  two amounts and reads the speed, whose unit and dimensions the compiler already worked
  out.
- `cargo run -p graph --example sensor` runs the sensor case study ([book](book/src/sensor/README.md),
  `crates/graph/examples/sensor/sensor.graph`, which includes the same units library):
  raw counts from Rust in a fixed pool, a calibrated and smoothed pressure kept from one
  step to the next, and events when it crosses a limit.
- `cargo run -p graph-web -- 0.0.0.0:8790` starts the web REPL. Its panels use
  Golden Layout: drag tabs to dock, resize with splitters, or maximise a panel.
  Use **Panels…** to reopen a closed panel, or **reset layout** to restore the default
  arrangement. The library is bundled locally.
  Choose **Plain reactive HTML (inputs and outputs)** in Examples for a small page.
  Its `page.html` cell previews a value in `Html`, which extends `Template`; edit the
  name and count controls in the page to update its outputs. `page` and Runtime show
  ordinary values. Cell edits also run automatically after a short pause. The fixed
  template avoids the larger component tree of the reactive page example. Source:
  `crates/graph-web/examples/plain_page.notebook`. Each compile runs in a child process
  with memory and time limits; `include` is refused there.
  Its **Assistant** panel asks a local model (llama.cpp in Docker, `deploy/llm/`) for
  changes to the cells, which you accept or reject; set `NEWLANG_LLM_KEY_FILE` to the
  model server's key file. See `crates/graph-web/README.md`.
- `cargo run -p graph --example reactive_page` builds an HTML page from a program ([book](book/src/page/README.md),
  `crates/graph/examples/reactive_page/page.graph`): a component given its database once
  with `:` and passed down a tree of views; `update` forgets only what reads what changed.
- `cargo run -p htmx-demo`, then open the address it prints in two windows: a shared to-do
  list served with axum and [htmx](https://htmx.org). The page is a program made of the
  HTML library's elements and daisyUI components (`crates/htmx-demo/src/board.graph`);
  after each change every browser is sent what changed, as ops or as HTML to morph into.
  Everything the page loads is vendored (`crates/graph-html/vendor`), so no network is
  needed. See `crates/htmx-demo/README.md`.
- `crates/graph-html/html.graph` is the HTML library in the book's notation: an element is
  a struct (`P: { class: "lead", inner: H1: { inner: "Hello" } }`), with daisyUI's
  components beside them; `crates/graph-html/notebook.graph` has what a notebook shows
  besides HTML (Markdown, SVG, plots as Vega-Lite specs). `docs/notes/NOTEBOOK_OUTPUTS.md`
  is the hand-off for the notebook.
- `examples/refused/*.graph` (`cargo graph lint examples/refused/empty_value.graph`):
  programs the compiler refuses, one mistake each; each file quotes the error it gets
  (`crates/cargo-graph/tests/examples.rs` lists each one's code and line). `examples/report.graph` (`cargo graph expand`): a struct
  that arranges work done by Rust, exported.
- What each Rust example prints is in its `.out` file beside it (`crates/graph/examples/`).

## Layout

| Crate | Contains |
| --- | --- |
| `graph-syntax` | Rust tokens to the syntax tree; `src/book/` is the book's notation |
| `graph-compiler` | `src/book/`: the evaluator (sets, structs, lists, `for`, `match`, operators, the library), and `lower.rs`, what is left for run time. The prover (`facts.rs`) and the residual terms are shared with the code generator |
| `graph-codegen` | What is left for run time to Rust: stores, the types that run structs, `update`, getters |
| `graph-macros` | `graph!` |
| `graph-runtime` | The `Graph` trait, `Vector` and `Map`, the memo of template instances, the input error `Mismatch` and `Trap` |
| `graph-std` | The stores: the `Store` traits, `VecList`, a fixed pool, text, maps and sets |
| `graph` | Facade: the macro, the runtime types and `graph_std` |
| `graph-html` | A UI library: HTML primitives, a renderer, an htmx server |
| `htmx-demo` | The unit converter built on it |
| `graph-repl` | The REPL (book: Seeing what is left) without a terminal: a line at a time, completion, colours, the library's view of a value |
| `cargo-graph` | `cargo graph …`: errors, pictures, the expansion of a program, and the REPL in a terminal |
| `graph-web` | The web REPL (`App::handle` without a socket; each compile in a child process), on `graph-repl` |

A user crate depends on `graph` and `graph-runtime` (generated code names `::graph_runtime`
and `::graph_std`).

## Tests

The tests come in two tiers.

- **The fast tier**, `cargo test --workspace`: every feature's basic behaviour, quick once
  built. Run it after each change.
- **The full tier**: the fast tier, then the slow checks,
  `cargo test --workspace -- --ignored slow::`. They compile generated Rust with `rustc` (the
  runner cells, `no_std`, `many_expansions`), run every example and notebook through every
  pane, time the speed budgets, and replay whole sessions (TodoMVC, the assistant's timeouts).
  Run it before a merge or a deploy.

A slow check is a `#[test]` in a module named `slow` (`mod slow { use super::*; … }`, in the
file of the checks it belongs with), marked `#[ignore = "slow: the full tier"]`: the fast tier
counts it as ignored, and `--ignored slow::` runs exactly those (a test of something not built
yet is ignored too, but outside any `slow` module, so it is left out). A test that takes more
than a few tenths of a second goes there, unless it is the only check of a feature.

Each crate's integration tests are one binary, `tests/all/main.rs` with a module per file
(the compiler's are `tests/sections/main.rs`): one link per crate rather than one per file.
The `graph` crate has two, `all` and `rust` (the Rust chapter, whose modules are files of
`tests/all`): each `graph!` runs the compiler while its binary is built, so the two halves of
the expansions are built side by side.

What makes a change quick to test is in `Cargo.toml` and `crates/graph-compiler/Cargo.toml`:

- the compiler, the code generator and the dependencies are optimized in the dev profile
  (unoptimized, `num-bigint` took most of the time of every evaluation);
- no LTO, not even within a crate (`lto = "off"`): rustc's default ThinLTO over the codegen
  units of an optimized crate took 10 of the 13 seconds of an incremental rebuild of the
  compiler;
- debug info is line tables only (backtraces and profiles keep files and lines);
- `memchr` and `libc` are given the features the rest of the workspace turns on, so that the
  compiler is built once for both `graph!` (the host) and the tests, not twice.

Run either tier with a memory cap, so that a test that goes wrong cannot take the whole
machine with it, and one build at a time:

```
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 \
    timeout 1800 nice -n 19 cargo test -j 4 --workspace -- --test-threads=8
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 \
    timeout 1800 nice -n 19 cargo test -j 4 --workspace -- --test-threads=2 --ignored slow::
```

(the same wrapper for one crate, `-p graph-compiler`, or for running `cargo-graph` itself).

Measured under that cap (2026-11-28, 16 cores; the peaks are the scope's memory not counting
the file cache):

| | `-j 2` | `-j 4` | `-j 8` |
|---|---|---|---|
| rebuild after a one-line change to the compiler | 23 s, 1.3 GB | 17 s, 1.4 GB | 16 s, 1.6 GB |
| build the tests from nothing | 114 s, 1.5 GB | 59 s, 2.0 GB | 35 s, 2.7 GB |

| tests | 1 thread | 2 threads | 4 | 8 |
|---|---|---|---|---|
| fast tier | | 34 s, 0.7 GB | | 14 s, 1.1 GB |
| slow tier | 245 s, 2.4 GB | 148 s, 2.3 GB | 124 s, 2.6 GB (fails, see below) | |

`GRAPH_MAX_MEMORY_MB` (below) is a cap on the whole test process, every thread of it: keep
the default (2500) for tests, not a smaller one meant for one program (at 800, eight threads
of the fast tier trip it). For the same reason the slow tier runs on two threads: at four, heavy
checks side by side (the units library's laws, the htmx demo's sessions) take the one process
past 2500 MB, and they stop with `E-TOO-BIG`.

The compiler also stops itself: every compile, and every value asked of a program (the REPL,
the web page), has a budget of work (`Budget` in `crates/graph-compiler/src/book/eval.rs`:
20 million steps, 4 million terms, 2 million structs alive, several times what the largest
example needs). Past it the work stops with `E-TOO-BIG`, naming where it was, in `graph!`,
`cargo graph`, the REPL and the web REPL alike, so every test that compiles a program is
bounded too. `GRAPH_MAX_STEPS`, `GRAPH_MAX_TERMS` and `GRAPH_MAX_STRUCTS` set another budget,
`GRAPH_MAX_MEMORY_MB` the most memory the process may hold (2500 MB);
`GRAPH_BUDGET_REPORT=1` prints what each compile used.

- `crates/graph-compiler/tests/sections/`: the book's claims on the evaluator, one binary
  with a module per old section of the book (`s02_syntax`, `s03_narrowing`, `s05_match`,
  `s07_for`, `s09_operators`, `s10_library`, `s11_units`, `s13_left`, …; the numbers are
  mapped to pages in `book/src/section-numbers.md`) and per subject of a section
  (`s03_names`, `s03_every_name_has_a_value`, `s07_members`, `s10_view`, …);
  `errors_and_left` (error codes and what is left for run time), `include`
  (`include` refused, capped, never quoting a file) and `speed`; the evaluator's own
  tests are `src/book/tests.rs` and `src/book/library_tests.rs`.
- `crates/graph/tests/all/`: what crosses to Rust through `graph!`. `book_examples.rs` builds
  the book's examples (and checks that the units library, the sensor's and the page's files
  are the book's blocks); `book_rust.rs`, `book_lists_rust.rs`, `rust_behaviour.rs`,
  `door_checks.rs`, `target_rules.rs` and `module_paths.rs` check the book's Rust chapter;
  `worked_examples_rust.rs`, `features.rs`, `library.rs`, `list_helpers.rs`, `fstrings.rs`
  and `units.rs` run programs from Rust; `sensor.rs`, `reactive_page.rs`, `page_stack.rs`
  and `examples.rs` run the examples (and check what they print); `many_expansions.rs`
  builds many `graph!` with `extern` items in one crate, and one refused, without crashing
  rustc. The Rust chapter's files but `target_rules.rs`, the `*_rust.rs` files and the
  `export_*.rs` files are built as a second binary, `tests/rust/main.rs`.
- `crates/graph-syntax/tests/book_parse.rs`: every program of the book parses.
- `crates/graph-std/tests/all/`: the stores agree with the definitions they keep.
- `crates/graph-codegen/tests/targets.rs`: hand-written targets for the generated Rust;
  `crates/cargo-graph/tests/all/targets_compare.rs` compares the generated code with them.
- `crates/cargo-graph/tests/all/examples.rs`: every `.graph` example builds, or is refused
  with the code and at the line it says, and the tour answers as its comments say.
- `crates/graph-repl/tests/` (the REPL replayed), `crates/graph-html/tests/all/html_graph.rs`
  and `crates/graph-web/tests/` (the web REPL, its limits and its child processes).

A test of something not built yet is kept with `#[ignore = "not built: …"]`, and one that
waits for a question of `OPEN_QUESTIONS.md` names it.

`docs/history/Design.md` is the earlier design, kept for its history; the book (`book/`)
supersedes it. `docs/notes/` holds notes of past work sessions and reviews.
