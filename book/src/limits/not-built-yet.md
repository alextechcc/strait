# Not built yet

What is decided and not built yet.

What a program says Rust sees (`name.build.visible: true;`) and that needs one of these does
not build: the error names the field and why it has no Rust form yet ([Rust](../rust/README.md)).
What Rust does not see is left out of the Rust items.

- **The `App` of a program on events, on the new pieces** ([In Rust](../state/in-rust.md)):
  `graph!` and its hand-written targets (`crates/graph-codegen/tests/targets/events/`) are
  still written for the earlier pieces (`EventMapping`, `EventOnChange`, a `Start` handed in
  by `App::new()`, places counted two at a time); moving them to `EventHandler`, `send` and
  `Changed` is not done yet. Before that move, the generator wrote the `App` of the counter,
  the log, the doors, the filter, the form, the viewer, the HTTP endpoint, the timer, the
  alarm, the router and the tour's counter; not the page (it needs `html.graph`'s
  elements), handlers made while the program runs (the todo list's rows), and a list pattern
  on some members of an input (the sensor's `means`).
- **The design's Rust interface, and hosts declared as data** ([In Rust](../state/in-rust.md)):
  `In` typed by the path of what it is sent to, what is sent outside handed to an `Outputs`
  trait with one method per kind (no `Vec`), and a library's runtime declared as a `Host`
  (`browser: Host: { rust: …, things: …, events: …, commands: … }`) whose trait the
  generator implements. Being built separately.
- **The outside world in Rust, and a few of its edges** ([The outside
  world](../state/the-outside-world.md)): the generator writes the `App` of a program that reads
  a file's lines (`FileLines`), not yet one that folds a file's text (`FileText`), holds a file
  open (`OpenFile`) or watches a variable (`EnvWatch`). A text folded from `state` in an
  `f"…"` (`c: Chunk => f"{state.shown}{c.text}"`) does not build in a program's own handler
  (the hole is read without what the arm knows, that `state` is there); `FileText` keeps the
  whole text. A held value that comes back at the same place is the same value and does not
  ask again (key its id by what brings it back, `id[k]`). The optimizer does not yet drop a
  subscription whose events nothing reads.
- **Rates on the evaluator: `quiet`** ([Sending: `send`](../state/senders.md)): a handler
  with `quiet` written sends no `TickRequest` to the clock on the evaluator's runtime yet,
  so it never takes its step; `at_most` and `in_groups_of` run.
- **Watching only what can change, and forgetting a row that left** ([The
  page](../state/the-page.md)): `BrowserPage` watches every text, attribute and
  keyed list of what it shows with a `Changed`, where the compiler could say which of them can change at all; and
  the runtime keeps what each watch last saw even after the row it was in left, so a key used
  again meets its old row's memory.
- **Elements that come and go without a key** ([The
  page](../state/the-page.md)): a watch is known by its place among the page's parts, so an element that
  comes and goes among neighbours that have no key (a `match` that shows a `p` or a `ul`)
  shifts the parts after it, and the browser's page is no longer what the program shows. Until the
  compiler says where such parts are, give elements that come and go a `key`: what is inside
  their element is then followed as one part, by key (TodoMVC's `"empty"` and `"foot"`).
- **A program on events that is fast to run** ([In Rust](../state/in-rust.md)): the runtime
  the REPL, `cargo graph run` and the web demo use works the whole program out again for each
  event (only the statements that lead to an input, a topic or a handler are walked), so an
  event costs a few tenths of a second, more as the inputs grow. The generated `App` keeps
  only what it needs, updated in place.
- **One step ago, further back** ([Step by step](../state/machines.md)): a handler the runtime
  runs is, one step ago, as it was then (`state`); two or more steps back
  (`states[1]`) it is worked out again from its steps, so a value that reads the rest of
  the program sees the program as it is now there.
- **What is kept** ([Step by step](../state/machines.md)): the generated Rust keeps what the
  keep policy chooses (a count, the newest few, a flipped `bool`, a row dropped once it can no
  longer show); the runtime the REPL uses still keeps every event of an input.
- **Refusing a run that can never end when building** ([A run](../state/a-run.md)): a handler
  that answers itself for ever builds, and stops at the host's limit as the program runs.
- **Choices of values in Rust, the rest**: a list the program writes out and gives to Rust as
  one of some sets of lists (`match n { 0 => [], _ => xs }` with `xs: [Int32; _] | [Str; _]`);
  walking such a value with `for`; a choice of sets of lists made of parts
  (`[A, B; _] | [C; _]`), or of two sets whose members Rust keeps alike
  (`[Int32: > 0; _] | [Int32: < 0; _]`), which would have to keep which set beside the list;
  and a stored field of a struct's store that is a choice of values. Each has no Rust form
  and is refused. An output may mix a number or text with named structs, such as a parsed
  number or error records; it is an enum of the alternatives it can produce.
  A list made of several parts of
  any length (`[..[A; _], Str, ..[B; _]]`) given by Rust is a tuple of its members and a `Vec`
  for each repeat.
- **Lists that arrive while the program runs**: telling whether one is in a narrower list
  set member by member, parts and ranges whose ends arrive while the program runs, sorting
  or taking apart such a list inside a definition, a position counted from the end
  (`xs[-1]`) of a list made of parts (`[a, ..xs, b]` given by Rust), and a `for` with two
  `in` parts over one. Walking, summing, counting, sorting at the top of a definition,
  taking apart in a `match`, and a member at any position, known or not (`xs[i] or 0`,
  `values[i]` of an [`OrderedMap`](../library/values-by-key-in-order.md) whose pairs
  arrive), are built.
- **A list of elements as long as a list from Rust** (a `for` over a list from Rust whose
  members are elements or components, as a `body`), so the comment list of the [reactive page](../page/passing-it-down.md) writes each
  comment out where it is made and holds the finished text.
- **A part of a list that may be there or not, in a struct Rust runs**
  (`[..match shown { true => [x], false => [] }, y]` with `shown` given by Rust): the output
  has no Rust form. So in the HTML library an attribute that is a `Bool` given by Rust
  (`checked: done`), a component's part that is left out when empty (`card`'s `heading`) given
  by Rust, and a component's variant given by Rust (`color: match online { … }`) do not
  build for Rust; a text, a number or a class that arrives does. Known when compiling, or in
  the notebook, all of them build.
- **Each part of a page asking for its own commands, in Rust** ([Changing the page in
  place](../page/changing-the-page-in-place.md)): on the evaluator, `BrowserPage` watches each
  part of what it shows with a `Changed` and sends what each asks for. Rust that `graph!` generates
  gives an output's `html`, read back as its tree and compared with `graph_html::patch::diff`,
  which does not read `on_removed`; the compiler giving the commands itself is not wanted now
  (open question 66).
- **A plot of data given by Rust** ([The library](../library/README.md)): it is written with `zip`, below.
- **Doc examples run as tests.** A code block in a doc comment is shown, not run
  ([Doc comments](../getting-started/doc-comments.md)). Running each as a cell of a
  notebook that includes its file, so that an example that no longer builds is caught, is
  future work.
- **A store from another crate for a set of this program** (`Node.build.rust: "graph_html::Node";`):
  Rust's rules on implementing traits stand in the way (open question 39).
- **Two Rust items of one name**: a struct Rust runs that an included file defines and the
  program defines again (hiding it, [Where a name is looked for](../names/where-a-name-is-looked-for.md)) would need a Rust module for the included
  file; the two are not kept apart yet.
- **What is left of a name that `^` reached** ([Seeing what is left](../left/README.md)) is written with the name alone,
  which may then mean the nearer one.
- **Refusing, when building, a struct that combines with itself and may not end, when what
  it is given arrives while the program runs** ([Sets, and names that mention
  themselves](../sets-and-self/README.md)): such a struct, like `fact` given its `n` by Rust,
  builds, and an answer that needs itself is an `Err` as the program runs ([A table of
  answers](../rust/what-the-compiler-makes.md#how-a-definition-is-made-build)). When what it
  is given is known, the compiler works it out and does not build if it cannot finish; the
  evaluator does not yet see an ask come back to givens it is working on, and stops at its
  budget of steps (`E-TOO-BIG`) rather than saying the value needs itself.
- **A set built from itself by arithmetic** (`Pow2: 1 | Pow2 * 2`): the statement itself
  does not build, so asking whether a number is in it does not come up.
- **An input whose set compares it with another input** (the `Window` of
  [Conditions](../set-operations/conditions.md) with `from: Int32: <= to`), given by Rust: Rust's door tests each input against
  its own set, not against another input. Such a struct is refused; write the condition
  `from <= to: true` instead. An input `in` a list another input gives (`sel: in ids`,
  `i: in 0..n`, `selected: in [k for [k, _] in users]`) is built: it is a condition of the
  struct ([Values that may be missing](../library/values-that-may-be-missing.md#a-set-that-depends-on-an-input)). A value seen as a member of such a set anywhere
  but a field Rust gives (`x: (in ids) + 1`) is refused.
- **`enumerated`, `pairs` and `zip` of lists that arrive while the program runs**
  ([The library](../library/README.md)): each is written with a range as long as the list, and a range whose end
  arrives has no run-time step yet. Walking the positions has the same limit.
- **A quotient worked out as the program runs, rounded or compared with a constant**
  (`(a / b).round`, `a / b < 1 / 2` with `b` given by Rust); its `floor`, `ceil` and `float`
  are built.
- **A store of your own for a set of maps** (a walk after a name over a set of lists, `Rates[k for [k, v] in [[Str, F64]; _]]: v`).
- **Lists written on entries** (OPEN_QUESTIONS 159): a list is to be a record whose entries
  are at `0..len`, `List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest:
  self[1..] }`, with `[a, b]` short for `{ len: 2, self[0]: a, self[1]: b }`. Lists keep their
  `Cons` and `Empty` shape for now ([Lists](../data/lists.md)); their entries are their
  positions, read and walked as described there.
- **A value known only as the program runs to be in `Id`, and no more**
  ([Identity](../structs/identity.md)), such as a field `id: Id` given by Rust, or an
  `id[k]` whose key `k` arrives while the program runs: it has no Rust form and is refused
  (`E-UNSUPPORTED`). An id known when compiling leaves nothing behind, and one of a few ids
  the program names (`Inc | Reset`) is an `enum`. Ids that live in the running program (the
  rows of a list that grows by events) wait for the events runtime.
- **The duplicate-key check for `id[k]`**: two members of one list given the same key have
  one identity ([Identity](../structs/identity.md)), and a program where that can happen is to
  be refused when the keys are known, or to give `NotUnique` when they arrive. Not built
  yet: today the two members simply share the id.
- **Ids kept by copies, in a list inside a list.** An `id[k]` written in the member of a
  list that is itself a member of a list (a row's own rows) is unique, but a copy of the
  outer struct (`{ ..m, … }`) gives those inner ids anew rather than keeping them. One
  level of lists keeps them ([Identity](../structs/identity.md)).
- **`starts_with`, `ends_with` and `contains` with a `this` that arrives while the program
  runs** ([The library](../library/README.md)). A `this` known when compiling, asked of a text that arrives, is built:
  it is Rust's method of that name.
- **`format` details**: refusing a value the text does not use; a width or precision
  (`{:1$}`, `{x:>w$}`) that arrives while the program runs; a negative number in base 16, 8
  or 2 (`{:x}`), whose digits are the bits of the Rust integer that keeps it; `{:x?}` of
  anything but a number.
- **A field said to be a `Bool`, given a `Bool` member of a list from Rust inside a `for`**
  is refused as possibly empty; a struct that holds the `Bool` is passed instead (the demo
  `htmx-demo` does so).
- **A map Rust gives under a rule that says more than the Rust types** ([Rules](../for/rules.md)):
  `Prices[k: Str]: Int32: >= 0` or keys in a regex would check each entry at the door,
  and a rule that mentions itself (`Tree[k: Str]: Int | Tree`) has no map form. A rule `Prices[k: Str]: T`
  with `T` a Rust type is built (a `Map<String, T>`).
- **A member of a value with an input, as a Rust method**
  ([Members at a key](../data/members-at-a-key.md)): `a.plus[b]` is not made a method
  `a.plus(b)` of the value's Rust type. A rule read at a key from Rust is built (worked out where it is read, or a `fn` that
  recurses where it reads its own members).
- **Lists with no end** ([Lists](../data/lists.md#lists-with-no-end)): `zip` of one with a list
  that ends (the library's `zip` reads `len`; written on `first` and `rest` it would stop at
  the shorter); a struct that combines with itself describing one; one Rust sees, as a Rust
  iterator. A part whose length arrives (`squares[..k]`) is worked out only for a `for` that
  keeps every member, over a range.
- **Walking a set of whole numbers in several runs that is too long to lay out**
  (`[n for n in Int: % 2 == 0: >= 0]`): a range, and one run with a least member, are
  walked a member at a time; several runs only when they have at most 100 000 members.
- **The program's text as data, gathered and read** ([The program's text as
  data](../library/the-programs-text-as-data.md)): the forms under one name (`syntax.Op` for
  `SyntaxOp`; a struct's field holding a union of structs is read as one struct of their fields
  yet); `include` as reading a file, parsing it in the language and taking its `program`; the
  `program` of a file that includes another or names a Rust item, or whose statements arrive
  while the program runs.
