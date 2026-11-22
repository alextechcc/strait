# Structure review S1: examples, packages, architecture

A review of the workspace with fresh eyes, at commit `df6f91a` (tree clean). Nothing was
changed. The book (`Language.md`) decides what the language means. Nothing below proposes
changing that. Every proposal is about where things live, how they are checked, and how
they are explained.

How the evidence was gathered:
- `cargo test --workspace`: everything passes, in 30 s wall time on a warm cache.
- I ran every example: `cargo run --example …`, `cargo-graph lint|expand|dot` on every
  `.graph` file, and the two servers checked with `curl`.
- A clean build into a separate target directory, with `--timings`.
- `cargo clippy`, `wc -l`, `cargo tree`, and grep.

Each finding gives its **evidence**, **why it matters**, a **proposal**, its **risk** and its
**effort** (S = under an hour, M = half a day, L = a day or more). The plan at the end puts
the findings into three rounds.

---

## 1. Examples

### Inventory

| Example | How it runs | Result |
| --- | --- | --- |
| `crates/graph/examples/units_book` (+ `units.graph`) | `cargo run -p graph --example units_book` | runs; prints 50 / 25 / 21.0975 km/h |
| `crates/graph/examples/sensor` (+ `sensor.graph`, `units.graph`) | `--example sensor` | runs; 12 settles, 2 events |
| `crates/graph/examples/reactive_page` (+ `page.graph`) | `--example reactive_page` | runs |
| `crates/cargo-graph/examples/bench.rs` | `--example bench` | **panics** without arguments (`args[0]`, index out of bounds) |
| `crates/cargo-graph/examples/pretty.rs` | `--example pretty` | **panics** without arguments (`expect("a file")`) |
| `examples/lints.graph` | `cargo graph lint` | **wrong**: see E1 |
| `examples/report.graph` | `cargo graph expand` | **prints nothing**: see E2 |
| `crates/graph-web/examples/plain_page.graph` | the web Examples menu | runs (in tests) |
| `crates/graph-web/src/examples.rs` | 7 inline snippets plus the 4 files above | run by `tests/no_internals.rs` and `tests/notebook.rs` |
| `crates/graph-html/html.graph` | tests only (`tests/html_graph.rs`) | builds |
| `crates/htmx-demo` | `cargo run -p htmx-demo [addr]` | serves; the page renders (htmx comes from unpkg) |
| book case studies §11, §14, §15 | `book_examples.rs` checks that each book block is in its file | pass |

### E1. `examples/lints.graph` says the opposite of what happens, and points at the wrong line
**Evidence.**

```
// `cargo graph lint examples/lints.graph`: the errors and the book's warnings of a program.
odd: Int8 & > 200;    // an empty set (`never`) that nothing uses: a warning
```

`cargo-graph lint examples/lints.graph` prints
`examples/lints.graph:1:1: error E-NEVER: odd has no value … (line 4 of the program)` and
exits 1. That is an error, not a warning. It is reported at 1:1, with the real line pushed
into the message.

The book no longer has warnings at all: `grep -n warn Language.md` finds only the
sensor's `"warn"` event level. The `f` on line 3 shows nothing.

**Why it matters.** This is the first file a newcomer opens in `examples/`. Its comment
contradicts the compiler, and the compiler contradicts the book's "total" design. It also
exposes the diagnostics problem in A3.

**Proposal.** Rewrite it as "what the compiler refuses": two or three programs that do not
build, each with the error code expected in a comment (`// E-NEVER`). Add a test that lints
it and checks those codes. Drop "the book's warnings" from `cargo-graph/src/main.rs` and the
README, or keep `warnings()` only if the book gets warnings back.
**Risk** none. **Effort** S.

### E2. `examples/report.graph` predates `export`, so `expand` writes nothing
**Evidence.** `cargo-graph expand examples/report.graph` prints an empty line. `dot` on
the same file draws the full graph, because `dot` plans every struct while `expand`
follows exports. The file has six `extern T;` lines and no `export report;`. The same
program appears under a different name in `crates/graph/tests/spec18.rs:81`
(`mod report_graph`, with `extern Order = crate::report::Order;`). That test is
compiled; the example is not.

**Why it matters.** After E1, this is the second root example, and it shows nothing. `dot`
and `expand` disagree about what a program exposes, which breaks the book's §12 rule that
Rust sees only what is exported.

**Proposal.** Add `export report;`. Make `dot` use the same export set as `expand` (draw
exported structs only, or say why a struct is not drawn). Add the file to the examples
test (E9).
**Risk** low. **Effort** S.

### E3. The two copies of the units library disagree, and the difference does nothing
**Evidence.** `diff crates/graph/examples/units_book/units.graph crates/graph/examples/sensor/units.graph`:
- The sensor copy adds `_ => NotMine` arms to `add`, `sub`, `mul`, `div` and `cmp`. The
  book (§11) has none.
- It adds `pascal` and `Kilopascals`, which neither §14 nor `sensor.graph` uses.
- It drops `pace`.

I deleted the five `NotMine` arms from a scratch copy and compared the output of
`cargo-graph expand`. The 10,045 bytes were **byte-identical**: the arms are dead.

`book_examples.rs::blocks_are_in` checks only that every line of the book's block appears
in the file. It never checks the other way, so extra arms pass.

There is a third, unrelated units model in `crates/htmx-demo/src/main.rs`. It uses
`dim: "length"` strings and `scale`, where the book uses dims structs.

**Why it matters.** The book says §14 uses "the units library of section 11" and "its copy
of the library". The copy is not that library. Someone reading `sensor/units.graph` learns
an idiom (`_ => NotMine`) that the book's §9 reserves for deferring on purpose. The web
REPL loads both copies (`examples.rs:17-18`).

**Proposal.** The copy exists because `units_book/units.graph` contains `pace` and
`export pace;`, which would leak into any program that includes it. Split the file:
- `examples/units/units.graph`: the library only, verbatim from §11.
- `units_book/pace.graph`: `include "../units/units.graph"; pace: …; export pace;`.
- `sensor/sensor_units.graph`: the volts, pascals and sensitivity of §14, built on
  `include` of the library.

Then there is one library and no copy. Update the §14 sentence "adds them to its copy of
the library" (a wording fix in the book's prose, not a change to what it means). Make
`blocks_are_in` check both ways for the library file: the file is exactly the book's
block. For htmx-demo, either say in its doc comment that this is deliberately a simpler
units model, or build it on the shared library once §16's "lists of a choice of structs"
lands.
**Risk** low. The `include` path rules are tested (`include.rs`, `module_paths.rs`).
**Effort** M.

### E4. `html.graph` and the reactive page each have their own node shapes, and HTML escaping is written three times
**Evidence.**
- `crates/graph-html/html.graph` has `Close: { node: "close" }`. The book §15 and
  `reactive_page/page.graph` have `Close: { node: "close", kind: Str }`.
  `page.graph` says why it copies: "A small copy of the shapes of html.graph … (Here a
  closing node names its element …)".
- Escaping is written three times:
  - `esc` in `page.graph:26-31`;
  - the same four `replace` steps inline in `graph-web/examples/plain_page.graph`
    (`amp`, `lt`, `gt`, `safe_name`);
  - Rust in `graph-html/src/lib.rs`.
- `plain_page.graph` also defines `greeting`, which nothing reads. Its first comment says
  "the named Graph inputs; outputs are recomputed by Graph", using the Rust trait's name for
  the language's struct.

**Why it matters.** These are the three HTML examples, and each teaches a slightly
different HTML model. `html.graph` is described (README, htmx-demo docs) as "the page
library in the book's notation", but the book's own page cannot use it.

**Proposal.**
- Give `html.graph`'s `Close` a `kind`, as in the book. That is a library choice, not a
  change to the language.
- Move `esc`, `attr_html`, `node_html` and `render` into `html.graph`.
- Have `page.graph` and `plain_page.graph` include it. In the web REPL, where `include` is
  refused, type its statements first, as is already done for units.
- Delete `greeting` and fix the comment.

**Risk** low to medium. §15's `blocks_are_in` check needs the blocks to stay findable, so
point it at both files. **Effort** M.

### E5. There is no tour: the first example is a units library
**Evidence.**
- `examples/` holds two files, both broken (E1, E2).
- The runnable examples are the three case studies, each between 100 and 200 lines of the
  language, and the sensor needs a pool store.
- The small, friendly programs exist only as Rust string constants in
  `crates/graph-web/src/examples.rs`: `ROOM`, `SHAPES`, `FACT`, `VEC2`, `WORDS`,
  `RANKS`, `INPUTS`. They cannot be reached from the CLI or `graph!`, and they have no
  comments.
- The README's Examples section opens with `units_book`.

**Why it matters.** A newcomer has no path from "hello" to the case studies. Meanwhile the
graded snippets already exist and are tested; they are just buried in the web crate.

**Proposal.** Create `examples/tour/`, one file per step. Each file is commented, ends with
the expected answers as `// => …` lines, and names the book section it follows:

| File | Shows |
| --- | --- |
| `01_hello.graph` | `greeting: "hello"; answer: 42;`, `f"…"` |
| `02_sets.graph` | `Adult`, narrowing, `never` |
| `03_structs.graph` | `ROOM` |
| `04_match.graph` | `SHAPES` |
| `05_lists_for.graph` | `RANKS` |
| `06_self.graph` | `FACT` |
| `07_operators.graph` | `VEC2` |
| `08_regex.graph` | `WORDS` |
| `09_rust.graph` | the book's `scale` and `counter`, with `export` |

Plus one Rust example, `crates/graph/examples/hello.rs`: the README's `scale`, run.

`graph-web/src/examples.rs` then `include_str!`s these files instead of holding its own
copies. Each tour file runs with `cargo graph repl examples/tour/03_structs.graph` (the
REPL already loads files).
**Risk** none. **Effort** M.

### E6. The developer tools under `cargo-graph/examples` panic without arguments, and one is a CLI command in disguise
**Evidence.** `bench` panics: `index out of bounds: the len is 0`. `pretty` panics:
`a file`. `pretty` is `cargo graph expand` laid out with prettyplease. The same layout
already exists inside the REPL (`repl.rs:964`, `rust_of_in`).

**Proposal.**
- Make `pretty` a flag of the CLI (`cargo graph expand --pretty`), reusing
  `repl::rust_of_in`.
- Make `bench` print its usage when given no arguments, or turn it into
  `cargo graph bench <file>`.
- The review documents (`targets/REVIEW3.md`) tell readers to use
  `--example pretty`; update them.

**Risk** none. **Effort** S.

### E7. Stale comments in examples and tests
**Evidence.**
- `book_examples.rs:849` and `:863` say "which reads its `extern` lines as `graph!`
  does". They mean `export`.
- `graph-codegen/src/book.rs:6` says "unless `extern X = path;` names another store".
  The book says `export X = path`.
- `crates/graph-std/DESIGN.md:240, 254, 317-318` use `extern List = graph_std::VecList;`
  and `extern Readings = …`.
- In htmx-demo, the 14 `export` lines are indented one level deeper than the statements
  around them (`main.rs:43-57`), which looks like a mechanical insertion. Two names
  (`names`, plus the 11 units) are exported one per line where a reader expects the
  units, `AnyUnit` and `answer`.

**Proposal.** One sweep with `grep -nE "extern [A-Z]\w* = "` over comments and documents.
Re-indent the export block.
**Risk** none. **Effort** S.

### E8. Book idioms in the examples are otherwise current
I checked:
- `f"…"` is used in the units library, the sensor's event message, `page.graph`'s
  `attr_html` and `html.graph`'s `on`.
- `export` is present in every runnable example except `report.graph`.
- Match arms follow Rust's rule for names: `other => other` in `plain_page`, `o & Open`
  in `page.graph`.
- The terminology rule holds: no "function" or "call" except for Rust functions, which
  are allowed.

Nothing to do beyond E1-E7.

### E9. Nothing checks the root `examples/` or the `cargo-graph` examples
**Evidence.** `grep -rn "lints.graph\|report.graph"` finds only the README. The
`crates/graph/examples/*.rs` are compiled by `cargo test` but never run, so their printed
numbers are not checked. The scenarios are re-checked by hand in `tests/sensor.rs` and
`tests/reactive_page.rs`.

**Proposal.** Add `crates/cargo-graph/tests/examples.rs`. It would:
- lint every `examples/**/*.graph` and every `crates/*/examples/**/*.graph`;
- compare each file's `// E-…` and `// => …` annotations with what the REPL answers.

Add one test that runs `cargo run --example units_book` and compares its stdout with a
small checked-in `.out` file. Do the same for `sensor` and `reactive_page`.
**Risk** none. **Effort** M.

---

## 2. Package structure

### Dependency graph (normal dependencies)

```
graph-syntax ─► graph-compiler ─► graph-codegen ─► graph-macros (proc-macro)
                     ▲   ▲               ▲               │
                     │   │               │               ├─► graph-std ──┐
cargo-graph ─────────┘   │   (CLI + REPL lib; rustyline, syn, prettyplease)
     ▲                   │                                               │
graph-web ───────────────┘ + graph-html + serde_json + libc               │
graph ─► graph-macros, graph-runtime (regex), graph-std ◄─────────────────┘
htmx-demo ─► graph, graph-runtime, graph-html, graph-std
graph-html ─► graph-runtime
```

### P1. `graph-std` depends on the proc-macro, which forces three `#[path]` source copies
**Evidence.** `graph-std/src/lib.rs:53` calls `graph_macros::library_anchors!()`. That
gives go-to-definition for library names. Because of it, graph-std depends on
graph-macros, and through it on codegen and the compiler. So the compiler cannot depend on
graph-std, and three workarounds include graph-std's source files directly:
- `graph-compiler/src/lib.rs:17` includes `#[path = "../../graph-std/src/text.rs"] pub mod run_text`,
  with a comment explaining the cycle.
- `graph-codegen/tests/targets/support.rs:15-23` includes five graph-std files by
  `#[path]` and keeps "verbatim copies of the few trait and error items"
  (targets/README.md).
- The prelude for the hand-written targets has to be re-created by hand.

Building any user crate also compiles the whole compiler as a dependency of graph-std,
which is what it already pays for the macro.

**Why it matters.** Copied source drifts. A store crate that depends on a compiler is
upside down, and it blocks P8 (graph-std as a plain `no_std` leaf crate).

**Proposal.** Move `library_anchors!()` out of graph-std into the facade `graph`, as
`graph::library`. That is where a user's go-to-definition lands anyway: generated code
names `::graph_std`, so point the anchors' path at `::graph::library`. Then graph-std
depends on nothing of ours. Then:
- `graph-compiler` depends on `graph-std` (default features off, or only `text`) instead
  of the `#[path]` include;
- `graph-codegen`'s targets get graph-std and graph-runtime as `[dev-dependencies]`, so
  `support.rs` and the copies go, as targets/README.md itself proposes.

**Risk** medium. Go-to-definition from library names must be re-verified in
rust-analyzer, and the 'Built, with limits' bullet in book §16 that names
`graph_std::library` changes its wording. **Effort** M.

### P2. The REPL lives in the CLI crate, so the web server compiles a line editor
**Evidence.** `graph-web` depends on `cargo-graph` for `cargo_graph::repl::{Repl, rust_of}`
(`lib.rs:43`, `notebook.rs:16`). `cargo-graph`'s normal dependencies are rustyline,
`syn` with `full`, and prettyplease. rustyline is used only by `main.rs`. So `graph-web`
builds rustyline for nothing, and any crate that wants the REPL engine takes in a binary
crate's dependencies. `cargo-graph/src/lib.rs` is five lines that exist only to expose
`repl` and `highlight` to graph-web.

**Proposal.** Create a `graph-repl` crate (library only) holding `repl.rs` and
`highlight.rs` and depending on compiler, codegen, syntax, syn and prettyplease.
`cargo-graph` (binary plus rustyline) and `graph-web` both depend on it.
`graph-web/src/notebook.rs` arguably belongs beside it too: it is the REPL as cells, with
no HTTP in it.
**Risk** low; it is a move. **Effort** S-M.

### P3. `book` is a leftover name for "the only notation"
**Evidence.**
- `graph-syntax/src/book/` is the only parser now; `surface.rs` was deleted.
- `graph-compiler/src/book/` has 22 public modules and is the evaluator and lowering.
- `graph-codegen` has `book.rs` (stores) next to `lib.rs`, plus `book_expand`,
  `book_expand_in`, `book_expand_with`, `BookItems`, `BookError`, `BookProgram` and
  `compile_book`.
- Test files are named `book_*.rs` alongside non-`book` test files that test the same
  notation.

The word now means "the new notation" against an old one that no longer exists.

**Why it matters.** It doubles every path (`graph_compiler::book::lower::compile_tokens_in`)
and suggests a second notation that isn't there. That makes the codebase harder to read
for a newcomer, and the designer has stated a preference for plain terms.

**Proposal.** Rename by role, as in A1's target layout:
- `graph_syntax::{ast, parse, show}`;
- `graph_compiler::{eval, lower, ir}`;
- `graph_codegen::{stores, graph, tidy, nav}`;
- `Program`, `Error`.

Keep `pub use` aliases for one round so tests keep compiling, then delete them. Do it in
one mechanical commit with nothing else in it.
**Risk** low but noisy: every import changes. **Effort** M.

### P4. Ten entry points into the compiler, with flags as positional booleans
**Evidence.** `grep -rn "pub fn compile" graph-compiler/src` finds:
- `compile_book`, `compile_parsed`, `compile_parsed_with` and `compile_parsed_in`
  (`book/mod.rs`);
- `compile_book_with_externs` and `compile_book_with_externs_in` (`externs.rs`);
- `compile_tokens`, `compile_tokens_in`, `compile_str` and `compile_str_in` (`lower.rs`).

`graph-codegen` adds `generate`, `generate_with(c, nav: bool)`, `book_expand`,
`book_expand_in` and `book_expand_with(ts, dir, files, nav: bool)`. Callers write
`book_expand_with(ts, dir, Files::Read, false)` (`pretty.rs`).

The REPL uses `compile_book_with_externs_in`, `graph!` uses `compile_tokens_in`, and the
web worker uses both. Three front ends each choose their own combination.

**Proposal.** Two types:
- `Source { text | tokens, dir, files: Files }`;
- `Options { externs, nav }`.

And two functions:
- `graph_compiler::evaluate(&Source) -> Result<Program, Error>`, which gives values, for
  the REPL;
- `graph_compiler::lower(&Source) -> Result<Compiled, Error>`, which gives Rust, for
  `graph!`, `expand` and the web's Rust pane.

Plus `graph_codegen::expand(&Source, &Options) -> TokenStream`. Keep the old names as thin
wrappers for one round.
**Risk** low. **Effort** M.

### P5. Everything is `pub`
**Evidence.** `graph-compiler/src/lib.rs` has `pub mod` for every module and
`pub use cx::*; pub use value::*;`. `book/mod.rs` has 22 `pub mod`. `graph-codegen` uses
`use graph_compiler::*` (`lib.rs:4`). Four public functions are used nowhere:
- `facts::contains_iv`;
- `types::alt_set`, `types::failure_desc` and `types::is_failure_desc`;
- `value::as_map`.

The compiler gets no unused-item warnings precisely because everything is public.

**Proposal.** Once P4 is done, make the compiler's surface the two functions and the types
they return: `Program`, `Compiled`, the IR types codegen reads, `Error`, `view`, and
`include::Files`. Use `pub(crate)` everywhere else. The dead functions then show up as
compiler warnings; delete them.
**Risk** low. **Effort** M (it follows P4 and P3).

### P6. Tests are in the wrong crate, and named after history instead of the subject
**Evidence.** `crates/graph/tests` has 31 files. 13 of them never use `graph!` and
test only the evaluator through `book_support`:
- `book_core` (1704 lines), `book_lists`, `book_ops` and `book_units`;
- `lists_shapes`, `members`, `names`, `names_patterns` and `review_lists`;
- `total`, `view`, `page_stack` and `book_left`.

Yet they sit in the facade crate, so each links the macro, graph-std and graph-runtime.
Each is its own binary: in the timings, `names_patterns` (69 lines) takes 12.5 s and
`names` takes 11.9 s.

Names that record a process rather than a subject:
- `review_lists.rs` ("the first review's findings");
- `review2_rust.rs` ("Review 2");
- `spec18.rs` ("the earlier specification's section 18");
- `graph-compiler/tests/spec.rs` (the same);
- `total.rs` ("design analysis, Part A");
- `features.rs`, `library.rs` and `units.rs` ("rewritten from the earlier notation").

The README's test list is out of date: it misses `fstrings`, `total`, `total_door`,
`names*`, `members`, `module_paths`, `target_rules`, `page_stack`, `view`,
`list_helpers` and `lists_shapes`. Fixtures (`geometry.graph`, `include_modules/`)
sit loose among the tests.

**Why it matters.**
- To find the tests for `^name` you must know it was "design analysis Part B".
- Changing codegen rebuilds evaluator tests that cannot be affected.
- Every test binary costs a link step.

**Proposal.**
1. Move the 13 evaluator-only files to `graph-compiler/tests/`, together with
   `book_support`, as one binary: `tests/book/main.rs` with `mod s03_narrowing; …`, one
   module per book section.
2. Fold `spec18`, `review2_rust`, `review_lists`, `features` and `library` into the
   section modules they test, keeping each test's name or its finding id in a comment.
3. In `crates/graph/tests`, keep only what crosses `graph!`, in about five binaries:
   `rust_s12.rs` (book_rust, book_lists_rust, review2_rust, target_rules, total_door,
   module_paths), `case_studies.rs` (sensor, reactive_page, units), `fstrings.rs` and
   `examples.rs`.
4. Move the fixtures to `tests/fixtures/`.
5. Generate the README test list or shorten it to one line per crate.

**Risk** medium: a mechanical move, but test names change. Check that the
`#[ignore = "…OPEN_QUESTIONS #n"]` markers survive. **Effort** L.

### P7. The root is full of session notes; one file is a design that contradicts the rules
**Evidence.** Files at the root, all tracked by git:
- `DESIGN_ANALYSIS.md` (5865 lines), `IMPLEMENTATION_LOG.md` (1055) and
  `OPEN_QUESTIONS.md` (895);
- `Design.md` (2014). It says it is a design tab for "version 1" and calls a computation
  "a function", against the rules;
- `REPL_CHANGES_HANDOFF.md` (64). It names `/home/alex/.claude/jobs/…/tmp/web` and says
  "Work has stopped; no test server is running";
- **two `rustc-ice-2026-11-21T05_21_28-*.txt` crash dumps** (see A4).

In crates:
- `graph-codegen/tests/targets/` holds 2,300 lines of review history:
  `REVIEW.md`, `REVIEW2.md`, `REVIEW3.md` and `TARGETS_ROUND_A1-3.md`;
- `graph-web/UX_ROUNDS.md`.

**Proposal.**
- Delete the ICE files and the handoff note, and add `rustc-ice-*.txt` to `.gitignore`.
- Move `Design.md` to `docs/history/design-v2.md`, with a banner: superseded, uses old
  terms.
- Move `IMPLEMENTATION_LOG.md`, `DESIGN_ANALYSIS.md`, the targets reviews and rounds, and
  `UX_ROUNDS.md` into `docs/log/` and `docs/reviews/`.
- Keep `README.md`, `Language.md` and `OPEN_QUESTIONS.md` at the root. Tests cite the
  last one.

`targets/README.md` stays: it explains the test.
**Risk** none; check links with grep first. **Effort** S.

### P8. "Pay for what you use" at the crate level: `graph-runtime` always brings `regex` and `std`
**Evidence.** `graph-runtime/Cargo.toml` makes `regex = "1"` unconditional. The only use is
`lib.rs:679-690`: a thread-local `HashMap<String, Regex>` that compiles a pattern at run
time. `graph-runtime` uses `std` throughout (`Arc`, `HashMap`, `OnceLock`). `graph-std`, by
contrast, has `std` and `alloc` features and `no_std`. The sensor case study (§14) is "a
machine [that] has no heap". The compiler, meanwhile, already builds regex DFAs
(`regex-automata` with `dfa-build`, `book/regex.rs`).

**Proposal.**
- Put `regex` behind a `regex` feature of graph-runtime, enabled by `graph`'s default
  features. Generated code that matches a regex as the program runs then needs the
  feature, and a clear `compile_error!` says so if it is missing.
- Later: since every pattern is known when compiling, emit a serialized
  `regex-automata` dense DFA as a `static`. Then run time needs only `regex-automata`'s
  `no_std` search and no pattern compiler.
- Split graph-runtime into `core` items (`Mismatch`, `Trap`, `Graph`), which can be
  `no_std`, and `std` items (the memo, `Map`, `Vector`).

**Risk** medium: it touches generated code. **Effort** M for the feature, L for the DFAs.

### P9. Three readers of the library, three keyword lists, three Rust keyword lists
**Evidence.**
- Library listings:
  - `cargo-graph/src/repl.rs:773` `library_defs()` parses `library.graph` and reads
    the comment above each line;
  - `graph-codegen/src/book.rs:2295` `library_names()` parses it again for the anchors;
  - `graph-web/src/library.rs` is 117 hand-written entries: group, give, read, about,
    example.
- Language keywords:
  - `graph-syntax/src/book/parse.rs:41` (the source of truth);
  - `cargo-graph/src/highlight.rs:13` (a copy);
  - `graph-web/src/page2.html:197` (`KW`, missing `as fn any type if then else where impl static`).
- Rust keywords: `graph-codegen/src/book.rs:28` (`RUST_KEYWORDS`),
  `graph-codegen/src/lib.rs:7414` (`is_keyword`) and
  `graph-compiler/src/book/include.rs:280`.

**Proposal.**
- Export `graph_syntax::KEYWORDS` and `RUST_KEYWORDS` once.
- The web page gets its keywords from an endpoint (`/api/keywords`) or a generated JS
  constant.
- Add `graph_compiler::library::entries()`, returning name, statement text, doc comment
  and line, for the REPL, the anchors and the web.
- Keep the web's grouping and examples, but have a test check that every web entry names
  a real library name and that every library name is in some group.

**Risk** low. **Effort** M.

### P10. Smaller package items
- `cargo-graph` has `syn` and `prettyplease` as normal dependencies. That is correct
  (`repl.rs:964` uses them), but they move with P2.
- `graph-web` keeps the same `UNITS` `include_str!` twice (`lib.rs:54` and
  `examples.rs:17`).
- `cargo clippy --workspace --all-targets` **fails**. There is one deny-by-default error,
  `never_loop`, at `graph-compiler/src/book/lower.rs:450` (`def_span` returns on the
  first element of the loop), plus about 30 warnings. So clippy cannot gate anything
  today. Fix that one and add clippy to the round checklist. (S)
- There is a dead `fn _unused(_: Rc<Desc>) {}` at `graph-codegen/src/lib.rs:7312`.
- `cargo build` warns about an unused `check` in `cargo-graph/tests/targets_compare.rs:156`.
- `crates/graph/Cargo.toml` names `graph-html = { path = "../graph-html" }` directly. It
  and `graph-web` should use `workspace = true` like the rest; `graph-html` is missing
  from `[workspace.dependencies]`.

### Build times (clean build: `--workspace --all-targets`, 16 cores, separate target directory)
- **36.6 s wall time, 4 min 29 s of CPU.** Warm `cargo test --workspace` takes 30 s, 11 s
  of it the web's `page_speed`.
- The slowest units:
  - `graph-codegen` lib, twice, as host and target: 16.9 s each, at opt-level 2;
  - `graph-compiler` lib: 11.8 s, 10.3 s, and 11.2 s for its unit tests;
  - roughly 25 test binaries in `crates/graph/tests` at 4-15 s each.
- **Touching one file** (`touch`, then `cargo build --all-targets`): 17.5 s for
  `graph-codegen/src/lib.rs` and 13.9 s for `graph-compiler/src/book/eval.rs`. Most of
  that is the codegen crate compiled at opt-level 2.
- Proposals:
  - Split `graph-codegen/src/lib.rs` (A1). Smaller modules give rustc more codegen units
    to work on in parallel.
  - Move the evaluator tests out of the macro's dependency tree (P6).
  - Merge `crates/graph/tests` into about five binaries (P6).
  - Consider `opt-level = 1` for codegen in dev if expansion speed holds (measure with
    `bench`).

---

## 3. Architecture

### The pipeline as it is

```
text / Rust tokens
  └─ graph-syntax: tokens() (spaces f"/t" for rustc), book::parse → ast::Program (spans kept)
       └─ graph-compiler::book::eval (Ev, V values, sets, match, for, ops, library.graph)
            ├─ BookProgram: show/view/tree/preview/left (REPL, notebook, web Values)
            └─ book::lower → Compiled { Cx terms (residual IR), exports, BookItems }
                 └─ graph::plan (slots, guards, levels: "the graph Rust runs")
                      └─ graph-codegen: Gen::graph_pass … + book.rs stores
                           └─ token post-passes (prune_lets, inline_scalar_lets, dedup_fns,
                              short_paths, home_items, shift_relative) → tidy (syn round trip)
                                └─ graph-runtime / graph-std at run time
```

### A1. `graph-codegen/src/lib.rs` is 8,594 lines, with one function of about 2,600 lines and a state struct of 60 fields
**Evidence.**
- `lib.rs` has 50 top-level items. `impl<'c> Gen<'c>` runs from line 220 to 6893.
- `fn graph_pass` runs from line 2360 to the next method at 4976: **about 2,616 lines in
  one function**.
- `fn prim` is about 680 lines, `fn expr` about 440 and `book.rs::store_items` about 520.
- `struct Gen` has about 60 fields (`generate_with`, lines 6908-6975): `same_fns`,
  `id_fns`, `tpl_done`, `clauses`, `gets`, `guards_seen`, `clause_lets`, `nonzero`,
  `tpl_given`, `slot_opt`, `moved_locals`, `moved_ports`, `walked_ports`, `ref_slots`,
  `hash_maps`, `into_tpls`, `false_terms`, `cleared_maps`, `ref_tpls`, `tpl_slot_opt`,
  `refusal_when`, `asserts`, `in_const`, and more.

Other large files:
- `graph-compiler/src/book/lower.rs`: 3,924 lines, 41 items (`struct_item` about 330
  lines, `run` about 250);
- `eval.rs`: 1,967;
- `sets.rs`: 1,749.

**Why it matters.** Code generation is where "pay for what you use" lives, and nobody can
review a 2,600-line function. Each fix adds another flag field to `Gen`. The three review
rounds of the targets show how much work goes into this crate. The 17.5 s rebuild for a
one-line change makes every one of those rounds slow.

**Proposal.** Split by what is produced, not by technique:
- `codegen/stores.rs` (today's `book.rs`);
- `codegen/graph/` (`graph_pass` cut by phase: slots and ports, `new` and setters,
  `settle`, getters, door checks, templates);
- `codegen/expr.rs` (`expr`, `prim`, `guard_expr`, `checked_op`);
- `codegen/text.rs` (format, `static_text`, `refold_format`);
- `codegen/maps.rs` (`choose_hash_maps`, lookups);
- `codegen/post.rs` (the token passes, see A2);
- `tidy.rs` and `nav.rs` as they are.

Group `Gen`'s fields into sub-structs per phase, each owning its own state: `Slots`,
`Templates`, `Texts`, `Refusals`. First step, without moving any logic: cut `graph_pass`
into the methods its comment headers already name. The targets tests, `targets_compare`
and the `crates/graph/tests` golden checks guard the output.
**Risk** medium: a big diff, but the output is compared byte for byte (see the
`cmp` method under A2). **Effort** L, spread over rounds 2-3.

### A2. Optimizations are done by pattern-matching emitted Rust tokens
**Evidence.**
- `prune_lets` (`lib.rs:8374`) finds `let name` by its first two tokens. It treats any
  identifier anywhere in the tail as a use, ignoring scopes and shadowing.
- `inline_scalar_lets` (`:7919`) matches the exact shape
  `[let, name, :, prim, =, rest.., ;]` against a list of type names.
- `dedup_fns` (`:8408`) compares the bodies of emitted `fn`s as tokens.
- Others in the same style: `replace_number`, `first_number`, `nonzero_gets`,
  `shift_relative` (rewrites `self::` and `super::` by depth), `short_paths` and
  `home_items`.
- Then `tidy.rs` (1,261 lines) parses the whole expansion with `syn` and prints it again.
  It "leaves as it was" anything that does not parse.

**Why it matters.** These passes are correct only as long as the emitter keeps the token
shapes they expect. A change in `expr` that writes `let x: f64 = …` differently silently
turns an optimization off. A `let` read only through a macro, or a shadowed name, can
break it. This is where "pay for what you use" quietly regresses. The information these
passes rebuild (which terms are read, which are scalars, which templates are equal) is
already exact in the residual IR and `plan`.

**Proposal.**
- Short term, in round 2: give each pass a unit test with its own token shapes, so a shape
  change fails loudly instead of losing the optimization.
- Medium term, in round 3: move liveness and dedup to the IR. `plan` already knows the
  readers of each slot. Templates with equal bodies are identical `TermId`s, since terms
  are made only once (`cx.rs` header). Emit `let`s only for live terms.
- Keep `tidy` for layout only.

**Risk** medium to high in round 3, so do it behind the byte-comparison. **Effort** L.

### A3. Error plumbing loses the column and points macro errors at the whole invocation
**Evidence.**
- `BookError { code: String, message: String, line: usize }` (`book/mod.rs:56`) has no
  column and no span.
- `lower.rs:187 book_diag` converts it to `Diag { code: &'static str, msg, span }` with a
  hand-written list of codes. Any other code becomes `E-BOOK`. The span is always
  `Span::call_site()`, and the line is appended as text: `"(line {} of the program)"`.
- `graph-codegen/src/book.rs` (`book_expand_with`) emits `compile_error!` at that span, so
  inside `graph! { … }` **every evaluator error underlines the whole macro**.
- In the CLI, `cargo graph lint` prints `file:1:1: error E-NEVER … (line 4 of the program)`
  (seen with `examples/lints.graph`), and warnings go through a separate `println!` format
  (`main.rs:283`).
- The parser keeps exact spans; go-to-definition from the expansion uses them (`nav.rs`).

**Why it matters.** The error is the main way a user meets the compiler. The span already
exists in the AST and is thrown away twice. Two error types, with a string map between
them, invite more codes to fall into `E-BOOK`.

**Proposal.**
- One `Error { code: &'static str /* or an enum */, message, span: Span, notes: Vec<(Span, String)> }`
  shared by the evaluator, lowering and codegen.
- The evaluator records the span of the statement or expression it was working on. It
  already does this for `left.rs` ORIGINS.
- Remove `book_diag`'s map.
- `graph!` then points `compile_error!` at the statement.
- The CLI prints `file:line:col`, using the line of the statement's span.
- The REPL and the web compute positions from the span the same way.

**Risk** medium. Many tests match message text, so keep the text and change only the
position. **Effort** M-L.

### A4. Per-compile state lives in thread-locals, and one of them crashed rustc
**Evidence.** Seven `thread_local!`s hold per-program state:
- `externs.rs:35` `ITEMS` (holds `Rc<ExternTy>`, which contains a
  `proc_macro2::TokenStream`);
- `val.rs:265` `STRUCTS`;
- `left.rs:36` `ORIGINS` (holds `Rc<ast::Statement>` with spans);
- `strict.rs:67` `MAYBE` and `CHECKING`;
- `regex.rs:63` `DFAS`;
- `opfields.rs:29` `NAMES`;
- `graph-codegen/src/lib.rs:8400` `COPY_STORES`.

`externs::register` clears `ITEMS` at the **start** of the next compile, not the end of
this one. Inside a proc macro, a `TokenStream` from compile N is a handle into rustc's
bridge that is only valid for invocation N.

The committed `rustc-ice-2026-11-21T05_21_28-3450361.txt` is exactly this crash:
`use-after-free in proc_macro handle`. The backtrace is
`proc_macro::bridge::Methods::ts_drop`, then `drop_in_place::<graph_compiler::value::ExternTy>`,
then `Rc<Desc>`, then `Vec<book::val::V>`, then `(String, book::externs::Item)`.

Also, `externs.rs:125` does `Box::leak(Box::new(lit))` on each extern function of every
compile. The terminal REPL recompiles the whole program on every line, so it leaks there.

**Why it matters.** This is the one finding that can crash the user's build. It is
intermittent, depending on how rustc schedules macro invocations on threads. Hidden global
state also makes the evaluator hard to reuse: two compiles on one thread interleave, as
in the notebook and the assistant.

**Proposal.**
1. Round 1: add a guard in `book_expand_with` (and in `compile_tokens_in`) that clears
   **every** per-compile thread-local on exit, including on panic. Make `ITEMS` store the
   path as a `String` and rebuild tokens at emit time, so no proc-macro handle outlives an
   invocation. Delete the ICE files. Add a test that runs two `graph!` invocations with
   `extern` types in one crate. `book_rust.rs` has some; the crash also needs rustc's
   cross-thread execution, so treat the test as a smoke test.
2. Round 3: replace the thread-locals with a `Session` owned by `Ev` (and `Gen`). The
   `&'static ast::Expr` leak then becomes a borrow from the session.

**Risk** low for step 1, medium for step 2. **Effort** S for step 1, L for step 2.

### A5. Codegen re-derives knowledge the compiler already has
**Evidence.** `Gen` has `eval_known` (`lib.rs:6781`), `known_cond`, `known_but`,
`const_capable`, `int_bounds`, `int_range`, `can_trap`, `tests_nonzero`, `is_cheap`,
`reads_once` and `excludes`. Many of these ask the prover (`facts.rs`) again through
`cx`. So the backend does analysis, and the line between "what is left" (lower and plan)
and "how Rust writes it" (codegen) is blurred.

**Proposal.** Over rounds 2-3, move facts that do not depend on Rust's syntax into `plan`
as annotations on slots and terms: known, cannot trap, read once, nonzero, integer range.
Codegen then reads them and never calls the prover. Start with `can_trap` and `nonzero`,
which feed `Result` and `NonZero`.
**Risk** medium. **Effort** L.

### A6. graph-web: one 1,568-line `lib.rs`, a hand-rolled HTTP server, and a 1,210-line inline script
**Evidence.**
- `lib.rs` mixes:
  - HTTP parsing (`parse_request` and `form`, lines 185-262);
  - the worker protocol (`worker_main` and `work`, 281-437);
  - shaping JSON for the page (438-541);
  - the Values tree job (`tree_job`, about 290 lines);
  - sessions and limits (853-960);
  - routing (`App::handle`, 1124-1215);
  - the limits on child processes (1480-1502);
  - serving the vendored files.
- `page2.html` is 1,394 lines: 126 of CSS and a 1,210-line `<script type="module">`
  holding about 158 functions or arrows. It is served at `/`.
- `page.html` (351) is "the page before the notebook", kept at `/classic`. It is tested
  only for its `<title>`.
- `assistant.js` is already a separate file. Nothing tests the JavaScript; Rust tests
  check strings in the page.
- The layering below the HTTP code is good:
  - every request becomes a JSON job for a child process (`graph-web --worker`) with
    memory and time limits;
  - the notebook is the REPL as cells;
  - the assistant (`assistant.rs` 1,443, `assistant/llm.rs` 602, `assistant/tools.rs`
    554) uses the same sandboxed worker.

**Proposal.**
- Split `lib.rs` into `http.rs` (request and response parsing), `worker.rs` (jobs: line,
  complete, run, tree, steps, rust), `session.rs` (`App`, `Session`, limits), `tree.rs`
  and `routes.rs`. The public API stays `App::handle`.
- Delete `page.html` and `/classic`. Rename `page2.html` to `page.html`.
- Move its script into `page/*.js` modules (notebook, values, visualizer, layout, api),
  served like `assistant.js`.
- Add one small headless smoke test that loads the page and runs an example. `UX_ROUNDS.md`
  shows headless Chromium is already in use by hand.
- The worker starts a new process and **recompiles the whole session from text on every
  request**, completion included (`work` → `session_repl` → `repl.line`). That is the
  sandbox's safety model, so keep it. But note it as the reason for `page_speed`'s 11 s,
  and a candidate for a warm worker pool with the same limits.

**Risk** low for the splits and the deletion; the JS split is medium, since it is untested
today. **Effort** M, plus M for the JS.

### A7. Hidden `__text_*` externs: the library reaches Rust by name prefix
**Evidence.** `lower.rs:470` has `if name.starts_with("__text_")`, and `__text_float` is
special-cased to `Option<f64>`. `graph-web/src/lib.rs:842` filters names starting with
`__` out of `defined_names`. Together with the `run_text` `#[path]` include (P1), this
gives `text.int` and `text.float` their run-time step.

**Why it matters.** This is a reserved-name convention known in three places, against
"minimal magic" and "no special-case rules". It is not a language change, only where the
library's Rust side is declared.

**Proposal.** Once P1 has landed, the library can name its Rust items with ordinary
`extern … = ::graph_std::text::parse_int;` lines in `library.graph`. Lowering then treats
them like any other extern. The `Option` result comes from the declared type
(`=> Int | None`), not from the name. Reading `__` names stays reserved for the
library's own private names, with one rule shared by the REPL and the web.
**Risk** medium. **Effort** M.

### A8. Smaller architecture notes
- `graph-compiler::graph` is "the graph Rust runs" (slots, guards, levels). It is the
  planning layer of codegen, and only codegen and `cargo graph dot` use it. It belongs in
  `graph-codegen` or in a `plan` module named as such. Today
  `graph_compiler::graph::plan` reads as part of the evaluator.
- `graph-syntax::tokens()` checks `proc_macro::is_available()` to decide whether to space
  out `f"`. Make that behaviour a parameter, so the CLI, REPL and macro paths test the same
  code.
- A 256 MB stack thread is made in three places: the web worker (`lib.rs:290`), `pretty.rs`
  and probably the REPL. `stacker` is already a dependency of the compiler. Use it inside
  the evaluator so callers need not know.

---

## 4. Plan: three rounds

The order is by value divided by risk. Each round ends with `cargo test --workspace`, the
`targets_compare` ceilings unchanged, and (from round 1) `cargo clippy` clean of errors.

### Round 1: correctness, hygiene, examples (low risk, mostly S)
1. **A4 step 1**: clear the per-compile thread-locals on exit, and keep no proc-macro
   handle in `ITEMS`. This fixes the rustc ICE. Delete the `rustc-ice-*.txt` files and
   add them to `.gitignore`. (S)
2. **E1, E2**: rewrite `examples/lints.graph` as "what is refused", with error codes.
   Add `export report;`. Make `dot` follow exports. (S)
3. **E3**: one units library. Split `pace` out of the library, have the sensor include
   it, and drop the dead `_ => NotMine` arms, which are proven dead by the identical
   expansion. Make `blocks_are_in` check both ways for the library. (M)
4. **E7**: the stale `extern` comments and `DESIGN.md` lines, and the htmx-demo export
   indentation. (S)
5. **E6**: `bench` and `pretty` print their usage; `pretty` becomes `cargo graph expand --pretty`. (S)
6. **P7**: tidy the root. Delete the handoff note. Move `Design.md`, the log, the analysis
   and the review documents into `docs/`. (S)
7. **P10**: fix the clippy `never_loop` error, the dead `_unused`, and the unused test
   `check`. Use `graph-html` through the workspace dependencies. (S)
8. **E9**: add the examples test (lint every `.graph` example, check its annotations, run
   the three Rust examples against `.out` files). (M)

### Round 2: structure (medium risk, mechanical moves)
1. **E5**: `examples/tour/01-09`, moved out of `graph-web/src/examples.rs`, which then
   includes them. Add `examples/hello.rs`. Rewrite the README's Examples section as the
   tour. (M)
2. **E4**: one `html.graph` (with `Close.kind`, `esc`, `render`) included by the page
   examples. (M)
3. **P2**: a `graph-repl` crate, so graph-web no longer depends on the CLI. (S-M)
4. **P1**: `library_anchors` moves to `graph`. graph-std becomes a leaf crate. The
   `#[path]` copies in the compiler and the targets go. (M)
5. **P4 + P3**: one `Source`/`Options` entry point. Rename the `book` modules by role,
   keeping aliases for one round. (M + M)
6. **P6**: evaluator tests move to `graph-compiler/tests/book/` as one binary by book
   section. History-named files fold into topic modules. The README test list is
   regenerated. (L)
7. **A6, part 1**: split graph-web `lib.rs`. Delete `/classic` and `page.html`. Rename
   `page2.html`. (M)
8. **A1, step 1**: cut `graph_pass` into named methods in place. Add unit tests for each
   token post-pass (A2, short term). (M)
9. **P9**: one keyword list and one library reader. (M)

### Round 3: architecture (higher risk, behind the byte-comparison of expansions)
1. **A3**: one `Error` with spans, from the evaluator to `compile_error!`, the CLI and the
   web. (M-L)
2. **A1, step 2**: `graph-codegen` split into modules; `Gen` state grouped by phase. (L)
3. **A5 + A2**: facts and liveness move into `plan`. Codegen stops calling the prover and
   stops pruning tokens; `tidy` is left with layout only. (L)
4. **A4 step 2**: a `Session` in place of the thread-locals; no `Box::leak`. (L)
5. **P8**: a `regex` feature on graph-runtime, then DFAs emitted when compiling, and a
   `no_std` core for graph-runtime. (M, then L)
6. **A7**: the library's Rust items as ordinary `extern` lines, with no `__text_` prefix
   rule. (M)
7. **P5**: shrink the compiler's public surface to what P4 exposes, and delete what the
   warnings then show is dead. (M)
8. **A6, part 2**: the page script as JS modules, with a headless smoke test; consider a
   warm worker pool. (M)

### How to check that nothing changed (all rounds)
- Before each round, save `cargo graph expand` output for every example and every
  `graph!` block in the tests. A script over `cargo-graph expand` and the `units()`
  finder in `main.rs` can produce it.
- After the round, compare byte for byte. Any difference must be intended and explained in
  the commit.
- This is the guard for A1, A2 and A5.
