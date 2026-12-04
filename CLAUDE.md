# newlang: rules for working in this repository

The book (`book/src/`, an mdBook; `Language.md` only points to it) decides what the language
means. Read the pages you touch before changing anything.

## Absolutely minimal magic

- Everything boils down to sets. There is no "not known yet", "unknown" or "pending" value: a
  value not narrowed to one member is the set it is in, and the evaluator keeps all it
  knows about that set (`f"{points} points"` is the texts ending in " points", never all of
  `Str`; a span keeps its bounds). Do not describe, implement or test anything as "not known".
- No field is magic. Every field of the library is written in the language itself
  (`prelude.graph`, `html.graph`, …). There are no compiler-provided fields, with **one
  exception (designer, 2026-12-03, "for now", question 159):** `fields`, a struct's fields seen
  as entries. Seeing a struct's field names is the one thing the language cannot write.
  `for [name, value] in s.fields` walks a struct's fields, `s.fields[k]` reads one by a worked-out
  name, and `fields[k: S]: T` in braces is a rule over field names. `for … in s` and `s[k]` read
  the entries a value writes with `self[…]`, never its fields.
  **A second exception (designer, 2026-12-04, question 136 A):** `#here`, the one compile-time
  value (`#here.path`, `#here.line`, `#here.file`): facts about where it is written. `#Name: S`
  marks a kind and is short for `Name: { tag: #here.path }: S`; `#` is never part of a name.
- Number types are patterns written in the prelude (`Int: Rational & % 1 == 0;`), not
  structs with a `value` field.
- Anything else the compiler would "just know" (text splitting and joining, `format`,
  `same`, `get`, list fields, …) is either written in the language or is an open question
  for the designer, never added quietly.
- The evaluator must not answer a library field natively as a shortcut, even when the
  answer is the same. If the written definition is too slow, fix the evaluator's cost, not
  the definition's meaning. **One exception (designer, 2026-11-28):** the evaluator may use a
  Rust primitive type and its operations (`f32`, `f64`, `i8`…`i128`, `u8`…`u128`, `bool`)
  for a value whose set is exactly that type's set and whose written operations give exactly
  what the primitive gives (IEEE `F64` arithmetic as `f64`, `Int32` arithmetic as checked
  `i32`). The written definition stays the meaning; agreement tests check the two match.
- Generated Rust may use the idiomatic Rust equivalent (`str::split`, `format!`, a `Vec`)
  where it does exactly what the written definition says; tests must check the two agree.
- No special-case rules: fix the core definition instead of adding an exception.
- No rule of the core may depend on how a name is spelt (capitals, prefixes, suffixes, "a
  prelude name"). Rules over name patterns are for users to write (`for k in r"…"`).
- There is no special module rule. A rule is a statement a struct makes about the structs
  it holds, at any depth: they are already refined to have those properties. `graphlang.graph`
  (prelude, `main.graph`, postlude) is a struct like any other, so its statements about what
  it holds are how the prelude gives every value the fields it should have. The
  compiler never finds a rule by its name.
- A field is named for what it holds. Never `of` (designer, 2026-12-03: "FUCK THE WORD 'of' - it
  never ever ever explains what it means"), nor any other word that only says "the thing this is
  about": `Changed: { of: hot }` is `{ watched: hot }`, `neg[{ of: x }]` is `neg[{ value: … }]`'s
  proper name, and so on.
- A set's name completes "x is …" (`Range`, `Checked`, `Keyed`; not `Check`, `Memoize`): the
  book's Style page, "Names of sets".
- No `(name: { … }).value`. A computation is a member read (`text.split[by]`, `xs.product`) or a
  rule (`name[pattern]: value`), never a struct narrowed and read through `.value` (question 139,
  designer 2026-12-01; "no .value"). The library still has about 1,300 old uses, being migrated;
  never write a new one, and never copy that style from the library.
- No silent absence. A value that may be `None` (a missing key, `xs[i]`, an optional field) must
  be matched, or given a default with `or`, before anything reads into it: `user.address.city`
  does not build while `address` may be `None`. A field of `None` is never `None` passed along
  (designer, 2026-12-02: "it would be stupid if we build the language with None there silently
  passing a failure and being even less safe than rust"; OPEN_QUESTIONS 147, reversing 54's
  optional chaining).
- Never describe the language with the words "function" or "call": a computation is a
  field that is worked out. Prefer giving a value the right type class and reading a field
  of it (`text.chars`, `a.add`, `s.len`) over narrowing a separate struct with givens just to
  get one field out (`(split: { text, at }).parts`); keep the narrowed struct for work with no
  natural owner. (`&` and `->` are being removed: `:` is the only narrowing operator.)

## Inputs from Rust

Do as much as possible in the language, including handling improper input. An exported struct
takes wide Rust-friendly inputs (`Int32`, `Str`, a plain enum) and decides in the language what
an out-of-range or malformed value means (a tag, an error message as data, a clamped value),
rather than exporting a narrow set that makes Rust's door refuse the value. Narrow input sets
(door checks) are for when refusing at the door is really what the program wants.

## Where the compiler is going

The program a user writes is (almost) the compiler's tree. The goal is for the language to
optimize it down to hardly anything, with passes written in the language itself
(`graphlang.graph`: the prelude, the program as `main.graph`, the postlude), working out
everything known while compiling and leaving only what depends on inputs and events, then
to emit code from what is left. A later goal is self-hosting: the language parsed by a parser
written in the language, producing the program as data the passes read. Until then the parser
stays Rust, checked against the prelude's operator tables (decided 2026-11-25).

**Rust is the primary target, by far, and must be supported very well.** JavaScript is a
reasonable second emitter (the browser side of a page). Other languages are a long way off:
do not design for them now. Never make the Rust worse for another target's sake; keep a
lowering general only where that costs the Rust nothing.

## Generated Rust

Pay for what you use, and what you pay for is as good as a Rust programmer would write
it: `const` wherever a value is known, `dyn`, enums and maps only where they make sense.
Each codegen target in `crates/graph-codegen/tests/targets/` is hand-written first; the
generator is changed to match it.

Never shape the language around Rust's (or any target's) reserved words. A program writes
`type: "checkbox"`; the generator maps a name that is a keyword of its target (`r#type`, or a
rename it owns). No `type_`-style workarounds in programs or libraries (designer, 2026-12-01).

## Design questions

The work in order is ROADMAP.md; the working designs are DESIGN_EVENTS.md (events),
DESIGN_TYPES.md (types and programs as data) and DESIGN_OPTIMIZER.md (passes).

Open questions go in `OPEN_QUESTIONS.md`, each explained for a reader with no context:
what it is, examples, what other languages do, options and their consequences, and a
recommendation. Settle them before building. Remove a question from the open list once it
is decided.

## Resource limits (the designer's desktop shares this machine)

Run every cargo build, test and program capped, one at a time:

```
flock /home/alex/.claude/jobs/8d19ff31/tmp/cargo.lock \
  systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 \
  timeout 2400 nice -n 19 env GRAPH_MAX_MEMORY_MB=2500 cargo … -j 4
# fast tier: -- --test-threads=8 · slow tier: -- --test-threads=2 --ignored slow::
```

That includes every program a build makes, run directly (`target/debug/examples/pretty`,
`target/debug/cargo-graph`, a test binary): wrap it in the same `systemd-run --user --scope -q
-p MemoryMax=3G -p MemorySwapMax=0 timeout …`. On 2026-11-28 an example run without it grew to
17 GB and the kernel's OOM killer took down the designer's session. The workspace's binaries
also stop themselves past `GRAPH_MAX_MEMORY_MB` (`graph_compiler::guard`), but that is the last
line, not the cap.

Never `pkill -f cargo` (it kills your own shell); stop processes by PID.

When your work in a worktree is finished and committed, delete that worktree's `target/`
folder: build caches fill the disk (it filled completely once).
