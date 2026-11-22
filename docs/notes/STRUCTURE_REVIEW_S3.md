# Structure review S3: after rounds 1 and 2, and the plan for round 3

This is a review with fresh eyes of the working tree after the two structure rounds that
`STRUCTURE_REVIEW_S1.md` planned. The last two entries of `IMPLEMENTATION_LOG.md` say what
those rounds did. Nothing was changed except this file. The book (`Language.md`) decides
what the language means, and nothing here proposes changing that. Where the book's own
prose or Rust snippets have drifted, this report says so for the designer to decide.

How the evidence was gathered (low-resource rules: `nice -n 19`, `-j 2`, one crate at a
time):
- I read the code, `Cargo.toml`s, READMEs and the book (§1, §12, §13, §16, plus the
  sections the tour cites).
- `cargo test -p cargo-graph --test examples` passes: 3 tests. They are the tour, every
  `.graph` example, and `report.graph`.
- `cargo check -p graph-std --no-default-features [--features alloc]` fails. See 2.4.
- I ran the existing `target/debug/cargo-graph` binary on the examples and on scratch
  programs, for `lint`, `expand` and `repl`. Its sources are not newer than the binary.

Each finding gives its **evidence**, a **proposal**, its **risk** and its **effort**
(S = under an hour, M = half a day, L = a day or more). Section 5 is the ranked plan.

---

## 1. Did rounds 1 and 2 land cleanly?

Most of it did. The crash fix, the units library, the tour, `graph-repl`, the cycle
removal (graph-std depends on nothing of ours), the graph-web split and the test regroup
are all in place and coherent. What is left over:

### 1.1 The compatibility wrappers stayed, so there are still two ways in
**Evidence.**
- `graph_compiler::book::compile_book` (`book/mod.rs:118`) has about 23 real uses. The
  "38" counts comments too. Most of them sit in five helper modules:
  - `tests/sections/support.rs` (5);
  - `src/book/tests.rs` (4);
  - `tests/errors_and_left.rs` (4);
  - `s13_left.rs` (3);
  - `html_graph.rs` (2).
- `graph_codegen::book_expand` (`book.rs:1974`) has 13 real uses. They are the macro, plus
  one local `expand(src)` helper in each of `features.rs`, `library.rs`, `units.rs`,
  `fstrings.rs`, `worked_examples_rust.rs`, `book_examples.rs`, `target_rules.rs`,
  `book_rust.rs`, `sensor.rs`, `door_checks.rs` and `rust_behaviour.rs`.
- `book/mod.rs:1-9` still says "Test interface (fixed; tests in
  `crates/graph/tests/book_*.rs` rely on it)". Those files no longer exist.

**Proposal.** Yes, move the call sites now. It is mechanical, and no test reads anything
but the result:
- `compile_book(src)` becomes `Source::text(src).evaluate()`.
- `book_expand(ts, dir)` becomes `expand(Source::tokens(ts).relative_to(dir), Tooling::With)`.
  Keep `Tooling::With`, so the expansions stay byte-identical.

The macro itself should also call `expand`. Then delete both wrappers and the stale header.
**Risk** none. **Effort** S.

### 1.2 `with_externs()` is a flag every real front end sets
**Evidence.** Every caller that is not a test sets it:
- `repl.rs:209`;
- `notebook.rs:229`;
- `worker.rs:48`;
- `definition.rs:137`;
- `include.rs` (test).

Only `compile_book`, which means the tests, evaluates without it. `lower` always reads
`extern` and `export`. So whether a program's `extern` lines mean anything depends on which
front end reads it. That is the "flag that changes meaning" that S1 P4 wanted gone.

**Proposal.** `evaluate` always reads `extern` and `export` lines (§13: "Rust is the
edge… shows such names as waiting"). Drop the flag and the second path
(`compile_parsed` vs `compile_with_externs` in `source.rs:86-90`).
**Risk** low. A test program with an `extern` line that today fails as "not built"
would start to build. Run `tests/sections` and see. **Effort** S.

### 1.3 Leftovers from "one notation"
- `Compiled.book: Option<BookItems>` (`lib.rs:58`) is always `Some`. Five readers write
  `.book.map(…).unwrap_or_default()` or `if let Some(b)`:
  - `worker.rs:97`;
  - `values.rs:122`;
  - `repl.rs:554`;
  - `main.rs:297`;
  - `lib.rs:7059`, `7071`, `7187`, `7358`.

  Make it `items: Items`. (S)
- `Cx::new_book()` (`lib.rs:63`) is the only constructor; call it `Cx::new`. In
  `compile_program`, `let _ = manifest_dir;` (`lower.rs:268`) is dead. (S)
- `graph_codegen::expand` holds a `ProgramScope` (`book.rs:1985`), and `lower` holds another
  (`lower.rs:233`). The inner one clears everything when `lower` returns, so the outer one
  guards nothing. The scopes do not count nesting. This is harmless today: codegen reads
  none of that state. But it shows that the scope is the wrong tool (see 3.4). (S, or
  folded into 3.4)

### 1.4 `#[path]` sharing of the test support
**Evidence.** `crates/graph-compiler/tests/sections/support.rs` is compiled into seven
binaries:
- the `sections` binary itself;
- six binaries in `crates/graph/tests`, through `#[path = "../../graph-compiler/tests/sections/support.rs"] mod book_support;`:
  `book_examples`, `features`, `library`, `list_helpers`, `fstrings` and `book_rust`.

It needs `#![allow(dead_code)]`. `crates/graph/tests` is still 19 binaries; S1 P6 step 3
proposed about 5.

Separately, "join `units.graph` and `pace.graph` with the `include` line taken out" is
written **six times**:
- `support.rs:112`;
- `errors_and_left.rs:10`;
- `graph-repl/tests/repl.rs:7`;
- `graph-repl/tests/repl_view.rs:8`;
- `graph_web::join_included` (`lib.rs:88`);
- `cargo-graph/tests/examples.rs::with_includes`, a recursive textual splicer.

**Proposal.** Two steps.
1. The joins go away with 2.5 (`Files::Given`): each becomes
   `Source::text(pace).files(Files::Given(&[("../units/units.graph", UNITS)]))`.
2. Merge the 17 `graph!` binaries of `crates/graph/tests` into one,
   `tests/rust/main.rs`, with a `mod` per file. Then `support.rs` is `#[path]`-included
   once there and once in `sections`. Keep `examples.rs` and `many_expansions.rs` separate:
   each builds its own crate.

This also cuts 16 link steps from every test run, which matters on this machine.
A dev-only crate for the helpers would be cleaner than `#[path]`, but it is not worth a
new crate for about 120 lines.
**Risk** low. Test names gain a module prefix; check that the `#[ignore = "…"]` markers
survive. **Effort** S for the merge, given the `mod` lines.

### 1.5 Public surface
**Evidence.**
- `graph-compiler`:
  - `lib.rs` has `pub mod` for all seven modules, plus `pub use cx::*; pub use value::*;`;
  - `book/mod.rs` has 20 `pub mod`;
  - graph-codegen and cargo-graph `use graph_compiler::*`.
- What other crates actually name: `Source`, `book::{BookProgram, BookError, ProgramScope}`,
  `book::lower::{BookItems, StoreKind, StoredField, PlainTy, PlainVal, upper_camel}`,
  `book::library::{LIBRARY_SOURCE, NOTATION}`, `book::view::{TreeNode, InputShape, HtmlNode}`,
  `book::include::Files`, `book::definition`, `book::opfields::is_library_tag`,
  `facts::sized_iv`, `graph::plan`, `value::*` (`Rat`, `TextOp`, `ListOp`, `rat_to_f…`),
  and through the glob `Cx`, `Term`, `Desc`, `Compiled` and `Export`.
- No crate outside names `book::{eval, externs, forc, left, lists, maps, matching, ops,
  regex, residual, sets, show, strict, val}`.
- `graph-codegen` is already small: `expand`, `generate`, `Tooling`, `library_anchors`,
  `library_names`, `constant_steps` (two test uses), and `book_expand`. Its modules are
  private.
- `graph-runtime` exports `Hasher128`, `id_of`, `mix`, `TemplateMemo` and
  `DEFAULT_MEMO_CAPACITY` for generated code only.

**Proposal.**
- Make those 14 book modules `pub(crate)`, then delete what the compiler warns is dead.
  S1 already found four dead functions; expect more.
- Replace `pub use cx::*` with the named items codegen reads.
- In graph-runtime, put the items only generated code uses under `#[doc(hidden)] pub mod __private`
  only if the designer wants a smaller docs page. Generated code must name them, so they
  stay `pub`.

**Risk** low: the compiler finds every mistake. **Effort** S-M.

### 1.6 Docs and crate descriptions
- `Language.md:2252-2253` (§16) says the book's claims are checked "by the tests in
  `crates/graph/tests/book_*.rs`". Now they are `crates/graph-compiler/tests/sections/`.
  This is a wording fix for the designer.
- `graph-compiler/src/book/tests.rs:2` makes the same stale reference.
- `graph-web/src/vendor/cytoscape/README.md:12` and `vendor/elkjs/README.md:16` still name
  `page2.html`.
- §14 and §15 of the book show generated Rust such as `let __v: f64 = …` and
  `let mut __m: Map<…>`. `cargo graph expand` of the sensor no longer writes any
  `__v`, `__m` or `__p`: the "plain names" round renamed them. `book_examples.rs` checks only
  the book's language blocks, not its Rust snippets. Either refresh the snippets
  (designer's text) or mark them "abridged".
- These crates have no `description`: `graph`, `graph-syntax`, `graph-compiler`,
  `graph-codegen`, `graph-macros`, `graph-runtime` and `cargo-graph`. Use the README's
  Layout table, one line each.
- `graph-compiler/src/lib.rs:1` says "a program in the book's notation in (`book`)". It
  should name `Source`, which is now the way in.
- S1 P7 was only partly done:
  - `DESIGN_ANALYSIS.md` and `IMPLEMENTATION_LOG.md` are still at the root;
  - `docs/notes/REPL_CHANGES_HANDOFF.md` was kept, though S1 said to delete it;
  - the codegen review documents (`targets/REVIEW*.md`, `TARGETS_ROUND_A*.md`) and
  `graph-web/UX_ROUNDS.md` were not moved.

  Low value; do it only if a grep for links is clean.
- S1 E6 proposed `cargo graph expand --pretty`. It was not built: `--pretty` is read as a
  file name ("No such file or directory"). Either add the flag (the REPL already has
  `rust_of`), or drop the idea and keep `--example pretty`.

**Effort** S in all.

### 1.7 Cargo manifests and features
- Three dependencies bypass `[workspace.dependencies]`:
  - `htmx-demo`: `graph = { path = "../graph" }`, and `graph` is missing from
    `[workspace.dependencies]`;
  - `graph-compiler`: dev-dependency `graph-runtime = { path = … }`.
- `graph-compiler` depends on both `regex` (`book/regex.rs:32,42,132`: the `Regex` kept on
  a value, and `regex::escape`) and `regex-automata`. Both are needed today. Keep both, but
  `regex::escape` and syntax checking could use `regex-syntax`, which `regex-automata`
  already brings. Not worth doing on its own.
- `graph-compiler` takes `graph-std` with its default features (`std`). It needs only
  `text`, which is behind `alloc`: use `default-features = false, features = ["alloc"]`.
  This needs 2.4 first.
- `graph-runtime` has no features, so `regex` is always built (see 3.5).

### 1.8 Things round 2 listed but did not do
These are not regressions; they carry over into the plan:
- A2 short term: unit tests for the token post-passes `prune_lets`, `inline_scalar_lets`,
  `dedup_fns`, `narrow_super_glob`, `short_paths` and `home_items`. There is no
  `#[cfg(test)]` in `graph-codegen/src`.
- P9: the keyword lists. There are three: `RESERVED` (`parse.rs:41`), `WORDS`
  (`highlight.rs:13`) and `KW` (`page.html:227`, which misses `as fn any type if then else
  where impl static`). There are three library readers. There are three Rust keyword
  lists: `book.rs:29`, `lib.rs:7503` and `include.rs:275`.
- The `book` names (P3) were declined. That is reasonable. But the *types* the new API
  returns should get plain names when they are next touched anyway (3.1):
  `Error` (not `BookError`), `Program` and `Items`.

---

## 2. Items round 2 left

### 2.1 `page.graph` cannot include `html.graph`
**Evidence.** An included file's stores are written in a Rust module named after the
file:
- `lower.rs:727 in_module` sets `StoreDef.module`;
- `graph-codegen/src/lib.rs:7316-7349` emits
  `pub mod html { #[allow(unused_imports)] use super::*; … } #[allow(unused_imports)] pub use html::{…};`.

The struct modules go through `narrow_super_glob` (`lib.rs:7731`), which turns
`use super::*;` into `use super::{Event};` or nothing. That pass recognises a module by its
first six tokens being exactly `use super::*;`, and the include module starts with
`#[allow(…)]`, so it is never narrowed. So the include module is the one place where the
expansion still writes a glob import and an `allow`. A person would not write that, and the
page's hand-written target rules it out.

Meanwhile §16 lists "Two Rust items of one name… would need a Rust module for the
included file; the two are not kept apart yet". So the module exists *always*, but is
*needed* only when an included name and a name of the including program would make Rust
items of the same name.

**Proposal (no special case: the module follows from what Rust needs).**
1. Write an included file's items at the expansion's top level, like the program's own,
   **unless** one of the Rust names they make is also made by the including program or by
   another included file. Only then write the file's module. This is the §16 case, and
   building it removes that bullet from §16 (the designer's text).
2. Where a module is written, emit it like a struct module: `use super::{…}` by name, no
   `#[allow]`, and `pub use html::{…}` only for the names something outside reads.
   Concretely, emit `use super::*;` first and the attribute after it, or teach
   `narrow_super_glob` to skip attributes. Then the one existing pass covers it.
3. Then `reactive_page/page.graph` includes `html.graph`. The book's §15 blocks are then
   split over two files, and `blocks_are_in` already accepts several files (E4).
   `book_examples.rs`'s statement-for-statement copy check goes away.

**Verify.**
- The snapshot of `reactive_page/page.graph` must be byte-identical: the same items, at the
  top level.
- `plain_page.graph` changes (no module), and that change is intended.
- `targets_compare` page ratio unchanged.
- Add one test where an included struct Rust runs is hidden by the includer, which makes the
  module appear.

**Risk** low-medium: go-to-definition paths (`nav.rs`) follow `StoreInfo.module`, so
run `book_rust.rs::library_names_land…` and `module_paths.rs`. **Effort** M.

### 2.2 The Values view's "definition" rule
**Evidence.** `graph-web/src/values.rs:117-120`:

```rust
let a_definition = |n: &str| src.contains(&format!("({n} & "));
```

It is a text search over the whole source, comments and strings included. It misses
`(esc&{…})`, `( esc & …)` and `x: esc & {…}; x.html`. A comment like
`// (page & {…})` hides `page`'s inputs. The same function (`values.rs:160-167`) also
decides "values of the program" by **the first letter being lower case**. The book gives
case no meaning.

`repl.rs:1152` and `values.rs:414` drop names that start with `__`. `library.graph` has no
such names, and the `__text_` items are Rust functions, not definitions. So the only names
these filters ever drop are a user's own.

**Is it a special-case rule?** Yes. There are two problems:
- It claims a semantic distinction the book denies. §1: "a type and a value are the same
  kind of thing".
- It decides it by spelling.

By §12's own definition ("inputs are the fields that nothing decides and that something
needs"), asking for `esc`'s value needs `esc.of`, so `esc` *has* an input. Hiding it is
a UI choice, and should be labelled as one.

**Principled version.**
1. Do not hide: **fold**. Every struct with given fields offers its inputs, as §12 says.
   A struct that the program itself gives fields to with `&` somewhere is shown folded:
   "esc: given its fields where it is used (line 12, line 30)". The visitor can open it
   and give inputs as for any other struct. No language claim is made.
2. Find "gives fields to with `&`" in the **syntax tree**, not in the text: an `&` whose
   one side is a name and whose other side is a struct literal. The evaluator already notes
   every use at its place when asked (`Ev::uses`, `definition.rs`). Add the operand
   position to that record, or walk the `ast` directly, which is enough.
3. Drop the lower-case test. "A value of the program that is still a set is an input"
   is already decided by `t.kind == "set"` on the next line. Drop both `__` filters.

**Risk** low. Only the web page's layout changes; `graph-web/tests` checks inputs.
**Effort** S.

### 2.3 Tour step 9 uses a running average because `wrap` is not built
**Evidence.** I checked this with `cargo graph expand` and `repl` on scratch files. The
book's §12 `counter` with `%` in place of `wrap` **builds today and runs in the REPL**:

```
counter: {
    clicks: [Int32 for _ in Finite],     // what happened since the last settle
    count:  Int32 & >= 0 & < 100,
    next:   { count: (^count + clicks.len) % 100 },
    big:    count > 50,
};
export counter;
```

The REPL answers `(counter & { clicks: [5, 6], count: 99 }).next.count => 1` and
`(counter & { clicks: [], count: 60 }).big => true`. The expansion is a
`Counter` with `set_clicks` and a kept `count`.

Writing it without the `^` (`count + clicks.len`) gives
`E-NEVER … the field count has no value`. That is correct by §12 ("inside the braces of
`next`, `count` means `next.count`"), but it is exactly the trap a newcomer falls into.
That is a reason for the tour to show it.

**Proposal.** Replace `smooth` with this `counter`. Its comment says:
- "`%` keeps it in its set; the book uses `wrap`, not built yet (section 16)";
- "inside `next`'s braces, `count` is the new one, `^count` the kept one (section 3)".

Keep `scale`. **Risk** none. **Effort** S.

### 2.4 `graph-std` does not build without `std`
**Evidence.** `cargo check -p graph-std --no-default-features --features alloc`, and also
with no features at all, fails with
`error[E0599]: no method named trunc found for type f64` at `exact.rs:20`. `exact` is not
feature-gated (`lib.rs:31`), and `f64::trunc` lives in `std`.

**Proposal.** The whole part of an `f64` within ±2^127 is exactly `f as i128`, which
truncates toward zero, and that value converts back exactly. So write:

```rust
let ti = f as i128;
let t = ti as f64;
```

This keeps the comparison exact with no `std` and no `libm`. Add both `cargo check`
lines to the round's checklist. Then graph-compiler can take graph-std with
`default-features = false, features = ["alloc"]` (1.7).

Separately: generated code calls `f64::floor` and the like through `library_rust_fn`
(`externs.rs:340`). A `no_std` user crate needs `libm` or `core` equivalents there. Note
that for 3.5. **Risk** none. **Effort** S.

### 2.5 (new) `include` means one thing in `graph!` and another in the REPLs and the tests
**Evidence.** Where files are not read (the web REPL, and the tests that read no files),
included files are **spliced in as text** (1.4's six copies). The web's Examples menu goes
further:
- it guesses which library statements a program needs, by matching words
  (`examples.rs:123 needed`);
- it lists what it "dropped": the `include` line, and the sensor's
  `export … = graph_std::PoolVec<…>` lines.

But §12 says an included file "is a scope of its own: its names are looked for in itself…
never in the file that includes it". Spliced text puts the library's names in the
program's scope. So a statement about `Quantity` *narrows* it in the web REPL and *hides* it
in `graph!`. The same files mean different things. The sensor's `export … = path` lines
are dropped, although §13 says such names show as waiting.

**Proposal.** Add `Files::Given(&'static [(&'static str, &'static str)])` to
`book::include::Files`: a fixed set of (path, text) that `include` resolves against, and
nothing else. No host file can be named, so the sandbox's safety argument stays.
- The web worker uses the bundled examples (`units.graph`, `html.graph`) as its given files.
- The tests use the given files.
- `join_included`, `with_includes`, `needed`, the six joins and the "dropped" texts are
  deleted.
- With 1.2, the `export … = path` lines load too.

**Risk** low-medium. The web's Examples then type `include "…";` as a line, so check the
notebook's `:undo` and the definition peek on an included name (`definition.rs` already
knows `File::Included`). **Effort** M.

---

## 3. Round 3 (architecture), re-ranked with what is there now

### 3.1 Errors with real spans (A3): rank 1
**Evidence.** The evaluator already **has** the span and throws it away:
`eval.rs:22 err(code, span, msg)` stores `line: line_of(span)`. There are only 15
`BookError { … }` literals; everything else goes through `err`.
- `lower.rs:187 book_diag` maps the codes back to `&'static str` through a list of eight.
  Every other code becomes `E-BOOK`. These codes are real evaluator codes that reach
  `graph!` as `E-BOOK`: `E-NOT-KNOWN` (7 sites), `E-NOT-LIST`, `E-NOT-TEXT`,
  `E-NOT-PAIR`, `E-LITERAL`, `E-UNBOUNDED`, `E-RESERVED`, `E-FORMAT`, `E-REGEX`,
  `E-INCLUDE`, `E-PATTERN` and `E-UNORDERED`.
- The span becomes `Span::call_site()`, so inside `graph!` every evaluator error underlines
  the whole macro.
- `cargo graph lint` still prints `file:1:1: … (line 8 of the program)` for all three
  `examples/refused` files, and `cargo-graph/tests/examples.rs` asserts that exact text.
- `NameDef` keeps `line: usize` rather than a span (`eval.rs`), and so do the E-NEVER
  sites in `mod.rs:176,185`.
- There are two error types for one thing: `BookError { code: String, message, line }` and
  `Diag { code: &'static str, msg, span }`.

**Design.**

```rust
// graph-compiler/src/error.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code { Never, NoField, Name, Syntax, Unsupported, Depth, Match, Export,
                NotKnown, NotList, NotText, NotPair, Literal, Unbounded, Reserved,
                Format, Regex, Include, Pattern, Unordered, PortType, Internal }
impl Code { pub fn as_str(self) -> &'static str { /* "E-NEVER", … */ } }

pub struct Error {
    pub code: Code,
    pub message: String,
    /// Where: a statement or expression of the program, or of an included file.
    pub at: Place,
}
pub struct Place { pub span: Span, pub file: Option<Rc<str>> /* None: the program */ }
impl Error { pub fn line(&self) -> usize; pub fn column(&self) -> usize; }
```

- `err()` keeps `span`. `NameDef.line` becomes `NameDef.span`. `Diag` becomes this
  `Error`, so the `Stop::Diag` wrapper takes it. `book_diag` is deleted.
- `BookError` becomes `Error`, with `Display` unchanged, so message-matching tests keep
  passing.
- `W-PATTERN-CONSTANT` (`matching.rs:63`) is the only warning. It becomes a `Warning` with
  the same `Place`.
- `graph!` emits `compile_error!` at `at.span` when `file` is `None`.
- For an included file, the error points at the program's `include` line, and the message
  names `file:line:col`. That line is a real span of the invocation, while text parsed
  inside a proc macro has only call-site spans. **Check this first:** a test crate in the
  style of `many_expansions` where an included file has an error, run through rustc, to
  see what `proc_macro2` gives for spans of text parsed inside the macro.
- The CLI prints `file:line:col: error E-…: message`, from `at`, with no
  "(line N of the program)". The REPL and the web use `line()` and `column()`.

**Verify.**
- Snapshots (`structS2/scripts/cmp.sh`): every expansion that builds must be
  byte-identical.
- Only the error outputs change: `examples/refused/*`, and anything ending in `exit 1`.
  Read that diff by eye.
- Update `examples.rs` to assert `file:{line}:` instead of `(line N of the program)`.
- Add a `trybuild`-free check: `many_expansions.rs` already builds a crate whose `graph!` is
  refused. Assert that rustc's output points at the statement's line.

**Risk** medium: many tests match message text. Keep `Display` the same, and move only the
position. **Effort** M. It is the most visible improvement for a user, and it unblocks
nothing else, but it is self-contained.

### 3.2 Splitting `graph-codegen/src/lib.rs` (A1 step 2), then cutting `graph_pass`: rank 2
**Evidence.**
- `lib.rs` is 8,683 lines. `graph_pass` (`lib.rs:2369`) is still about 2,280 lines.
- `Gen` (`lib.rs:57`) has 64 fields: `cx`, `helpers`, `same_fns`, `id_fns`, `tpl_done`,
  `clauses`, `gets`, `guards_seen`, `clause_lets`, `emitted`, `span`, `src`, `uid`,
  `stores`, `alt_bind`, `port_fields`, `nonzero`, `tpl_given`, `tables`, `tpl_idents`,
  `slot_names`, `slot_opt`, `local_reads`, `local_memo`, `plain_tpls`, `const_tpls`,
  `owned_locals`, `moved_locals`, `fixed_cond`, `subst`, `ref_slots`, `hash_maps`,
  `into_tpls`, `out_formats`, `false_terms`, `cleared_maps`, `known_lists`, `ref_tpls`,
  `tpl_slot_opt`, `store_fns`, `store_terms`, `in_const`, `asserts`, `aliases`,
  `refusals`, `named_consts`, `tpl_locals`, `mod_taken`, `refusal_when`, `pre`,
  `moved_ports`, `walked_ports` and `text_capacity`.
- `graph_pass` is a pipeline in one body. Its locals show the phases:
  1. names: `taken` and `fresh`;
  2. strategy: `eager`, `grouped`, `calls_rust`, `use_groups`, `const_ok`;
  3. placement: `fixed`, `host_of`, `readers`, `eff_reads`, `dead`;
  4. groups: `group_sets`, `group_flags`, `reduced`, `reduced_one`, `direct_ports`;
  5. emitted parts: `fields`, `inits`, `methods`, `snapshot`, `finish`, `node_fns`,
     `fn_parts`.

  The decisions (phases 1 to 4) are made between emissions, which is why round 2 could not
  cut more.
- Everything from line 6990 on (`generate`, `home_items`, `narrow_super_glob`,
  `short_paths`, `inline_scalar_lets`, `prune_lets`, `dedup_fns`: about 1,700 lines) is
  post-processing of tokens. It uses no `Gen` state.

**Design, in four commits, each byte-identical.**
1. **Move without changing** (no logic touched; `pub(crate)` where needed):
   - `post.rs`: lines 7400-8683, the token passes. Add their unit tests here; this is the
     unfinished A2 short-term item.
   - `expr.rs`: `expr`, `prim`, `guard_expr` and the checked operations.
   - `text.rs`: format, `static_text`, `refold_format` and `excludes`.
   - `maps.rs`: `choose_hash_maps` and the lookups.
   - `analysis.rs`: `can_trap`, `known_cond`, `int_range`, `eval_known`, `reads_once`,
     `is_cheap`, `tests_nonzero`. Rename `book.rs` to `stores.rs`.
2. **Group `Gen`'s fields by owner**, each a plain struct with `Default`:
   - `Names { slot_names, tpl_idents, mod_taken, aliases, named_consts, uid }`;
   - `Templates { tpl_done, tpl_given, tpl_locals, tpl_slot_opt, plain_tpls, const_tpls,
     into_tpls, ref_tpls, same_fns, id_fns }`;
   - `Locals { local_reads, local_memo, owned_locals, moved_locals, moved_ports,
     walked_ports, subst }`;
   - `Refusals { refusals, refusal_when, false_terms, fixed_cond, asserts }`;
   - `Maps { hash_maps, cleared_maps, known_lists, tables, gets }`;
   - `Texts { out_formats, text_capacity }`;
   - `Out { helpers, emitted, clauses, clause_lets, guards_seen }`.

   `Gen` keeps `cx`, `stores`, `span`, `src`, `in_const`, `pre` and these seven. The
   `COPY_STORES` thread-local (`lib.rs:8489`) becomes `Gen.copy_stores` (see 3.4).
   This is a mechanical rename `self.x` → `self.templates.x`, and the borrow checker then
   shows which methods touch two groups.
3. **Decide, then write.** Cut `graph_pass` into
   - `fn layout(&mut self, ge, &Plan) -> Layout` (phases 1 to 4 into one struct:
     `Layout { names, strategy: Strategy { eager, grouped, use_groups, const_ok, calls_rust },
     fixed, host_of, dead, groups: Groups { sets, flags, reduced, reduced_one } }`);
   - `fn write(&mut self, ge, &Layout) -> StructParts` (phase 5).

   Where a decision today reads something emitted earlier, that is the place to stop and
   note it, not to force it.
4. **Finish what is left of `graph_pass`**: setters, `settle`, `new`, the change flags, each
   a method on `StructParts`.

**Verify.** `cmp.sh` after every commit, which must be byte-identical with no "positions
only" either. Also `targets_compare` and `graph-codegen --test targets`.
**Risk** medium for steps 3 and 4, since the diff is big; none for steps 1 and 2.
**Effort** M (steps 1 and 2) + M-L (steps 3 and 4). Under the resource limits each
codegen rebuild costs about a minute at `-j 2` (opt-level 2), so batch edits and compare
once per commit.

### 3.3 Facts and liveness out of codegen (A5 + A2 medium term): rank 5, mostly round 4
**Evidence.**
- `can_trap` and `known_cond` are pure walks over terms (`lib.rs:6851`, `6625`).
- `int_range` (9 uses) and `excludes` (5 uses, with a hidden depth limit of 32 at
  `lib.rs:5862`) are interval and character facts.
- `eval_known` is a second small evaluator of terms with a depth limit of 64
  (`lib.rs:6776`). Round 2 says hidden depth limits were replaced. These are left, but they
  only lose an optimisation, never change meaning.
- `prune_lets`, `inline_scalar_lets` and `dedup_fns` still rebuild facts from tokens.

**Design.**
- Round 3 does only the part that is byte-identical and cheap. Move `can_trap`,
  `known_cond` and `reads_input` into `graph_compiler::graph` as `Plan` annotations
  (`Plan.traps: bool`, `Plan.reads_input: BTreeSet<TermId>`), computed in `plan`. Codegen
  reads them.
- Round 4 moves `int_range` and `excludes` the same way, then liveness: emit `let`s only
  for terms in `plan.order` that something reads, and drop `prune_lets`. Each step is
  checked against the snapshots, and a step that changes output is a separate decision.
- `graph_compiler::graph` (the plan) then becomes the analysis layer. Do not move it into
  codegen (S1 A8): with these annotations it is where facts live.

**Risk** low for the round-3 part, medium to high later. **Effort** S now, L later.

### 3.4 A compile `Session` in place of the thread-locals (A4 step 2): rank 3
**Evidence.** There are six per-compile thread-locals:
- `externs.rs:36 ITEMS`;
- `val.rs:265 STRUCTS`;
- `left.rs:36 ORIGINS`;
- `strict.rs:67 MAYBE` and `CHECKING`;
- `definition.rs:26 RECORDING`;
- `graph-codegen lib.rs:8489 COPY_STORES`.

They have only about 25 `.with` access sites. `DFAS` (`regex.rs:63`) and `NAMES`
(`opfields.rs:29`) are pure caches of functions of their key, so they may stay.

`ProgramScope` clears the first three, and does not count nesting (1.3). A REPL program
keeps its `ITEMS` on the thread "for as long as its values are" (`mod.rs:83`). So two
`BookProgram`s alive on one thread share one `ITEMS`. The notebook, the assistant's
tools and the REPL tests all make several.

**Design.**
- `ITEMS`, `ORIGINS`, `MAYBE`, `CHECKING` and `RECORDING` become fields of `Ev`:
  - `ev.externs: HashMap<String, Item>`;
  - `ev.origins: Vec<(usize, usize, Rc<Statement>)>`;
  - `ev.strict: StrictState { maybe, checking }`;
  - `ev.recording: bool`, set by the `Source` builder before evaluation, not by a global
    flag.
- The free functions `fn_sets`, `origin_of` and `note_origin` become `Ev` methods. Their
  callers (lowering, `left`, `strict`) already hold `&Ev` or `&mut Ev`. Where one does
  not, that is the one place to pass it.
- `STRUCTS`, the list of weak refs that breaks memo cycles, becomes `ev.structs`. Where a
  `StructV` is made without `&Ev` (`val.rs`), pass a `&RefCell<Vec<Weak<StructV>>>`
  owned by `Ev`.
- `COPY_STORES` becomes `Gen.copy_stores`. `ProgramScope` is deleted.

**Verify.**
- Snapshots byte-identical.
- `many_expansions.rs` (the rustc crash test) still passes.
- A new test makes two `BookProgram`s with different `extern` lines on one thread and
  asks each about its own names. It fails today, which confirms the bug first.

**Risk** medium: the borrow shapes in `val.rs`. **Effort** M (not L: the sites are few).

### 3.5 `regex` as a feature, and `no_std` for graph-runtime (P8): rank 7
**Evidence.**
- `graph-runtime/Cargo.toml` has `regex = "1"` unconditionally. Its only use is
  `text::matches` (`lib.rs:681`), which generated code emits only for a regex tested as the
  program runs (`#rt::text::matches`, one site).
- `graph_runtime::text` also holds `split`, `chars` and `join`, while `graph_std::text`
  holds `parse_*` and `repr_*`. So there are two homes for the text steps run at run time.
- graph-runtime is `std` throughout: `Arc`, `HashMap`, `OnceLock`.

**Design.**
- `graph-runtime` gets `[features] default = ["regex"]`, with
  `regex = ["dep:regex"]` and `text::matches` under `#[cfg(feature = "regex")]`.
- `graph` re-exports the feature and keeps it on by default.
- Move `split`, `chars` and `join` into `graph_std::text` (under `alloc`), so that
  graph-runtime is only the `Graph` trait, the memo and the errors. Generated paths change,
  so the snapshots differ intentionally on exactly those lines.
- `no_std` for graph-runtime (`Mismatch`, `Trap`, `Graph` in core; `Vector`, `Map` and
  `TemplateMemo` behind `alloc`/`std`), and the compile-time regex DFAs, are round 4.

**Risk** low for the feature. **Effort** S (feature), M (moving the text steps), L (`no_std`
and DFAs).

### 3.6 The hidden `__text_` name-prefix rule (A7): rank 4
**Evidence.**
- `residual.rs:643` registers the library's text-to-number steps as Rust functions named
  `__text_int` and `__text_float`.
- `lower.rs:444-460` recognises them by `name.starts_with("__text_")`, and `__text_float`
  by its full name, to give them `Option<f64>` or `Option<i64>`.
- `lower.rs:2606` tests the prefix again.

The information "this Rust function returns an `Option` of a number" is known exactly where
the function is registered, and is then encoded in its name.

**Design.**
- `ExternFn` gets a field `edge: Option<Rc<Desc>>`: the Rust type it returns at the edge,
  when that differs from its set.
- `Ev::library_rust_fn` takes it. `residual.rs` passes `Some(Option<i64>)` or
  `Some(Option<f64>)`, built with the same `new_store` call `lower.rs` makes today.
- `lower.rs` reads `extern_fns[i].edge`. Both `starts_with` tests go away, and the names
  become the Rust paths (`graph_std::text::parse_int`).
- Drop the `__` name filters (2.2).

Writing these as `extern` lines in `library.graph` (S1's version) is nicer still. But it
needs `Int64 | NotANumber` to map to `Option<i64>` at the edge, and that is a rule the book
does not state (§12 says only `T | None`). So keep it in Rust unless the designer adds
that rule.

**Verify.** Snapshots: byte-identical, if the `Option` store is made in the same order.
**Risk** low. **Effort** S.

### 3.7 Smaller architecture items found now
- **Generated code names three crates.** The README says "a user crate depends on `graph`
  and `graph-runtime`", and generated code names `::graph_std` (9 sites) and
  `::graph_runtime`. The facade already re-exports `graph_std` and is where the library
  anchors are (`::graph::library`). If generated code wrote `::graph::__rt` and
  `::graph::graph_std`, a user would depend on `graph` alone, as a person writing it by
  hand would want. This changes every expansion and every target, so do it in round 4 with
  its own snapshot reset. (M)
- **Inconsistent paths in one expansion.** The counter's expansion writes
  `graph_std::VecList` (no leading `::`) next to `::graph_runtime::impl_graph!`. With
  `short_paths` this is either intended or a missed case; check when splitting `post.rs`.
- **Code a person would not write.** It also contains
  `const _: () = assert!(i128::MIN.wrapping_rem(-1) == 0);` and a `% 100` written as
  `(a as i128 + b as i128).wrapping_rem(100i128) as i32`. This is for the codegen
  quality rounds, not structure; noted only.
- **A warning the book does not have.** `W-PATTERN-CONSTANT` is the compiler's only
  warning; the book has no warnings (S1 E1). Either the book says when a bare name in an
  arm is worth a warning, or the warning goes. This is a question for the designer.

---

## 4. Examples once more

`cargo test -p cargo-graph --test examples`: 3 passed, in 0.86 s.

The tour reads well. Each file says what it shows and which section it follows, and ends
with checked answers. The answers agree with the book everywhere I checked:
- §2 exact numbers;
- §3 copying ("a field written in the same braces replaces the copied one");
- §5 "Arms over structs" (the `Circle`/`Square` text is the book's);
- §7's `for` forms, which are the book's own lines;
- §9;
- §10 field order.

The grading has three bumps, and three steps have small gaps.

**Order.**
1. **Steps 2 and 3 are swapped against the book and against each other.** Step 2
   (structs) uses `Int32`, `&` and "combines two structs" before step 3 explains `:` as
   narrowing, `&` and `|`. The book does §3 narrowing before §4 data. Put narrowing first:
   `02_narrowing`, `03_structs`.
2. **Step 5 holds three ideas.**
   - `match` (`sign`, `kind`).
   - Structs as sets of anything with a field (`HasArea`, `measure`, `m1`). That is not
     about `match` at all: move it to the structs step, where "a struct asks only for what
     it names" belongs.
   - Names that mention themselves (`fact`, `facts`). Move these to step 6, which then
     follows §8 exactly: "Sets, and names that mention themselves". Step 6 becomes
     `06_sets_and_self.graph`: `in`, regexes, `is`, `fact`, `facts`.
3. **Step 9**: the book's counter with `%` and `^count` (2.3), in place of `smooth`.

**Small edits.**
- `02_structs`: the answer `kitchen => { area: 12, h: 4, w: 3 }` shows the fields in an
  order other than the one written. Add one comment line: "a struct's fields have no order;
  they are shown alphabetically (section 10)".
- `04_lists_for`: `ranked: [[i, n] for [i, n] in names.sorted.enumerated]` rebuilds each
  pair unchanged, so it teaches nothing. Write
  `ranked: [[i + 1, n] for [i, n] in names.sorted.enumerated];` with
  `first => [1, "ann"]`. That shows the pattern taking a pair apart and building a new one.
- `07_operators`: say what `+` reads. "`a + b` is `(a.add & { left: a, right: b }).value`
  (section 9); `left: _, right: _` says the field takes any two values". Also say that
  `Vec2` is written twice on purpose: "a name may be said in pieces (section 3)".
- `01_hello`: the `.float` suffix in `0.3333333333333333.float` deserves half a line:
  "the REPL writes a float with `.float`, so that it reads back as the same value".
- A last step, `10_units.graph`, as the bridge to the case studies. It would hold
  `include "../../crates/graph/examples/units/units.graph";`, then `trip`, `time` and
  `trip / time` with answers `(trip / time).amount => 50` and
  `(trip / time).unit.short_name => "km/h"`. These are the §13 REPL lines. It works in the
  web REPL once 2.5 gives it the bundled files.

Update the README's tour table, and `graph-web/src/examples.rs`'s menu titles and ids,
together with these.

**Other examples.**
- `examples/refused/*`: good, one idea each. Their lint output still says `1:1` (3.1).
- `crates/graph-web/examples/plain_page.graph` ends with a question (`page.html`), so
  `cargo graph expand` refuses it with `E-SYNTAX … found the end` **at 1:1**. The examples
  test treats it as notebook cells, so the test passes. A reader who runs `expand` on it
  gets a confusing error at the wrong place. 3.1 fixes the place. Also say in its first
  comment that the last line is a question for the notebook.
- S1 E5's `crates/graph/examples/hello.rs` (the README's `scale`, run) was not added. The
  README's opening block is that program, so add it with a `.out` file. (S)

---

## 5. Round 3: the ranked plan, for one agent under the low-resource limits

The working rules for every step:
- Build only the crates touched (`nice -n 19 cargo … -j 2`, one test binary at a time).
- Run `structS2/scripts/cmp.sh <label>` after every step that touches the compiler or
  codegen.
- End the round with `cargo test` of each touched crate, the `cargo check` lines for
  graph-std, and `cargo clippy -p <crate>` for each touched crate.

The steps, in order:

1. **Clean-up of the moves** (1.1, 1.2, 1.3, 1.6 docs, 1.7 manifests, 2.4). The call sites
   move to `Source::…evaluate()` and `expand`, and the wrappers go. `with_externs` goes.
   `Compiled.items` is not an `Option`. `Cx::new`. The `trunc` fix. The workspace
   dependencies. The crate descriptions. The stale doc lines: §16's test path is for the
   designer to approve. Byte-identical. **S-M.**
2. **The tour** (2.3, 4): reorder, the counter, the small edits, `hello.rs`. Needs no
   rebuild of codegen; the examples test checks it. **S.**
3. **Errors with spans** (3.1): one `Error` with a `Code` enum and a `Place`. Byte-identical
   for programs that build; error output changes on purpose. Check what spans of included
   text look like inside rustc first. **M.**
4. **A compile `Session`** (3.4): the six per-compile thread-locals into `Ev` and `Gen`,
   `ProgramScope` deleted, a test with two programs on one thread. Byte-identical. **M.**
5. **The `__text_` rule** (3.6): `ExternFn.edge`, and the `__` filters dropped. Byte-identical.
   **S.**
6. **`include` with given files** (2.5) and **include modules only when names clash**
   (2.1). `page.graph` includes `html.graph`. The Values-view fold (2.2) goes with these,
   since all three touch the same web code. Intended snapshot changes: `plain_page.graph`
   only. **M + M + S.**
7. **Codegen split, steps 1 and 2** (3.2): the files moved, the token-pass unit tests
   added, `Gen`'s fields grouped. Byte-identical. **M.**
8. **`public` surface** (1.5): the 14 book modules `pub(crate)`, dead code deleted, and
   `pub use cx::*` named. Doing this after step 7 means codegen's imports are only fixed
   once. **S-M.**
9. **Stretch**, if time remains:
   - the `regex` feature (3.5, S);
   - merging `crates/graph/tests` into one binary (1.4, S);
   - `can_trap`, `known_cond` and `reads_input` as `Plan` annotations (3.3, S);
   - `graph_pass` decide-then-write (3.2 step 3, M-L).

**Left for round 4:**
- liveness and dedup on the plan (A2/A5);
- `int_range` and `excludes` into the plan;
- `no_std` graph-runtime and compile-time DFAs (P8);
- generated code naming only `::graph` (3.7);
- one keyword list and one library reader (P9);
- the page script as JS modules (A6 part 2);
- the `book` module names (P3), if ever.

**What tells the designer the round worked:**
- `cargo graph lint examples/refused/empty_value.graph` prints
  `examples/refused/empty_value.graph:8:1: error E-NEVER …`.
- A `graph!` error underlines the statement.
- The web REPL's units example is an `include` line.
- `page.graph` includes `html.graph`.
- The tour's last Rust step is the book's counter.
- `grep -rn 'thread_local' crates/graph-compiler/src` finds only the two caches.
- `graph-codegen/src/lib.rs` is under 5,000 lines.
- Every expansion is byte-identical except the ones listed as intended.
