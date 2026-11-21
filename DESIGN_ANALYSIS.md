# Design analysis of the open questions

This page holds only the questions that are **still open**. Questions you have already decided
are taken out (they are recorded in `OPEN_QUESTIONS.md` and the implementation log):
2, 3, 9, 12, 13, 21, 41 and most of 43 (the "total" design: empty values are errors, no endless
values, inputs checked at the door); 4, 5, 19, 20, 33, 37, 38, 40 (names and scopes: `^name`,
`{ x }`, file scopes); 6 (`Empty`/`Cons`); 18 (stores for any shape, allocators); 25 (Rust names
and shapes); 27's REPL part, 35 and 44 (`export`). Questions 39 and 7 were re-analysed at your request; their new sections replace the old ones.

Each question has: the decision in one sentence; the background from zero; the problem with a
worked example (with what the compiler does today); what other languages do and whether it
fits; the options with all their consequences; a recommendation with the exact wording for the
book; and what it would take to build.

## The recommendations at a glance

### `match` and operators (new)
- **Q46:** a `match` must cover everything its value is known to be, counting the struct's
  conditions; to leave values out, narrow the input or write `_ => never`. Every operator ends
  with `_ => NotMine` (later types may answer) or `_ => never` (no one may), so `Quantity`
  gets its `_ => NotMine` back. One rule for fields that hold structs replaces the list of
  exempt names. Seven bugs to fix either way.

### Part C: sets as values, equality
- **Q1 (the most important):** add `set p`, "this set, as one value". `NumberKind: set Rational
  | set Float32 | set Float64`; `area: in number_type`; `wrap` takes `into: set Int32`; generics
  read `Pair: { T: Set, a: in T, b: in T }`. Removes the book's exception for fields that hold
  sets.
- **Q10:** sets are equal when they have the same members; if the compiler cannot tell, it does
  not build (the rule `match` already uses).
- **Q15:** sets have `eq`; "known" is what the compiler knows, not a kind of value.
- **Q36:** your "property that makes it iterable": a set value has `len` when its members are
  known to be finitely many, and `members` (a list in `cmp` order).
- **Q26:** your suggestion: a bound asks only about values known to have `cmp`; the hidden
  run-time exception goes.
- **Q22:** reserve only `type`, `graph`, `fields`, `keys`. **Q8:** a field name is a text; drop
  `.x`. **Q34 (first point):** a regex follows the bound's rule.

### Part D: the Rust boundary
- **Q28:** the program states the Rust type of everything that crosses (`total: Int64 & …`); the
  compiler never picks an integer size from a range.
- **Q11:** explained from zero (settles, kept fields, sources). `%` follows Rust; `counter`'s
  total uses `wrap`; `clicks` empties because `next` says so. (See also question 45, "is `next`
  magic?".)
- **Q39 (re-analysed as an open comparison):** the crate that owns a Rust type derives a graph-std "shape" trait for it (`#[derive(graph_std::Store)]`, as serde and prost do); a program writes only `export Node = graph_html::Node;` and its generated code reads every store through the shape traits. Rust's orphan rule decides only where code may live, not the design.
- **Q42:** `[].sum` is `0`; fast Rust versions of `split` and friends become stores named with
  `export` (no lookup by name). **Q29, Q31, Q32:** smaller points.

### Part E: the library, `fields`, `repr`/`display`, `format`
- **Q7 (re-analysed as iteration vs reflection, with your `repr` decision):** a container says what it holds with a `members` field (a list's is itself, a set's its members, `Bag: { items: …, members: items }`), and `for` reads it the way `+` reads `add`; a record has none, so `for p in point` does not build. `fields` lists everything (reflection); behaviour fields are marked, and `data` gives the rest (used by `by_fields`, `same`, the default view). `{:?}` uses a struct's own `repr`, else a shallow `view` (depth 4, 10 items, 60 characters; `{:#?}` everything); `display` is opt-in. The "missing list primitive" is joining lists: allow `..xs` anywhere in brackets (`[0, ..xs, 9]`). Name to confirm: `members` (recommended; the book already says "member") or your `values`.
- **Q14, Q27:** the REPL writes data fields only; `repr` takes the value as `of` (like `left`),
  so a `derived_repr` written in the language works at declaration or at combine.
- **Q30, Q24:** exact numbers are written as decimals when they end, else as fractions; precision
  rounds the exact value. **Q17:** text `len` counts characters; halves round away from zero;
  `[].sum` is 0. **Q16:** `not` > `and` > `or`. **Q23, Q34, Q33:** smaller points.

# `match` and operators

Questions covered: 46 (new). It comes from the last commit, "partial match gives never", which
changed how `match` and operators work. Every output below was produced by running the
compiler from just before that commit ("before") and the compiler of that commit ("after"),
each built in a scratch folder. A line in a code block is what was typed; the answer follows it.

## Question 46: May a `match` leave values out?

### 1. In two sentences

When none of a `match`'s arms fits a value, is that a mistake the compiler reports at the
`match`, or does it quietly mean "this struct has no value here"? The last commit switched from
the first answer to the second, and this question is whether to keep that.

```
sign: { n: Int32, word: match n { 0 => "zero", > 0 => "positive" } };   // negative forgotten
```

Before the commit, this line does not build. After it, it builds, and `sign` now quietly
means "the sign of a number that is not negative".

### 2. Background, from zero

#### Sets, values and `never`

Every name in the language stands for a set of values. `n: Int32` says `n` is some 32-bit
whole number. `n: Int32 & > 0` narrows it to the positive ones. A set can be empty:
`Int8 & > 200` has no members. The empty set is named **`never`**.

A set may be empty, but a value may not. A name, a field, the value a `match` looks at: each
must be known not to be empty. The book (section 3) already settles what happens when one is:

- **An empty value is an error where it is written.** `odd: Int8 & > 200;` does not build.
- **A struct with an empty field is empty.** A struct is a set of values, and each one holds a
  value in every field. If a field is empty only for some inputs, those inputs are simply not
  in the struct. `clamp: { n: Int32, value: Int8 & n }` holds only the structs whose `n` fits
  in an `Int8`. This is what "narrowing the struct" means.

#### `match`, arms, and the default arm

```
sign: { n: Int32, word: match n {
    0   => "zero",
    > 0 => "positive",
    _   => "negative",
} };
```

`match` finds out which set a value is in. Each **arm** is a pattern and a result. An arm fits
when the value is known to be in its set. A value must never fit two arms; if the compiler
cannot see that, the program does not build. An arm that is only `_` (or only a new name) is
the **default arm**: it is taken when no other arm fits.

#### Exhaustive and partial

A `match` is **exhaustive** when its arms together cover every value the matched value could
be. It is **partial** when some values fit no arm. The `sign` above, with its `_` arm, is
exhaustive. The `sign` with only `0` and `> 0` is partial: negative numbers fit no arm.

"Could be" means what is known, not just the declared set. `match 5 { > 0 => 1 }` is
exhaustive: the value is known to be 5, and 5 fits. Both compilers build it and give `1`.

#### Doors

A **door** is where Rust hands values to a struct the program exports: its `new(…)` and its
`set_…(…)`. The compiler writes a test at each door. Rust's input is refused there, with
`Err(Mismatch)`, for any reason the struct would have no value. `Clamp::new` with `n: 300`
gives `Err`, because 300 is not in `clamp`.

#### Operators, `NotMine`, and deferring

`a * b` is not built in. It reads a field `mul` on each side. Each side answers with a result,
or with the tag **`NotMine`**, which means "I do not know this pair; ask the other side".
Answering `NotMine` is **deferring**. The book spells `a * b` out as an ordinary `match`
on the two answers (section 9):

```
match (a.mul & { left: a, right: b }).value {
    NotMine => match (b.mul & { left: a, right: b }).value {
        NotMine => never,
        y       => y,
    },
    x => …
}
```

A number's `mul` knows only two numbers and defers on everything else. So in `trip * 2`
(`trip` is 12.5 km), the number answers `NotMine` and the quantity's `mul` gives 25 km.

An operator's implementation is itself usually a `match` on `[left, right]`. Its last arm
decides what happens to the pairs it does not know: `_ => NotMine` leaves them to the other
side; `_ => never` says no one may combine them.

#### What the commit changed

1. **Partial `match`.** Before: a partial `match` did not build (error `E-MATCH`). After: if no
   arm fits, the result is `never`, which then narrows the struct.
2. **Empty answers from operators.** After: an operator answer that is `never` gives `never` at
   once; it no longer counts as `NotMine`.
3. **A list of exempt names.** The emptiness check now skips fields named `add sub mul div rem
   eq cmp repr display`, so a partial operator does not make its owner empty.
4. **Examples.** The units library in the book (section 11) and `Vec2` (section 9) dropped
   their `_ => NotMine` arms.

### 3. The problem, in three examples

#### Example 1: the forgotten negative arm

```
sign: { n: Int32, word: match n { 0 => "zero", > 0 => "positive" } };
```

**Before**, at the `match` itself:

```
error E-MATCH: the arms of this `match` do not cover everything the value could be (add an arm that is only a name, such as `_`)
```

**After**, the definition builds. The REPL shows it as `sign: { n: Int32, word: _ }`, with no
hint that anything is missing. Then:

```
(sign & { n: 4 }).word      // "positive"
(sign & { n: -4 }).word     // error E-NEVER: this struct has no value: its field `word` is empty
(sign & { n: -4 }).n        // error E-NEVER: this struct has no value: its field `word` is empty
```

In a file (`cargo graph lint`), the error lands on the line that uses a negative number, not
on the `match`:

```
l3.graph:1:1: error E-NEVER: this struct has no value: its field `word` is empty (line 2 of the program)
```

The message says a field is empty. It does not say a `match` has no arm for negative numbers.
If no line ever gives a known negative `n`, nothing is reported at all.

The same thing hides a real bug in regex arms. `match t { r".*" => 1 }` used to fail to build,
because `.` does not match a new line. The compiler found that bug for you. After the commit it
builds, and a text with a new line just has no value.

#### Example 2: the same mistake behind a door

```
positive: { n: Int32, value: Int32 & match n { m & > 0 => m } };
export positive;
```

**After**, `cargo graph lint` gives no error and no warning. The generated Rust has a door test:

```rust
const fn __condition0(p0: i32) -> bool { (0i32 < p0) }
pub const fn new(inputs: PositiveInputs) -> Result<Positive, Mismatch> {
    if !__condition0(inputs.n) { return Err(Mismatch::at(1, 0)); }
```

`new` with `n: 0` gives `Err(Mismatch)` pointing at the start of the statement, with no reason.
So a forgotten arm is never caught while compiling; it turns into a `Result` the Rust author
must handle.

But that gap could already be written on purpose, before the commit:

```
positive: { n: Int32, value: Int32 & match n { m & > 0 => m, _ => never } };
```

Both compilers build this and generate the **same** door test, character for character. So the
commit adds no program that could not be written before. It only saves typing `_ => never`,
at the cost of no longer telling a deliberate gap from a forgotten one.

#### Example 3: `trip * 2` and a later `Matrix` type

`(trip * 2).amount` and `(2 * trip).amount` give `25` in both compilers. The number defers
with an explicit `NotMine`, so nothing changed there.

Now someone writes a new library type that knows how to multiply a quantity by itself:

```
Matrix: { a: Rational, mul: { left: _, right: _, value: match [left, right] {
    [qq & Quantity, mm & Matrix] => 42,
    _                            => NotMine,
} } };
mx: Matrix & { a: 1 };
```

| typed | before (`Quantity` ends with `_ => NotMine`) | after (no last arm) |
| --- | --- | --- |
| `(trip.mul & { left: trip, right: mx }).value` | `NotMine` | `` error E-NEVER: this struct has no value: its field `value` is empty `` |
| `trip * mx` | `42` | `` error E-NEVER: this struct has no value: its field `value` is empty `` |

After the commit, `Quantity`'s `mul` turns down every pair it does not know, instead of
deferring. The author of `Matrix` cannot fix that from their own side. Only the author of
`Quantity` can, by putting `_ => NotMine` back (checked: with it back, the "after" compiler
gives `42` again).

The error message also got worse. For `r: hot * trip;` (a temperature times a length, which
has no meaning), before: `` error E-NEVER: `r` has no value: its set is empty (`never`) ``.
After: `` error E-NEVER: this struct has no value: its field `value` is empty ``. That `value` is
a field inside the operator, which the user never wrote.

#### The pattern behind all three

A `match` should split what the value is known to be into pieces that do not overlap and
together make up the whole. The book already demands the first half (no value may fit two
arms) and reports it at the `match`. Coverage is the second half. A partial `match` is one with
a hidden last arm, `_ => never`, that the compiler adds without being told. That is the kind of
quiet extra the language otherwise avoids, and it makes the two halves unequal: an overlap is
an error at the `match`, a gap is not.

Narrowing a struct is fine when the program says so in so many words: `Int8 & n` says "an
`Int8`". A list of arms says "these are the cases". Leaving a case out of a list of cases is
the commonest mistake in every language that has `match`. The book even offers `match` as the
way to accept every input (section 6: "To accept every `Int32` and bring it into range
instead, `match` is what narrows it"). If a `match` can also narrow by leaving a case out,
nothing in the language says "this accepts everything" any more.

### 4. What other languages do

- **Rust.** `match` must cover every value of the type (error E0004). A deliberate gap is
  written: `_ => unreachable!()`. `#[non_exhaustive]` forces other crates to write a `_` arm so
  a library can grow, the same worry as `_ => NotMine`.
- **Haskell and OCaml.** A partial match builds and fails while the program runs. Both warn
  (Haskell with `-Wall`; OCaml by default, showing an example value that is not covered), and
  most OCaml projects turn that warning into an error.
- **Python.** A `match` statement where no `case` fits does nothing. For operators,
  `__mul__` returns the marker `NotImplemented` to defer, then the other side's `__rmul__` is
  asked; an exception does not defer. Libraries end with `return NotImplemented` by habit, so
  that later types can join in. `NotMine` is the same idea; dropping it from `Quantity` is
  like a Python class that raises `TypeError` for every operand it does not know.
- **Scala.** A partial match builds, with a warning for closed types, and fails while running
  (`MatchError`). Partial blocks of cases can be tested for "is this input covered"
  (`isDefinedAt`) and chained (`orElse`).
- **Lean and Agda.** Every case must be covered, or shown impossible (`nomatch` in Lean, the
  `()` pattern in Agda). A narrower domain is written on the input instead:
  `{n : Nat // n > 0}`.

**What fits here.** Lean and Agda fit best, with Rust close behind. This language has no
"fails while running": an empty value is an error where it is written, and Rust's input is
checked at the door. So Haskell's and Scala's run-time failure has no place, and a warning
would be a second, softer kind of rule. The Lean and Agda answer, "cover everything, and write
a narrower input when you mean one", is what the book already says ("structs say what is
known"). Python fits the operator half: one explicit marker to defer, and a habit of ending
with it.

### 5. Options

#### Option A: keep the commit as it is

A partial `match` gives `never`; operators are exempt by name.

- **Writing programs:** saves writing `_ => never` where a gap is meant.
- **Errors:** a forgotten arm is reported far from the `match`, as an empty field, or never
  (example 1). Regex arms lose their check for new lines.
- **Rust exports:** a forgotten arm silently becomes a door test and an `Err` with no reason
  (example 2).
- **Units library:** an operator with no last arm quietly closes its type to every later type
  (example 3). Forgetting `_ => NotMine` gives no error anywhere, so nothing reminds the author.
- **Keeps the list of exempt names**, a special case (see "Found along the way").

#### Option B: plain revert

Go back to the state before the commit: a partial `match` is `E-MATCH`; `_ => NotMine` comes
back in the examples.

- **Writing programs and errors:** the early error at the `match` and the regex check return.
- **Rust exports:** a gap behind a door exists only if written (`_ => never` or a narrower
  input).
- **Units library:** `Matrix` can join in again.
- **Keeps two old gaps.** A struct's conditions do not count as knowledge:
  `{ n: Int32, n > 0: true, value: Int32 & match n { m & > 0 => m } }` is refused, though `n`
  is known to be positive. And before the commit, an operator with `_ => never` as its last arm
  was refused ("this struct may have no value: its field `add`, whose field `value` may be
  empty"), so a deliberately closed operator could not be written at all.

#### Option C: cover everything that is known; leave values out only by saying so (recommended)

The arms must cover everything the value is known to be: its set, narrowed by every condition
of the struct. To leave values out, narrow the input (`n: Int32 & > 0`) or write `_ => never`.

- **Writing programs:** one extra arm, `_ => never`, where a gap is meant. A gap on the input
  shows up in the struct's own fields, its Rust doc and its door test.
- **Errors:** a forgotten arm is an error at the `match`. Where the compiler can find one, the
  message can name a value that is not covered (proposed: "not covered: `n` below 0"; the
  solver and the regex automata can already produce such values).
- **Known values:** unchanged. `match 5 { > 0 => 1 }` still builds.
- **Rust exports:** a deliberate gap gives exactly the Rust of option A (example 2, checked).
  A forgotten one gives no Rust, only an error.
- **Units library:** an operator's `match` on `[left, right]`, with `left` and `right` open,
  must have a last arm, so every operator author has to choose: `_ => NotMine` (later types
  may answer) or `_ => never` (no one may). The choice is written down where others can read
  it.
- **Fixes option B's two gaps:** conditions count, and `_ => never` in an operator is allowed
  (by the emptiness rule in the recommendation, part 3).

#### Option D: allow partial matches, with a warning

- **Writing programs and errors:** like Haskell and OCaml. The program builds; a warning
  appears at the `match`. Silencing it means writing `_ => never`, which is option C's arm.
- **Rust exports:** same Rust as option A.
- **Units library:** same problem as option A; the warning might remind the author.
- **Against the book:** it creates a second, softer kind of rule, for programs the compiler
  knows may have no value. That goes against "an empty value is an error where it is written".

#### An idea that does not work: defer by the declared sets

One could say: in `mul: { left: Quantity | Numeric, right: …, value: … }`, a pair outside the
declared sets counts as `NotMine`, and a pair inside them that no arm fits is `never`. But as
sets these two cases are the same: the operator's struct is empty for that pair. Telling them
apart means reading which line of the program said what, which is a special case. And the pairs
a type knows are not two separate sets anyway (`Quantity` knows quantity with number but not
number with number). Keep `NotMine` as the one way to defer.

#### At a glance

| | A: keep | B: revert | C: cover what is known | D: warn |
| --- | --- | --- | --- | --- |
| Forgotten arm reported | far away, or never | at the `match` | at the `match`, with an example | warning at the `match` |
| Deliberate gap written as | nothing | `_ => never` (refused in operators), or a narrower input | `_ => never` or a narrower input | `_ => never` |
| Struct conditions count | n/a | no | yes | n/a |
| Rust door when an arm is forgotten | silent `Err` | none: does not build | none: does not build | `Err`, after a warning |
| Later types (`Matrix`) can join | only if the author remembers `_ => NotMine` | yes | yes, the author must choose | only if remembered |
| Special cases | list of exempt names | none, but two gaps | none | a second kind of rule |

### 6. Recommendation

**Option C. Keep change 2. Put `_ => NotMine` back in the examples. Replace the list of exempt
names with one general rule.**

1. **A `match` must cover everything its value is known to be, including the struct's
   conditions.** The arms then split the value into pieces with no overlap and no gap, one
   property checked in one place. The two ways to leave values out on purpose already work and
   give Rust the same door test.
2. **Every operator says what happens to pairs it does not know**, `_ => NotMine` or
   `_ => never`. That choice matters to other people's libraries, so it should be written, not
   picked silently.
3. **Emptiness of a field that holds a struct with open fields of its own** (like `mul`, with
   its open `left` and `right`) follows one rule: such a field is empty only when no choice of
   those inner fields leaves a value. What it says about its own inner fields narrows it, not
   the struct that holds it. This covers `add`, `mul`, `scale_by` and any other name, and the
   list of exempt names goes. This part is needed under every option.
4. **Change 2 stays, but not as a rule of its own.** The book's expansion of `a * b` is a
   `match`, and the book already says "A `match` therefore never looks at an empty value"
   (section 3). So an empty answer can never be taken for `NotMine`. The book should say that
   this follows, not state it as an extra rule.

This matches your first intent ("underspecify a match and it fails at compile time"), and it is
the only option where nothing changes meaning without being written down.

#### What changes in the book

**Section 5.** Replace

> - **If no arm fits, the result is `never`.** A partial match describes values only within its
>   arms; needing its result outside that domain is an error.

with

> - **The arms must cover everything the value is known to be**: its set, narrowed by what the
>   struct says about it. A value known to be 5 needs only an arm for 5. To give no result for
>   some values, say so: narrow the input (`n: Int32 & > 0`), or write `_ => never`. Then those
>   values have no struct (section 3), and Rust's door refuses them (section 12).

**Section 9.** Replace the two bullets

> - **An implementation may be a partial match.** If no arm fits the pair, its result is
>   `never`, and the operator has no value. This is an impossible implementation, not a request
>   to try the other side. Behaviour fields describe relations over their own arguments; a
>   partial relation does not make the value carrying it empty.
> - **A side can explicitly answer `NotMine` to defer to the other side.** The library uses
>   this for a number's `mul`: in `trip * 2`, the number defers and the quantity gives the
>   result. A partial match does not need this tag or a default arm.

with

> - **A side answers `NotMine` for the pairs it does not know.** That is usually a `match` on
>   `[left, right]` whose last arm is `_ => NotMine`, so that a type written later can answer
>   for the pair from its own side. A number's `mul` knows two numbers, so in `trip * 2` the
>   number answers `NotMine` and the other side gives the result. A last arm `_ => never`
>   instead says that no other type may: the pair has no result, whoever is asked. An answer
>   that is `never` is not `NotMine`: a `match` never looks at an empty value (section 3).

and put `_ => NotMine` back as the last arm of `Vec2`'s `add`.

**Section 11.** Put back the five `_ => NotMine` arms of `Quantity` (`add`, `sub`, `mul`,
`div`, `cmp`), and change two sentences back:

- "no meaning, so no arm fits and the result is `never`." becomes "no meaning, so it falls to
  `NotMine`."
- "takes the pair, and the result is `never`." becomes "takes the pair, and both sides answer
  `NotMine`."

**Section 3.** After the bullet "A struct with an empty field is empty", add:

> A field may hold a struct whose own fields are still open, like an operator's `left` and
> `right`. Such a field holds a set of structs, and it is empty only when no choice of those
> fields leaves a value. What it says about its own open fields narrows it, not the struct that
> holds it.

#### What changes in the examples and tests

- `crates/graph/examples/units_book/units.graph`: put the five `_ => NotMine` arms back. (The
  sensor's copy, `crates/graph/examples/sensor/units.graph`, still has them.)
- `book_core.rs`, `features.rs`, `book_ops.rs`: the tests the commit changed go back to "does
  not build". Add a test that `_ => never` and a struct condition each make a `match` cover
  everything.
- `total_door.rs`: its new test keeps working once written with `_ => never` or
  `n: Int32 & > 0`.

#### What it would take to build

- `matching.rs`: restore the two `E-MATCH` errors; give the coverage check the struct's
  conditions; name an uncovered value in the message when one is found. Small (30 to 60 lines).
- `strict.rs`: the inner/outer rule of part 3, then delete the list of exempt names (it stays
  only where the REPL uses it for display, in `view.rs`). Medium: about 50 lines plus tests. A
  condition that mixes inner and outer fields is refused honestly at first.
- `opfields.rs`: keep change 2; its comment should say it agrees with how every `match` treats
  an empty value.

### 7. Found along the way

These need fixing whichever option you choose.

1. **A partial `match` with two arms loses its "or nothing".** `match a { > 0 => 1 }` shows as
   `1 (or nothing)`, but `match a { > 0 => 1, 0 => 2 }` shows as `_`; the emptiness check does
   not look inside it, so the struct is not narrowed and an export fails with
   `E-UNSUPPORTED: not built yet`.
2. **The emptiness check puts an inner struct's condition on its owner.** `{ v: Int32,
   scale_by: { k: Int32, value: Int8 & k } }` is refused, though `k: 1` gives a value; the list
   of exempt names hides this only for nine names, and nearly identical operators are accepted
   or refused by small details.
3. **Kept fields are never checked after `new`.** A value carried into `next` that has no value,
   or does not fit, is written without a test (`grown as i64`) and wraps around.
4. **An exported struct can vanish.** With a regex door test (`match t { r".*" => 1 }`),
   `expand` produces no Rust struct at all and says nothing.
5. **A door's `Mismatch` points at the start of the statement**, not at the `match` or
   condition that refused the input.
6. **An operator's empty result names a field `value`** the user never wrote, instead of the
   name being defined (`r`).
7. **The two copies of the units library disagree**: the book's copy lost its `_ => NotMine`
   arms; the sensor's copy kept them.

---

# Group C: sets as values, equality and comparison

Questions covered: 1, 10, 15, 36, 26, 22, 8, and the first point of 34.

All compiler outputs below were made with the current build (a copy of the checkout, REPL
`cargo-graph graph repl`, lines piped in). A line starting `>` is what was typed; the line after
it is the answer.

## The short version: one design for questions 1, 10, 15, 36 and 26

The book uses the word "set" for two different things, and every question in this group comes
from mixing them up.

1. **What is known about a value.** `age: Int32` says `age` is one value, somewhere in the
   `Int32`s, not known yet. The set `Int32` here is the compiler's knowledge about one value. It
   is not the value.
2. **A value that is a set.** `number_type` in section 3 is meant to *hold* the set `Float64`,
   as its value, the way another field holds the number 3. `users` in section 10 is meant to
   hold a set of names, as data.

The recommendation is to give the second meaning its own small notation and keep the first
meaning untouched:

- `set p` is the set the pattern `p` writes, **taken as one value** (a "set value").
  `set Int32` is one value. `set Int8 | set Int16` is a choice of two set values.
- `in s` is **some member of** `s`, where `s` is a list (as today) or a set value.
  So `in set p` is just `p` again.
- A name in a pattern always means what it means today: a set name (`Int32`) means "some member
  of it", and a field name means "what that field holds". No exception for fields that hold sets.
- Set values have `eq`: two set values are equal when they have the same members. The compiler
  must be able to tell; where it cannot, the comparison does not build (the same rule as for
  `match` arms it cannot tell apart).
- A known struct is still a struct. "Known" is a fact about what the compiler knows, not a kind
  of value, so `point == point` does not build, and `trip == metres` does not build.
- A set value has `len` when its members are known to be finitely many, and `members` (a list,
  in the order of `cmp`) when they also compare. `for` walks lists only; a set is walked through
  its `members`.
- A bound such as `< 0` asks only about a value known to have `cmp`, as a regex asks only about a
  value known to be a text. Inside `p & q`, what one side says is known while the other side is
  asked, so `Rational & > 0` works on a value of any kind, with no exception kept in the compiler.

The section 3 example becomes:

```
NumberKind: set Rational | set Float32 | set Float64;    // three set values

Shape: { number_type: NumberKind, area: in number_type, perimeter: in number_type };

Rectangle: Shape & {
    ..Shape,
    width:     in number_type,
    height:    in number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};

FloatRect: Rectangle & { number_type: set Float64 };
```

and `wrap` becomes `(wrap & { n: …, into: set Int32 }).value`.

The rest of this file argues for this, question by question, with every affected book passage
rewritten.

---

## Question 1. Does `[Str, Int32]`, `[Rational, Float32, Float64]` or `into: Int32` hold sets or members of them?

### 1. In one sentence

When a set name such as `Float64` is written inside a list, or as the value of a field, does
that place hold one member of the set (a float) or the set itself, and if both are needed, how
does a program say which one it means?

### 2. Background, from zero

**Names stand for sets.** In this language every name stands for the set of values it could be.
A statement `name: pattern;` narrows the name to the set the pattern writes:

```
a: Int32;      // a is some 32-bit whole number, not known yet
a: > 0;        // and above zero
b: 3;          // b is exactly 3: a set of one value, so b is "known"
```

A "type" is just a name nobody narrows to one value: `Adult: Int & >= 18;`. `age: Adult;` then
says `age` is one value somewhere in `Adult`.

**Patterns.** Everything on the right of `:` is a pattern, and a pattern writes a set: `3` is
the set holding 3, `Int32` the set of 32-bit whole numbers, `> 0` everything above zero,
`p | q` what is in either, `p & q` what is in both, `in xs` every member of the list `xs`.

**Structs.** `{ x: Int32, y: Int32 }` is every struct whose `x` and `y` are `Int32`s. Inside the
braces each field is a statement, and a field's name used inside the braces means *the one value
that field holds* in the struct being looked at:

```
T: { a: Int32, b: a, c: a - b };    // b is the same value as a, so c is always 0
```

This is the most important rule for this question. `b: a` does not mean "b is some other
`Int32`"; it means "b is the value a holds".

**Lists.** `[Str, Int32]` is a list whose first member is some text and whose second member is
some `Int32`: each position is a pattern. `[1, 2]` is a list of the two numbers.

**What the book wants.** Section 3 wants a struct `Shape` whose `area` and `perimeter` are
numbers of the *same kind* (both exact, or both `Float64`, …), with the kind chosen later. So it
needs a field, `number_type`, that holds not a number but one of the three *sets* `Rational`,
`Float32`, `Float64`. Section 10 wants `wrap & { n: 300, into: Int8 }` to bring 300 into the
range of `Int8`: `into` must hold the set `Int8`, not some 8-bit number. Section 10 also wants a
set of users held as data, with a `len`.

### 3. The problem

The book writes both meanings the same way.

- Section 4: "`[Str, Int32]` is a text followed by a number." A set name in a list means *a
  member*.
- Section 3: `number_kinds: [Rational, Float32, Float64];` is meant to be a list of *three sets*.
- Section 3: "`number_type: Float64` would say it holds a float", but section 10 writes
  `into: Int32` and means the set.
- Section 3: `area: number_type` is meant to say "area is *some member* of the set number_type
  holds". But by the rule above (`b: a` means "b is the value a holds"), it says area *is* that
  value, i.e. area would hold the set `Float64` itself. The book patches this with a sentence:
  "When a field holds a set, as `number_type` does below, a field written from it is some member
  of that set." That is an exception to the rule for fields.

What the compiler does today (it reads lists by the section 4 rule):

```
> number_kinds: [Rational, Float32, Float64];
> NumberKind: in number_kinds;
> t2: { n: NumberKind, m: n };
> (t2 & { n: 3 }).m
3                                  // 3 is accepted: NumberKind is just "any number"
> w: in [Int8, Int16];
> 3 is w
true                               // the list holds numbers, not two sets
> Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };
> FloatRect: Shape & { number_type: == Float64 };
> (FloatRect & { area: 1.float, perimeter: 2.float }).area
error E-NEVER: this struct may have no value: its field `perimeter` may be empty
> v: (wrap & { n: 300, into: Int8 }).value;
error E-NAME: nothing called `wrap` is here    // left out of the library until this is decided
```

The deeper trouble shows when a name is wide. The compiler today decides "is this a set or a
value?" by how wide it is, and so gives one name both meanings:

```
> b: Int32;
> b == Int32
true                               // b treated as the set Int32
> b == 5
b == 5, where b: Int32             // b treated as one value, not known yet
> b + 1
b + 1, where b: Int32              // b treated as one value
```

If `b` is one number, `b == Int32` asks whether a number equals a set, and cannot be `true`. If
`b` is the set, `b == 5` is simply `false`. Both answers cannot be right. This is exactly
question 1 again: nothing in the language says when a name means a set as a value.

And the same set written two ways gives two different `len`s, because one way is read as a held
set and the other as a member:

```
> xs: in ["a", "b"];
> xs.len
2                                  // counts the members of the set
> ys: "a" | "b";
> ys.len
1                                  // the length of the text "a" (or "b")
```

The book says (section 3) "a set does not remember how it was built", so `xs` and `ys` are the
same set; but they answer `len` differently.

**Why `==` alone cannot be the answer.** Option (a) in the open question is "always members;
write `==` to hold a set: `into: == Int32`". Look at what `== e` means elsewhere: section 4 uses
`== limit` to mean "equal to the value `limit` holds", and `limit` may be an `Int32` input that
arrives while the program runs. Then `== limit` is "equal to whichever `Int32` arrives". Read the
same way, `== Int32` is "equal to whichever `Int32`", which is just `Int32` again, not the set as
a value. To make `== Int32` mean the set, the book needs one more rule: "after `==`, a name that
is never narrowed to one value means the set itself". The compiler has exactly that rule today
(it checks whether both sides are wide sets), and it is what makes `b == Int32` true above. That
is a special case, and it collides with `b + 1`.

`==` also leaves the other half open. With `number_type: == Float64`, writing
`area: number_type` still means "area is the value number_type holds", which is the set, not a
float. So the exception for fields stays. Some way to say "a member of the set this field holds"
is needed whichever spelling is chosen for "the set as a value".

### 4. What other languages do

**Python.** Types are ordinary objects. `int` is a value; `int == int` is `True`; `[int, str]`
is a list of two type objects, never "an int followed by a str". Type hints use a separate
mini-language (`list[int]`, `tuple[str, int]`), so the two meanings never share a notation.
Sets as data are a third thing (`frozenset({"a", "b"})`).

```python
kinds = [int, float]           # two type objects
isinstance(3, kinds[0])        # membership is asked explicitly
```

Fits partly: Python separates "a type as a value" from "a member of a type" by context (hint
vs. expression). This language has only one context, so it needs a mark instead.

**Rust.** Types are not values. A struct that ties two fields to one kind uses a type
parameter: `struct Rect<T> { w: T, h: T }`. Choosing the kind is `Rect<f64>`. The nearest thing
to "a type as a value" is `TypeId::of::<f64>()`, which can be compared with `==` but cannot be
used to build anything.

```rust
struct Rect<T> { w: T, h: T }
let r: Rect<f64> = Rect { w: 1.0, h: 3.0 };
```

Does not fit directly: the language has no second layer for type parameters, so a "parameter"
has to be a field. But it shows what `number_type` is for: it is `T`.

**Haskell.** Types are not values, but a type can be *carried* as a value with `Proxy`:
`Proxy :: Proxy Int` is a value whose only content is "the type Int". `Typeable` lets two such
carried types be compared (`eqTypeRep`).

```haskell
data Proxy a = Proxy
sizeOf' :: Storable a => Proxy a -> Int
sizeOf' (_ :: Proxy a) = sizeOf (undefined :: a)
```

Fits well as an idea: `Proxy Int` is exactly "the set Int, as one value", a *quote*. And taking
the type back out (`undefined :: a`) is the reverse, an *unquote*. The recommendation below is
this pair, as `set Int32` and `in s`.

**Zig.** Types are compile-time values of type `type`. `T == f64` compares two types. A
"generic" struct is code run while compiling that takes a `type`:

```zig
fn Rect(comptime T: type) type { return struct { w: T, h: T }; }
const FloatRect = Rect(f64);
```

Fits closely: `number_type` would be a compile-time value, and choosing it is narrowing a field.
Zig makes the difference visible with the word `comptime T: type`, i.e. "this holds a type",
not "this holds an `f64`".

**TypeScript.** Types are erased; at run time there are no types. Generics: `type Rect<T> = { w:
T; h: T }`. There is no way to put a type in a field. Does not fit: the language wants sets that
are values.

**CUE.** The closest relative: types and values are one lattice, `int & 3` is `3`, structs are
open. In CUE a field can hold `int` (an "incomplete" value), and a reference to that field *copies
the constraint*:

```cue
#Shape: { T: number, area: T, perimeter: T }
x: #Shape & { T: float, area: 1.5, perimeter: 2.5 }   // area and perimeter are separate floats
```

This is the book's current section 3 behaviour. CUE can do it because in CUE a reference never
means "the same value as": `b: a` copies what is known about `a`, it does not tie `b` to `a`'s
eventual value. This language chose the opposite (`T: { a: Int32, b: a, c: a - b }` makes `c`
always 0), so CUE's trick does not carry over without breaking that rule.

**Lean / Idris.** Types are first-class: `Nat : Type`, and a structure can have a field of type
`Type`:

```lean
structure Shape where
  T : Type
  area : T
  perimeter : T
```

Here `T` holds a type and `area : T` means "area is a member of T": the colon between a field
and a type is membership, and the field `T` itself has type `Type`. The difference between "holds
a type" and "is a member" is made by the *universe*: `T : Type` vs `area : T`. Fits as an idea
(fields can hold sets), with the lesson that the two levels need different marks.

**Set theory.** `{3}` and `3` are different things; `{ℕ}` (a set with one member, the set of
naturals) and `ℕ` are different things. The book identifies a known value with the set of one
value ("`3` is a set of one") at the level of *knowledge*, which is harmless as long as set
values are a separate level.

**SQL.** A table is a set of rows; `x IN (SELECT …)` asks membership; there are no
"columns that hold a table". Shows the membership half (`in`), not the quoting half.

### 5. Options

**Option A: always members; `==` makes a set value.** `[Str, Int32]` stays a text then a number.
To hold a set: `[== Rational, == Float32, == Float64]`, `into: == Int32`,
`number_type: == Float64`.

- Book: section 3's list gets `==` three times; section 10's `into: Int32` becomes `== Int32`.
- Needs a rule that after `==` a name never narrowed to one value means its whole set as a value,
  while `== limit` (a field) means the value limit holds. That is a special case, and it is the
  one that makes today's `b == Int32` true while `b == 5` waits.
- Still needs a way to say "a member of the set this field holds"; `area: number_type` would mean
  area holds the set. So either keep the section 3 exception or add `in number_type` anyway.
- Data sets (`users`) would be `users: == in names`, and `"ann" is users` would be `false`
  (users holds a set, and "ann" is not that set); it must be `"ann" is in users`.
- Cost: small to build. No new word. But two special cases, both of the kind the design avoids.

**Option B: `set p` makes a set value, `in s` takes a member (recommended).**

- `set p` is the set `p` writes, taken as one value. Its members are the members of `p`.
- `in s` is every member of `s`, where `s` is a list (as today) or a set value. `in set p` is `p`.
- A set name in a pattern means "a member", always; a field name means "what the field holds",
  always. `[Str, Int32]` is unchanged. The section 3 exception is deleted.
- `set Int8 | set Int16` is two set values (a choice between them). `set (Int8 | Int16)` is one
  set value, equal to `set Int16`. So the book no longer needs a list to keep the three kinds
  apart: `NumberKind: set Rational | set Float32 | set Float64;`.
- A library set `Set`, every set value, is added to the table of section 2, so that a field can
  hold any set: `Box: { kind: Set, item: in kind }`. The language cannot write "every set value"
  any other way, so this one name is provided, like `Str`.
- Data sets: `users: set in names;` then `"ann" is in users`, `users.len`, `users.members`.
- `|` and `&` on two set values are the usual "either" and "both" on *values*: `a | b` is "one of
  the two sets", not their union. The union as data is `set (in a | in b)`. This keeps `|` and `&`
  meaning one thing.
- What becomes possible: fields that hold any set (type parameters), sets as data with one
  clear meaning, `wrap`/`saturate`, the `Rectangle` example. What becomes impossible: nothing
  that works today, except the accident that `b == Int32` is `true` for `b: Int32` (it will
  compare a number with a set and be `false`; to compare sets write `set Int32`).
- Costs one reserved word, `set`. No identifier in the book, the library or the examples is
  called `set`. `set` binds as `in` and the bounds do, so `set (Int & > 2)` needs its parentheses.

**Option B′: the same, spelled with the already reserved word `type`.** `into: type Int32`,
`users: type in names`. Reads well for kinds of number, badly for data ("type in names"), and
`.type` already names a field meaning "what the compiler knows", which would be confusing.

**Option C: no set values at all; kinds are tags.** `tag F64; …`, and every field that needs the
kind writes a `match` on the tag:

```
Rect: { kind: Exact | F32 | F64,
        width:  match kind { Exact => Rational, F32 => Float32, F64 => Float64 },
        height: match kind { Exact => Rational, F32 => Float32, F64 => Float64 } };
```

Today's compiler accepts this once the kind is given (`b.width * b.height` is `3.float` with
`kind: F64`), but not a computed `area: width * height` inside the definition while the kind is
open (it cannot see both matches pick the same arm). No new concept, but each kind is written
twice (tag and set), the `match` is repeated at every field (writing it once in a helper field
would tie all those fields to *one value*, by the field rule), any set that was not listed in
advance cannot be passed, and data sets need a separate library struct. It answers "how to avoid
the feature", not "what `[Rational, Float32, Float64]` means".

**Option D: `.type` as the quote.** `v.type` is already "the set `v` is known to be in", and so
already a set value: `Int32.type` would be the set `Int32`. No new word. But `.type` changes as
more becomes known (section 13: "running is giving more"): for an input `b: Int32`, `b.type` is
`Int32` while compiling and the set of just `5` once 5 arrives. Building the meaning of programs
on it breaks "static and dynamic are the same". Rejected.

How each option reads the four cases:

| | A (`==`) | B (`set` / `in`) | C (tags) |
| --- | --- | --- | --- |
| kinds of number | `NumberKind: in [== Rational, == Float32, == Float64]` | `NumberKind: set Rational \| set Float32 \| set Float64` | `tag Exact; tag F32; tag F64;` |
| a field of that kind | `area: number_type` + exception, or `in number_type` | `area: in number_type` | `area: match kind { … }` |
| `wrap` | `into: == Int32` | `into: set Int32` | `into: I32` (a tag) |
| a type parameter | `{ T: ??, a: in T }` (no name for "any set") | `{ T: Set, a: in T, b: in T }` | not possible |

**Type parameters (generics) under option B.** Most "generic" code needs no set values, because
narrowing a field already is the parameter: `Box: { item: _ }` and `Box & { item: Int32 }`. Set
values are needed only when *several* fields must share one kind without sharing one value, as
`width` and `height` do, or Rust's `Pair<T>`:

```
Pair:    { T: Set, a: in T, b: in T };
ints:    Pair & { T: set Int32, a: 1, b: 2 };           // builds
mixed:   Pair & { T: set Int32, a: 1, b: "x" };         // never: "x" is not in Int32
ListOf:  { T: Set, value: set [in T for _ in Finite] };  // the set of lists of T, as a value
xs:      in (ListOf & { T: set Str }).value;            // xs is some list of texts
```

### 6. Recommendation

Option B. It removes an exception instead of adding one: a set name in a pattern always means a
member, a field name always means what the field holds, and the two new words are each other's
reverse. It also fixes the `len` contradiction (`xs` and `ys` above become the same thing, and
only a set value has `len`), gives type parameters a plain reading, and is Haskell's `Proxy`
and Zig's `comptime T: type` in this language's terms.

Book wording, a new subsection at the end of section 2, after "Patterns":

> ### Sets as values
>
> A set can itself be a value. `set p` is the set the pattern `p` writes, taken as one value:
> `set Int32` is one value, whose members are the `Int32`s. A name that holds a set value means
> that value, like any name: `k: set Int32; j: k;` makes `j` the same set value, not an
> `Int32`. To mean some member of it, write `in`: `n: in k;` says `n` is an `Int32`. So `in`
> makes a set of values from a list or a set value, and `set` makes one value from a set:
> `in set p` is `p`.
>
> A set value is decided by its members: `set (Int8 | Int16)` is `set Int16`. But
> `set Int8 | set Int16` is two different values, either of which a name may hold. `Set` is
> every set value.
>
> `set` binds as `in` and the bounds do, so a set written with `&` or `|` needs its
> parentheses: `set (Int & > 2)`.

Pattern table (section 2), two rows changed or added:

> | `in xs` | every member of the list `xs`, or of the set value `xs` |
> | `set p` | the set `p` writes, as one value |

Table of sets (section 2), one row added:

> | `Set` | every set value (section 2, "Sets as values") |

Every affected book passage, rewritten:

Section 3, "Given and computed fields", delete the sentence "When a field holds a set, as
`number_type` does below, a field written from it is some member of that set." Replace with:

> A field may hold a set as its value (section 2, "Sets as values"). `b: a` is then the same set,
> and `b: in a` is some member of it.

Section 3, "Copying", from `number_kinds` to `box_area`:

> ```
> NumberKind: set Rational | set Float32 | set Float64;   // one of the three sets
>
> Shape: { number_type: NumberKind, area: in number_type, perimeter: in number_type };
>
> Rectangle: Shape & {
>     ..Shape,
>     width:     in number_type,
>     height:    in number_type,
>     area:      width * height,
>     perimeter: width * 2 + height * 2,
> };
> ```
>
> `..Shape` brings `Shape`'s fields, `number_type` among them, into the braces, and the `area`
> and `perimeter` written there replace the copied ones. `Shape &` then checks that the result is
> still a `Shape`: its `area` must still be of the type.
>
> `number_type` holds a set: one of the three kinds of number, as a value. Without `set`,
> `Rational | Float32 | Float64` would be any number, which is `Numeric`.
>
> `in number_type` is some member of the set `number_type` holds. `area` and `perimeter` are
> each some member, separately, so a rectangle's area and perimeter can differ. `width` and
> `height` are always the same kind of number, since there is one `number_type`. To choose the
> kind, narrow `number_type` like any field:
>
> ```
> FloatRect: Rectangle & { number_type: set Float64 };
> my_box:    FloatRect & { width: 1.float, height: 3.float };
> box_area:  my_box.area;                  // 3.0
> ```
>
> `number_type: Float64`, without `set`, would say it holds a float, which is not a
> `NumberKind`, so `number_type` would be `never`.

Section 3, "Saying it in pieces":

> ```
> Rectangle: Shape & { ..Shape, width: in number_type, height: in number_type };
> Rectangle: { area: width * height };
> Rectangle: { perimeter: width * 2 + height * 2 };
> ```

Section 4, `[Str, Int32]`: unchanged ("a text followed by a number" is now the only reading).

Section 8, the listing paragraph and `seen`: see question 36 below.

Section 10, table "What needs more than one value":

> | `wrap`, `saturate` | `n`, `into` (one of `set Int8` … `set UInt64`) | `value`: `n` brought into `into` |

Section 10, the example:

> ```
> sum32: (wrap & { n: 2000000000 + 2000000000, into: set Int32 }).value;
> ```

Section 10, "A set you hold as data": see question 36 below.

Section 12, `counter`:

> ```
>     next:   { count: (wrap & { n: total, into: set Int64 }).value },
> ```

Section 12, "What the compiler makes", the sentence on Rust forms:

> `Rational`, `Int` and `Nat` values, endless lists and set values have no default Rust form,
> except a set value whose members are known to be finitely many (section 8), which is kept in a
> `BTreeSet` or `HashSet` (section 10): what uses the others must be known when the program is
> compiled, or given a store with `extern`.

Section 6, `v.type`:

> - `v.type` is the set `v` is known to be in, as a set value. For a known value that is the set
>   of just that value: `3.type` is `set 3`.

Section 16: remove "Fields that hold a set" from "Waiting on an open question".

The library's `wrap` and `saturate`, written in the language with what set values offer
(question 36 gives a set value `len` and `members`):

```
IntKind: set Int8  | set Int16  | set Int32  | set Int64
       | set UInt8 | set UInt16 | set UInt32 | set UInt64;

wrap: { n: Int, into: IntKind,
        low:   into.members.first,          // -128 for Int8
        size:  into.len,                    // 256 for Int8
        value: in into & low + ((n - low) % size + size) % size };

saturate: { n: Int, into: IntKind,
            low:   into.members.first,
            high:  low + into.len - 1,
            value: in into & match n {
                m & in into => m,
                > high      => high,
                _           => low,
            } };
```

(`members` of `set Int64` is a list of 2^64 numbers, but only its `first` is read; lists are
worked out a member at a time, so nothing else is made. `in into & …` asks the compiler to see
that the remainder lands in range; if it cannot, the same is written with a `match`, as
`saturate` does.)

### 7. What it would take to build

- Parser: one prefix word `set`, at the rank of `in`. `set` added to the reserved words. Small.
- Evaluator: one new kind of value, "a set value", holding the set it was made from. `in` gains
  a case for it. `==`/`eq` on two set values decides equality with the inclusion checks the
  compiler already has (it already decides whether one set includes another, and whether two are
  apart, for `match`). Remove the "both sides are wide, so compare as sets" path in comparisons.
  Medium: a few hundred lines.
- A field holding a set that is not known yet (`number_type: NumberKind` with nothing chosen)
  makes `width * height` depend on which of three kinds it is. The compiler must split on the
  three choices, as it does for a value that is one of several structs. This is the part with
  risk: today it cannot even do it for the tag version (option C).
- Library: `wrap`, `saturate` written as above; `Set` added. Tests for `Rectangle`, `FloatRect`,
  `box_area`, `scaled`, `counter`.
- Risk: programs that relied on `b == Int32` being `true` (none in the book).

---

## Question 10. When are two sets equal?

### 1. In one sentence

When the program compares two sets, as `number_type: set Float64` does, what counts as "the
same set", and what happens when the compiler cannot work it out?

### 2. Background, from zero

**Sets and patterns.** Every pattern writes a set: `Int & > 2` is the whole numbers above 2,
`r"[ab]"` is the texts `"a"` and `"b"`. Different patterns can write the same set: `Int & > 2`
and `Int & >= 3` hold exactly the same numbers; `Int8 | Int16` holds the same numbers as `Int16`
(section 3: "a set does not remember how it was built").

**Set values.** Sometimes a program holds a set as its value. Section 3's `number_type` holds one
of the sets `Rational`, `Float32`, `Float64`, and `FloatRect` picks the one that is `Float64`.
Written with the notation recommended in question 1 (`set p` is the set `p` writes, as one
value):

```
NumberKind: set Rational | set Float32 | set Float64;
FloatRect:  Rectangle & { number_type: set Float64 };
```

To narrow `number_type` (one of three set values) by `set Float64`, the compiler must decide
which of the three set values *is* `set Float64`. That is set equality. The same happens in a
`match` with set values in its arms, and in `a == b` on two set values.

**`==` and `eq`.** `a == b` reads the field `eq` of each side (section 9). Numbers, texts,
Bools, lists and tags have it. The book says sets have it too.

**Extensional equality.** Mathematicians call two sets equal when they have the same members,
however they are described. This is "extensional". The other choice, "two sets are equal when
they are written the same way", is "intensional".

### 3. The problem

Extensional equality cannot always be decided. Whether two sets have the same members can be
as hard as any question about programs. For example
`A: { n: Nat, m: Nat, n * n: 2 * m * m }` and `B: { n: 0, m: 0 }` are the same set (the only
whole numbers with n² = 2m² are zeros, because the square root of 2 is not a fraction), but a
compiler that knows that is proving number theory. Sets that mention themselves and conditions
with arithmetic can make two definitions agree on every value in ways no checker can always see
(Rice's theorem says, roughly, that no checker gets every such question right).

The book does not say what happens then. The compiler today decides a few cases and refuses the
rest:

```
> (Int & > 2) == (Int & >= 3)
true
> (Int & > 2) == (Int & > 3)
false
> Int32 == Int16
false
> (Int8 | Int16) == Int16
error E-UNSUPPORTED: not built yet: comparing sets other than the named sets of the language (OPEN_QUESTIONS #10)
> a: == Int32;
> a == Int32
error E-UNSUPPORTED: not built yet: comparing sets other than the named sets of the language (OPEN_QUESTIONS #10)
```

It also compares a wide name as a set (`b: Int32; b == Int32` is `true`), which is question 1's
mix-up of "a value somewhere in a set" with "a set as a value".

Your comment: "maybe we should not allow comparing sets? not sure, certainly it's needed for
optimization." Two separate things are in that sentence:

- **The compiler's own reasoning.** To decide whether `match` arms overlap, whether
  `Point & t` is just `t`, or whether a check can be dropped, the compiler asks "does this set
  include that one?" all the time. That is its private business. It needs no `==` in the
  language, and it is not affected by what the language allows.
- **Programs that compare sets.** If a program can hold a set as a value (question 1), then
  narrowing it (`number_type: set Float64`), matching on it, or putting it in a set of set values
  all need equality of set values, whether or not `==` is written. Forbidding `==` on sets would
  not remove the question; it would only hide it inside `&` and `match`.

So the decision is not "allow or forbid", but "what does equal mean, and what if the compiler
cannot tell".

### 4. What other languages do

**Python.** `frozenset({1, 2}) == frozenset({2, 1})` is `True`: extensional, and always decidable
because Python sets are finite and listed. Types compare by identity: `int == int` is `True`, two
classes with the same body are different (`class A: pass` and `class B: pass` are not equal).
Fits for finite data sets; does not help with `Int & > 2`.

**Rust.** `HashSet`/`BTreeSet` implement `PartialEq` extensionally (same members). Types are not
values; `TypeId::of::<A>() == TypeId::of::<B>()` is identity of the declared type. Same as Python.

**Haskell.** `Data.Set`'s `==` is extensional on finite sets. Types compare with `eqTypeRep`
(identity). Type-level equality of two type expressions is decided by the type checker after
normalising (type synonyms unfold), which is intensional.

**Zig.** `T == f64` compares two `type` values while compiling. Two `struct {}` declarations
are different types even if identical: identity, not contents.

**CUE.** Values and types are one lattice. Whether two constraints are the same is decided by
subsumption (each includes the other). For some constraints (regexes, arithmetic) CUE's
subsumption check is not complete and can only answer "not shown", which is the same position
as option A below.

**Lean.** Equality of two `Set α` (which are predicates `α → Prop`) is extensional (`Set.ext`),
but it is a *proposition*: it may be true without any program being able to decide it. Lean
separates `=` (may be undecidable) from `DecidableEq` (a program that decides it). Only types
with `DecidableEq` can be compared in `if a = b then …`. That is exactly the distinction this
language needs: equality means "same members", and a comparison is only allowed where it can be
decided.

**Set theory.** The axiom of extensionality: sets with the same members are equal. Equality of
two arbitrary computably-described sets is undecidable.

**SQL.** Two tables are "equal" only if you ask (`A EXCEPT B` empty and `B EXCEPT A` empty);
tables are finite, so it is decidable.

### 5. Options

**Option A: same members; refuse what the compiler cannot decide (recommended).** Two set values
are equal when they have the same members. The compiler must show either that they do or that
they do not; where it can do neither, the comparison, the narrowing or the `match` does not
build.

- Consequence: `set (Int & > 2) == set (Int & >= 3)` is `true`; `set (Int8 | Int16) == set Int16`
  is `true`; `set Int8 == set Int16` is `false`.
- It is the same rule as `match` (section 5: "if the compiler cannot see that none will [fit two
  arms], the program does not build"), and section 16 already says that check is "as strong as
  the prover". No new kind of rule.
- What the compiler can decide today, by the inclusion checks it already has for `match`:
  ranges of whole numbers, exact numbers with bounds, `Float32`, `Float64`, `Str`, regexes (it
  decides regex overlap exactly with automata, and equality is overlap of differences), values
  written out, tags, and structs and lists made of these field by field, with `&` and `|`. What
  it cannot: conditions with arithmetic, sets that mention themselves, sets made from endless
  lists. Those are refused with an error saying so.
- Set values that arrive while the program runs are finite data sets (question 36), and their
  equality is decided by comparing members.
- Two struct members are "the same member" when they are the same value: same fields, same
  values, which is what `&` already uses to decide that `{ x: 1 } & { x: 2 }` is empty. This is
  not the struct's own `eq` (a struct need not have one).

**Option B: written the same way, after tidying.** Equal when the two patterns are the same text
after simple tidying (order of `|`, unfolding names). Always decidable, cheap. But then
`set (Int & > 2) == set (Int & >= 3)` is `false` while the two hold the same numbers, which
breaks the book's "a set does not remember how it was built" and section 1's "two things with
the same definition are the same thing" only half-way. It also makes the answer depend on how
much tidying the compiler does, which would then have to be specified in the book.

**Option C: no equality of sets at all.** Then a set value cannot be narrowed by another set
value, matched, or tested with `is`. `FloatRect` cannot be written. Holding a set would only be
useful through `in`. This gives up question 1's main use.

**Option D: allow only named sets.** What is built today. A rule about spelling, not about sets;
`set (Int8 | Int16)` and `set Int16` would differ. A special case.

### 6. Recommendation

Option A. It is the meaning the book already states, and the "cannot decide, does not build"
part is the same rule `match` uses.

Book wording, added to section 2's "Sets as values" (see question 1), and the line in section 9
updated:

> Two set values are equal when they have the same members, however they were written:
> `set (Int & > 2)` and `set (Int & >= 3)` are the same value. Narrowing, `match`, `is` and `==`
> on set values all ask this. The compiler must be able to tell: where it cannot show that two
> sets are the same, or that they differ, the program does not build, as with `match` arms it
> cannot tell apart (section 5). It can tell for the sets of the language and bounds on them,
> regexes, values written out, tags, and lists and structs of these, and what `&` and `|` make of
> them.

### 7. What it would take to build

- Equality of two set values = "each includes the other". The compiler already decides
  inclusion and apartness for `match`; this reuses it, with a third answer "cannot tell" turned
  into an error. Small to medium.
- Remove today's "compare as sets when both sides are wide" path (question 1).
- Run-time equality of finite data sets: compare the stores (`BTreeSet ==`). Small.
- Risk: the error for "cannot tell" must point at both sets and say why, or it will be hard to
  understand.

---

## Question 15. Do sets and known structs have `eq`? (what "struct or set" means)

### 1. In one sentence

Section 9 says "sets have `eq`" and section 1 says "a known value is a set of one", so does a
known struct such as `point: { x: 3, y: 4 }` count as a set and get `eq` (making `point == point`
and `trip == metres` build), or is it a struct, which has no `eq` until it gives one?

### 2. Background, from zero

**`==` reads a field.** In this language, operators are not built in for every value. `a == b`
reads the field `eq` of each side (section 9). A value without `eq` cannot be compared:

```
> { x: 1 } == { x: 1 }
error E-NO-FIELD: this struct is not known to have the field `eq`, so it cannot be a side of this operator
```

Numbers, texts, Bools, lists and tags have `eq` already. A struct gets one only if it says how,
for example by copying the library's `by_fields`. That is on purpose: section 11's quantities
have no `eq`, because "amounts that were converted are rarely exactly equal", so
`trip == metres` (12.5 km and 12500 m) is refused, and the units library offers `close` instead.

**"A known value is a set of one."** Section 1 says every name stands for the set of values it
could be, and a name narrowed to one value is "known": `b: 3` is the set holding just 3. This is
a statement about *what is known*. `point: { x: 3, y: 4 }` is known: the compiler knows it is
exactly one struct.

**"Sets have `eq`."** Section 9 lists sets among the values that have `eq`.

**The question, in plain words.** Put these together: `point` is known; a known value is a set
of one; sets have `eq`; so `point` has `eq`? If so, `point == point` builds (it is `true`) and
`trip == metres` builds too (both are known), against section 11. If not, what does "sets have
`eq`" refer to? "Struct or set" means: is the *value* of `point` a struct (no `eq`) or a set
(with `eq`)?

### 3. The problem

The book has two meanings of "set" (see the start of this file):

1. what is known about a value (`point` is known to be in the set holding one struct);
2. a value that is a set (section 3's `number_type` holds the set `Float64`).

"Sets have `eq`" is only sensible for meaning 2. If it is read with meaning 1, every known value
has `eq`, and worse: whether `p == q` builds would depend on whether `p` and `q` are known. For
the same struct type, `point == point` would build, but `{ p: Point, q: Point, same: p == q }`
with `p` and `q` arriving from Rust would not. That breaks "static and dynamic are the same":
giving a value earlier would change what programs mean.

Today the compiler reads it as meaning 2, but only for wide names (question 1):

```
> point: { x: 3, y: 4 };
> point == point
error E-NO-FIELD: this struct is not known to have the field `eq` …
> b: Int32;
> b == Int32
true
```

Your comment: "I think sets have eq, is there a problem?" No problem with set values having
`eq`. The problem is only the sentence that lets every known value count as a set.

### 4. What other languages do

**Python.** Every object has `==`; if a class does not define `__eq__`, it falls back to
identity (`is`), so `p == p` is `True` for any object. This is the "everything has `eq`" choice.
It is why `0.1 + 0.2 == 0.3` style traps and accidental identity comparisons are common.

**Rust.** `p == q` needs `PartialEq`; a struct without `#[derive(PartialEq)]` cannot be
compared, known or not. `HashSet<T>` has `==` when `T: Eq`. Fits exactly: comparing depends on
the kind of value, never on whether it is known.

**Haskell.** Same as Rust, with the `Eq` class.

**Zig.** Structs cannot be compared with `==` (use `std.meta.eql`); `type` values can.

**CUE.** Compares structs by unification (`a & b` either works or fails), not `==`; `==` is for
scalar values.

**Lean.** `DecidableEq` must be given (or derived) for a structure; a value being a closed term
known to the kernel does not give it one.

### 5. Options

**Option A: `eq` belongs to kinds of value; being known changes nothing (recommended).**
Numbers, texts, Bools, lists, tags and *set values* (meaning 2) have `eq`. A struct has `eq` only
if it gives one, whether it is known or not. `point == point` does not build. `trip == metres`
does not build. `set point == set point` builds and is `true` (two set values with the same one
member).

- Book: section 9's sentence names "set values", and says that a known struct is still a struct.
- Compiler: already does this for structs. Remove the "wide name compares as a set" path
  (question 1).
- Note: `set p == set q` compares `p` and `q` as members, i.e. "is it the same value", the
  identity `&` uses. For quantities, `set trip == set metres` is `false` (different units),
  which is correct as identity and different from "the same length". This does not let a program
  slip around a missing `eq`: it answers a different question.

**Option B: a known struct has `eq` by identity.** `point == point` is `true`. Then whether `==`
builds depends on what is known: static and dynamic differ. And `trip == metres` builds, against
section 11's whole point. A special case.

**Option C: every struct has `eq` by identity, like Python.** Uniform, and static equals dynamic.
But section 11's design (no `==` on quantities, because exact equality of converted amounts is a
trap) would need an explicit way to *remove* `eq`, which the language does not have (a field
cannot be taken away; question 2's rule makes a struct with an empty field empty). It also
contradicts section 9's "a struct has neither until it gives them".

### 6. Recommendation

Option A. Being known is about the compiler's knowledge; `eq` is about the kind of value. The
two must not mix, or giving a value earlier changes what a program means.

Book wording, section 9, replacing "Numbers, text, Bools, lists, tags and sets have `eq`
already. … two structs cannot be compared until one says how.":

> Numbers, text, Bools, lists, tags and set values (section 2) have `eq` already. Numbers, text,
> Bools and lists have `cmp`. A struct has neither until it gives them, so two structs cannot be
> compared until one says how. This does not depend on what is known: `point: { x: 3, y: 4 }`
> is known, but its value is a struct, so `point == point` does not build. What the compiler
> knows about a value is a set, but that set is not the value.

Section 11's last line ("And `trip == metres` does not build at all: a quantity has no `eq`.")
stays as it is.

### 7. What it would take to build

Nothing for structs (already so). The only change is removing the wide-name path in comparisons
(question 1) and giving set values `eq` (question 10). Small.

---

## Question 36. Which sets can be listed (walked and counted)?

### 1. In one sentence

Which sets can a program walk with `for` and count with `len`, given that today only a set made
with `in` from a finite list can, while `"a" | "b"`, the same set, cannot?

### 2. Background, from zero

**`in` and lists.** `in xs` is the set of the members of the list `xs`:

```
Vowel:  in ["a", "e", "i", "o", "u"];     // one of the five texts
```

**`for` walks a list.** `[x * 2 for x in [3, 1, 2]]` is `[6, 2, 4]`.

**`len`.** A list has a `len`, the number of members. A text has a `len`, its number of
characters.

**Listing a set.** Section 8 says a set made with `in` from a list that ends "can be listed":
`for` walks it, each member once, in the order the members first come in the list, and its `len`
counts its members:

```
seen:  in ["ann", "bo", "ann"];     // "ann" | "bo"
count: seen.len;                    // 2
```

Section 10 uses this for data, a set of user names with `len` and `is`.

**Sets do not remember how they were built.** Section 3: `Int8 | Int16` is the same set as
`Int16`. And section 1: two things with the same definition are the same thing.

### 3. The problem

Three problems, the first of which is a contradiction you can run.

**The same set answers `len` two ways.**

```
> xs: in ["a", "b"];
> xs.len
2                                  // number of members
> ys: "a" | "b";
> ys.len
1                                  // length of the text "a" or "b"
> zs: "ab" | "c";
> zs.len
zs.len, where zs: "ab" | "c"       // 2 or 1: the length of a text not known yet
```

`xs` and `ys` are the same set. But `xs.len` reads a property of the *set*, and `ys.len` a
property of a *member*. This is question 1's mix-up: `seen: in [...]` says `seen` is *one of*
the names (that is what `Vowel: in [...]` means), so `seen.len` should be the length of that one
name. Section 8 reads it as the set instead.

**Order.** Walking a set "in the order the members first come in the list" means
`in ["b", "a"]` and `in ["a", "b"]`, the same set, walk in different orders. A list made by
walking them, `[s for s in …]`, would differ. Two equal things giving different results breaks
section 1's "two things with the same definition are the same thing" (and is a bug magnet:
replacing a set by an equal one changes the output).

**What survives `&` and `|`.** Built: only sets made with `in` can be listed, so
`(in xs) & Str` cannot, though it is a part of a finite set.

Your comment: "sets that have some property that makes it iterable can be listed." That fits the
language well: listing should be a *field*, present when the set has it, like any other
property.

### 4. What other languages do

**Python.** Any `set` can be iterated, in an order that depends on hashes: not the order of
insertion, and not something to rely on. Python accepts that two equal sets may iterate
differently.

```python
{"b", "a"} == {"a", "b"}      # True
list({"b", "a"})              # order not specified
sorted({"b", "a"})            # ["a", "b"]: needs the members to compare
```

Does not fit: a pure language cannot let equal values give different results.

**Rust.** `HashSet` iterates in an arbitrary order; `BTreeSet` in sorted order and needs `Ord`.
Fits as a model: a sorted order is the one order that depends only on the set.

**Haskell.** `Data.Set.toList` gives the members in ascending order and requires `Ord`. Same
reason: purity.

**Lean.** `Finset.toList` exists but is *noncomputable*: a finite set has no canonical order, so
a program cannot be given one without a choice. `Finset.sort` needs a total order and gives a
list. The cleanest statement of the problem: a finite set can be counted (`Finset.card`) without
an order, but listed only with one.

**SQL.** Rows of a table have no order; `ORDER BY` is needed to get one. `COUNT(DISTINCT x)`
needs only equality.

**CUE.** Has no sets as data; lists only.

### 5. Options

**Option A: only sets made with `in` from a finite list (built today).** Keeps the contradiction
above, depends on how the set was written, and walks equal sets in different orders.

**Option B: any finite set of known values can be listed.** `"a" | "b"` gets `len` 2. But then
`5`, a set of one, has `len` 1, and `"ab"`, a known text, has `len`… 1 or 2? A known value would
have to answer both as a value and as a set. Not workable without a mark saying "this is a set".

**Option C: a set value has `len` and `members` when it has the property (recommended).** With
question 1's notation (`set p` is the set `p` as one value), listing belongs to set values only:

- A set value has `len` when the compiler knows its members are finitely many: it was written as
  values (`set ("a" | "b")`), made with `in` from a list that ends (`set in names`), is a range of
  whole numbers (`set Int8`), or is the part of such a set that is also in another
  (`set (in names & r"a.*")`), or the union of two such.
- It has `members`, a list of them in the order of their `cmp`, when every two of them also
  compare (no `Unordered`). That order depends only on the set, so equal sets list the same way.
- `for` walks lists only. A set is walked through its `members`: `[s.upper for s in seen.members]`.
- `"ann" is in users` asks membership of a set value, quickly (a `BTreeSet`/`HashSet` store).
- A set value of tags or of structs without `cmp` has `len` (counting needs only `eq`) but no
  `members`.
- `seen: in [...]` (no `set`) stays what `Vowel` is: one of the members. `seen.len` is then the
  length of one text, as for any text.
- What is "known to be finitely many" is as strong as the compiler's checks, as for `match`
  (section 16). Two equal sets, one written so the compiler sees it is finite and one not
  (`set ("a" | "b")` and `set r"a|b"`), may differ in having `len`. That is the usual rule "what
  is looked at is what is known" (section 6), not a property of the set.

**Option D: as C, but `members` in order of first appearance.** Keeps today's order. Breaks
"equal things give equal results"; rejected for that reason.

### 6. Recommendation

Option C. It is your "property that makes it iterable": `len` and `members` are fields a set
value has or does not have, `for` stays "walks a list", and the order is the set's own.

Book wording, section 8, replacing the paragraph from "Most sets are only ever asked…" through
`count: seen.len;`:

> Most sets are only ever asked whether something fits. To count or list a set, hold it as a
> value with `set` (section 2, "Sets as values"). A set value has `len` when the compiler knows
> its members are finitely many: when it is written as values, made with `in` from a list that
> ends, a range of whole numbers, or a part or a union of such sets. It has `members`, a list of
> its members in the order of their `cmp` (section 9), when every two of them also compare.
> `for` walks a list, so a set is walked through its `members`:
>
> ```
> seen:  set in ["bo", "ann", "bo"];          // the set of two texts, as one value
> count: seen.len;                            // 2
> loud:  [s.upper for s in seen.members];     // ["ANN", "BO"]
> ```
>
> The order is the set's own: two equal sets list the same way, however they were written.
> Without `set`, `in ["bo", "ann", "bo"]` is one of the names, as `Vowel` is one of the vowels,
> and its `len` is the length of that name.

Section 8, the endless-list paragraph: "Asking whether something fits a set made from an endless
list walks the list until it finds the value, and never ends when the value is not there. Such a
set has no `len` and no `members`."

Section 7, first paragraph: "`xs` must be known to be a list. A set is walked through its
`members` (section 8)."

Section 10, table "What a value already has", replacing the last row:

> | a set value | `eq`, and `len` and `members` when its members are known (section 8) |

Section 10, "A set you hold as data":

> A **set you hold as data**, such as the users seen so far, is a set value (section 2):
>
> ```
> names: ["ann", "bo", "ann"];
> users: set in names;                 // the set of "ann" and "bo", as one value
> known: "ann" is in users;            // true
> count: users.len;                    // 2
> ```
>
> It is the same kind of thing as the sets of section 1, which say what a name could be: a set
> of names is a set, whether it is used as a type or held as data. `in users` is a name's type;
> `users` itself is the data. The library keeps it in a `BTreeSet` when its members compare,
> and a `HashSet` otherwise (see "Stores" above), which answer `is in` and `len` quickly.

Section 10, stores table row:

> | set values with finitely many members | a `BTreeSet`, or a `HashSet` when the members do not compare | whether a value is in it, `len`, `members` |

Section 16: drop "Built: only sets made with `in` can be listed" if it is mentioned there.

### 7. What it would take to build

- `len` and `members` as fields of a set value, provided by the compiler (the language cannot
  list a set any other way; this replaces today's special "listed set" form). Medium-small.
- Sorting at run time for data sets: use a `BTreeSet` store, which keeps members sorted.
- The current "walk in order of first appearance" code becomes "sort by `cmp`".
- Risk: sets of structs whose `cmp` is user-written must be sorted with that `cmp`, which is
  evaluated like any other field.

---

## Question 26. Comparing a value that could be anything with a bound

### 1. In one sentence

When a value could be anything (`_`), may a pattern such as `< 0` test it, and if so, by what
rule, given that the compiler today keeps a hidden run-time check "is it a number, and does it
compare so"?

### 2. Background, from zero

**Bounds read `cmp`.** `a < b` reads the field `cmp` of each side (section 9), which answers
`Less`, `Same`, `Greater` or `Unordered`. Numbers, texts, Bools and lists have `cmp`; tags and
structs do not, unless a struct gives one. The pattern `< 0` is the set of values that compare
`Less` with 0, and "reads the same fields" (section 9).

**A field can be read only when the value is known to have it** (section 3).

**`_` values.** A field `{ v: _ }` may be anything. While the program runs, such a value
"carries what it is, so that a `match` can ask" (section 6): the generated Rust stores which kind
it is (a number, a text, a tag, …) next to it.

**`&` on patterns** is "in both". `Rational & > 0` is the exact numbers above zero. Section 11's
`Unit` uses `scale: Rational & > 0`.

**`is`.** `x is P` is `true` when `x` is in the set `P`, `false` otherwise.

### 3. The problem

Strictly, `match v { < 0 => … }` on a `v` that may be anything should not build: `v` is not
known to have `cmp`. The compiler builds it anyway, with a run-time test "is it a number, a text
or a list, and does it compare so". This is an exception, and its edges are uneven:

```
> tag Leaf;
> g: { v: _, s: match v { < 0 => "neg", _ => "other" } };     // builds
> (g & { v: -3 }).s
"neg"
> (g & { v: "a" }).s
"other"
> (g & { v: Leaf }).s
error E-NO-FIELD: a tag is not known to have the field `cmp` …     // refused once known
> (g & { v: { x: 1 } }).s
error E-NO-FIELD: this struct is not known to have the field `cmp` …
> "x" is > 0
false
> "x" < 0
never
> Leaf is > 0
error E-NO-FIELD: a tag is not known to have the field `cmp` …
> Unit: { scale: Rational & > 0 };
> Unit & { scale: Leaf }
never                              // the same question, answered "no" here …
> k: { p: _, ok: p is (Rational & > 0) };
> (k & { p: Leaf }).ok
error E-NO-FIELD: a tag is not known to have the field `cmp` …  // … and refused here
```

So a definition builds while the value is open, and then the same definition refuses some
values once they are known. That is static and dynamic disagreeing.

Your comment: "all Rational have cmp, right? could we require that and then it would work at
runtime? Not sure if it's a problem." Yes: every `Rational` (and every member of `Numeric`, and
every text) has `cmp`. Requiring that the value be *known* to have `cmp` is the clean rule. The
one thing needed to keep `Rational & > 0` working on a value of unknown kind is to say how `&`
asks its two sides: while asking `> 0`, the value is known to be a `Rational`, because the other
side said so. That is the same thing a `match` arm does, so it is not a new rule.

### 4. What other languages do

**Python.** `x < 0` on a text raises `TypeError` at run time. Code checks first:
`isinstance(x, (int, float)) and x < 0`, which is the "`&` gives the knowledge" pattern written
by hand with short-circuit `and`.

**Rust.** `x < 0` needs `PartialOrd` known statically. On a `dyn Any`, you downcast first
(`if let Some(n) = x.downcast_ref::<i32>() { *n < 0 }`). Requiring knowledge first.

**TypeScript.** `(x as unknown) < 0` is a compile error; after `typeof x === "number"` it is
allowed. TypeScript's narrowing through `&&` is exactly "the left side's test is known on the
right": `typeof x === "number" && x < 0` builds.

**CUE.** `"a" & <0` is an error (bottom): a bound only applies to numbers, and a text does not
unify with it. `number & <0` is the usual way to write it.

**JSON Schema.** The opposite choice: `"minimum": 0` applies only to numbers, and a text
*passes* it. This shows that "a bound ignores values it cannot ask" is a real option, and also
why it is surprising (a schema with only `minimum` accepts `"hello"`).

### 5. Options

**Option A: keep the run-time exception.** Builds on `_`. Keeps the uneven edges above (open
builds, known refuses). A special case in the compiler that the book does not state.

**Option B: a bound asks only values known to have `cmp`; `&` passes knowledge (recommended).**

- `match v { < 0 => … }` on `v: _` does not build: "narrow it with a `match` first", as for
  regexes. `match v { n & Numeric => …, _ => … }` and then `< 0` on `n`.
- `Rational & > 0` works on any value: the value is asked "are you a `Rational`?" (a kind test,
  which every value can answer, since a value as wide as `_` carries its kind), and only then
  `> 0`. If no side of an `&` gives the knowledge (`> 0 & r"a"`), it does not build.
- `Leaf is > 0`: refused (a tag has no `cmp`), at compile time, whether `Leaf` is known or
  arrives later. Static and dynamic agree.
- `"x" is > 0`: a text has `cmp`; it answers `NotMine` for a number, as does 0, so the
  comparison has no answer and `"x"` is not in the set: `false`. (`"x" < 0` itself is `never`,
  as section 9 says for both sides answering `NotMine`.)
- `Unit & { scale: Leaf }`: `Leaf` is not a `Rational`, so it is not in `Rational & > 0`; the
  struct is `never`. `p is (Rational & > 0)` with `p` a tag is `false`, not an error.
- Compiler: remove the exception; teach the membership test of `&` to use one side's answer as
  knowledge for the other. The run-time code is then "kind test, then compare", the same code as
  today, but now it follows from the definitions.

**Option C: a bound's set holds only values that have `cmp` and compare so; any value may be
asked.** The pure set reading: `Leaf is < 0` is `false`, `match v { < 0 => … }` on `_` builds
with a run-time "has `cmp`?" test. Consistent, and close to JSON Schema. But then
`n is < 4` and `n < 4` disagree for every value without `cmp` (one `false`, the other refused),
and "has `cmp`" becomes a run-time question about fields, which the language otherwise never
asks of numbers and texts (they are not structs, so `{ cmp: _ }` cannot test them). It also
hides mistakes: comparing a tag with 0 is almost always a bug.

### 6. Recommendation

Option B. It is your suggestion made precise: require that the value is known to have `cmp`,
and let `&` supply that knowledge, so `Rational & > 0` works and nothing is special.

Book wording, section 9, after "The patterns `== a`, `< 0` and the rest read the same fields.":

> A bound asks only about a value known to have the field it reads, as a regex asks only about a
> value known to be a text (section 2). On a value that may be anything, narrow it first, with
> a `match` or with `&`: a value is in `p & q` when it is in both, and while one side is asked,
> the value is known to be in the other. So `Rational & > 0` can be asked of anything: a value
> that is not a `Rational` is not in it, and one that is is compared with 0. `> 0` alone, asked
> of a value that may be a tag, does not build.

And section 5's "`small: n is < 4; // the same as n < 4`" becomes "`// the same as n < 4, for a
number`".

### 7. What it would take to build

- Remove the wide-value branch in the compiler's bound test.
- Membership in `p & q`: try the sides in an order where each question is allowed, passing what
  the first side established. The compiler already narrows values in `match` arms; this reuses
  it. Small to medium.
- Risk: programs that relied on `< 0` over `_` (none in the book) now need a `match`.

---

## Question 22. Reserved field names, and the book's own `{ abs: _ }`

### 1. In one sentence

Which field names may a struct not use, given that the book reserves every library field name
(including number-only ones like `abs`) and then writes `{ abs: _ }` itself?

### 2. Background, from zero

**Library fields.** Values already have some fields: a number has `abs`, `floor`, …; a text has
`trim`, `upper`, …; a list has `sum`, `min`, …; every value has `type` and `graph`; every struct
has `fields` and `keys` (section 10's table).

**Reserved.** Section 10: "no struct of yours may have a field called `type`, `min`, `fields` or
any other of them." The operator fields (`add`, `eq`, `cmp`, …, `repr`, `display`) are free: a
struct may give them.

**Numbers are not structs.** Section 10: "`3` is not in `{ abs: _ }`, and `{}` is every struct,
not everything." `{ abs: _ }` is every struct that has a field `abs`.

### 3. The problem

The book's example uses a reserved name. The compiler refuses a reserved name only when the field
is narrowed:

```
> 3 is { abs: _ }
false
> s: { abs: 3 };
error E-RESERVED: `abs` is a field every value already has (section 10), and no struct may have a field of that name
```

But the refusal message is not even true: `abs` is a field every *number* has, not every value.
A struct cannot clash with a number's field, because a struct is never a number. Reserving `abs`,
`trim`, `upper` for structs protects nothing, and forbids useful things: a `Vec2` would like an
`abs` (its length), a quantity would like `abs` (section 11 writes `gap.amount.abs`, where
`gap.abs` would read better).

A real clash exists only for names that structs themselves already have: `type`, `graph`
(every value), `fields`, `keys` (every struct). And list fields (`sum`, `min`, …) are pieces of
the library's definition of `List`, so a list that also says `min: 5` is just narrowed twice; the
two must agree, or it is `never`, by the ordinary rule.

### 4. What other languages do

**JavaScript.** Own properties shadow inherited ones, so an object with its own `hasOwnProperty`
field breaks code that calls `obj.hasOwnProperty(…)`. This is the classic clash that reserving
protects against, and it only matters for names the object itself inherits.

**Python.** Dunder names (`__eq__`) are reserved by convention; any other attribute name is
free, and `abs` is a builtin applied to anything with `__abs__`, so a class *gives* `abs` by
defining `__abs__`, like this language's operator fields.

**Rust.** Fields and methods are separate namespaces; a struct may have a field `len` and a
method `len`. Not available here, since a field and a library field are the same kind of thing.

**CUE.** No reserved field names; definitions use `#` to keep their names apart.

### 5. Options

**Option A: keep the build's rule** (reserved names refused only when narrowed). Lets
`{ abs: _ }` through on a technicality, and still refuses `{ abs: 3 }` for no reason.

**Option B: change the example**, e.g. `3` is not in `{ x: _ }`. Leaves the over-wide
reservation.

**Option C: reserve only what structs already have (recommended).** Reserved for structs:
`type`, `graph`, `fields`, `keys`. Every other name is free. `abs`, `trim`, … belong to numbers
and texts and never meet a struct. `first`, `rest`, `len` stay what makes a struct a list. List
library fields on a list are narrowed like any field.

**Option D: reserve nothing.** Even `type` would be narrowed: `{ type: "circle" }` would be a
struct whose `type` is both "what the compiler knows" and `"circle"`, so `never`. Uniform, but
the error would show up far from the cause; a clear refusal is kinder for four names.

### 6. Recommendation

Option C. The example `3` is not in `{ abs: _ }` then says exactly what it means to say.

Book wording, section 10, replacing the "reserved" paragraph:

> A struct has `type`, `graph`, `fields` and `keys` already, so no struct of yours may have a
> field of those names. Other names are free: a number's `abs` and a text's `trim` never meet a
> struct, so a struct may have an `abs` of its own. A struct that is a list has the list's fields
> (`sum`, `min`, …) from the definition of `List`; giving one of them again narrows it like any
> field. `first`, `rest` and `len` are what make a struct a list, and `next` belongs to Rust
> (section 12).

One drawback to flag: `type` is a common field name in data from outside (JSON objects with
`"type": "circle"`). Keeping `type` reserved means such data must be renamed when it comes in.
That is a question about the name of the compiler's `type` field, not about this rule.

### 7. What it would take to build

Shrink the reserved list in the compiler and the error message. Tiny.

---

## Question 8. What is a field name as a value?

### 1. In one sentence

When a program handles field names as data (walking a struct's fields, building a map), what
kind of value is a name: a text, a number, or something of its own, and is `.x` the text `"x"`?

### 2. Background, from zero

**Fields as pairs.** `point.fields` is a list of `[name, value]` pairs; `point.keys` the names
alone. A `for` in braces makes a struct from such pairs (section 7):

```
point: { x: 3, y: 4 };
twice: { [k, v * 2] for [k, v] in point.fields };     // { x: 6, y: 8 }
```

**Maps.** A map is a struct whose names arrive while the program runs, made from pairs, read
with `get & { from: m, at: name }` (section 10).

**`.x`.** Section 7: "`.x` on its own is a field name as a value."

**Number names.** Section 10: "Names that are numbers come first, in order, then the others in
alphabetical order", so a name can be a number.

### 3. The problem

The book never says what kind of value a name is. The compiler treats names as texts, and quietly
turns a text that spells a number into a number:

```
> .x == "x"
true
> .x.upper
"X"
> point.keys
["x", "y"]
> m: { [k, 1] for k in ["0", "2"] };
> m.keys
[0, 2]                                  // given texts, got numbers
> o: { [k, 1] for k in [0, "0"] };
> o
{ 0: 1 }                                // 0 and "0" are one name
```

So a name is neither simply a text nor simply a number: `"0"` goes in and `0` comes out. A
program that walks `m.keys` and reads `.upper` of each would fail on what it put in as texts.

### 4. What other languages do

**JavaScript.** Property keys are strings; `o[0]` and `o["0"]` are the same key, and
`Object.keys({0: 1})` is `["0"]`: numbers are turned into texts, and the result is a text.
Integer-like keys are listed first, in numeric order, which is exactly the book's `keys` order.

**CUE, JSON, Nix, Jsonnet.** Field labels are texts; `"x": 1` and `x: 1` are the same field.

**Python.** Attribute names are texts (`getattr(o, "x")`); dict keys are any hashable value,
and `1` and `"1"` are different keys.

**Clojure / Elixir.** Keywords `:x` (atoms) are their own kind of value, different from `"x"`.

**Rust.** Field names are identifiers, not values; tuple fields are `.0`, `.1`.

### 5. Options

**Option A: a name is a text (recommended).** `keys` gives texts. A number written as a name,
`{ 0: a }` or a pair `[0, a]`, is the text of its digits, as in JavaScript and CUE, so `0` and
`"0"` are one name and `keys` gives `"0"`. `.x` is dropped: it is one more way to write the text
`"x"`, and the book uses it only in one sentence. Ordering of `keys` stays: names that spell a
whole number first, by value, then the others alphabetically.

**Option A′: as A, but keep `.x` as short for `"x"`.** Harmless sugar, but it suggests a
difference that is not there.

**Option B: a name is a text or a whole number, kept apart.** `0` and `"0"` are two names. Then
`{ [0, a], ["0", b] }` has two fields that print the same way, and Rust forms (field names) need
mangling.

**Option C: a name is its own kind of value** (like a keyword). `.x` is a name, not a text.
Then maps from texts (`get & { at: user_id }` with a text id) need a conversion in every lookup,
and the language gets one more kind of value. Against the "minimal" principle.

### 6. Recommendation

Option A: one kind (texts), no conversion hidden in `keys`, and the number-to-text rule stated
once in the book.

Book wording, section 7, replacing "`.x` on its own is a field name as a value.":

> A field's name, as a value, is a text: `point.keys` is `["x", "y"]`. A name written as a whole
> number, as in `{ 0: "a" }` or a pair `[0, "a"]`, is the text of its digits, so `0` and `"0"`
> name the same field.

Section 10, `keys`: "Names that spell a whole number come first, in order of the number, then
the others in alphabetical order."

### 7. What it would take to build

`keys`/`fields` give texts instead of turning `"0"` into `0`; the parser drops `.x` as a value.
Small. Risk: Rust forms of number-named fields (a struct field cannot be called `0` in Rust);
the compiler already handles this for maps.

---

## Question 34, first point. `3 is r"a"`: `false`, or refused?

### 1. In one sentence

When a regex is asked about a value known not to be a text, such as the number 3, should the
answer be `false` or should the program not build?

### 2. Background, from zero

**Regexes are sets of texts.** `r"[a-z]+"` is every text the regex matches, the whole text
(section 2). It is used like any set: `Word: Str & r"[a-z]+"`, in `match` arms, after `is`.

**The book's rule.** Section 2: a regex, "like a bound, which reads the `cmp` of what it is asked
about, asks only about something known to be a text: on a value that might be something else,
narrow it with a `match` first."

**`is`.** `x is P` is `true` when `x` is in `P`, else `false`.

### 3. The problem

The open question says `3 is r"a"` gives `false`. The current build refuses it, and refuses even
when another side of `&` rules the number out, while a bound on a number of the wrong kind gives
`false`:

```
> 3 is r"a"
error E-NOT-TEXT: a regex asks only about something known to be a text: narrow this with a `match` first
> 3 is (Str & r"a")
error E-NOT-TEXT: …                   // Str already says "no"
> 3 is "a"
false
> 3 is > "a"
false
```

The rules for regexes and bounds should be the same rule, since the book says they are alike.

### 4. What other languages do

**Python.** `re.fullmatch("a", 3)` raises `TypeError`: refused (at run time).
**TypeScript.** `/a/.test(3)` does not type-check (needs a string).
**CUE.** `3 & =~"a"` is an error: a regex constraint applies to texts only.
**JSON Schema.** `"pattern"` ignores non-texts, so `3` passes: the "false/ignore" family.

### 5. Options

**Option A: refuse, unless `&` gives the knowledge (recommended).** Same rule as recommended for
bounds: a regex asks only about a value known to be a text; inside `p & q`, while one side is
asked, the value is known to be in the other. So `3 is r"a"` does not build; `3 is (Str & r"a")`
is `false` (`Str` answers first); `v is (Str & r"a")` works for `v: _`. `3 is "a"` stays `false`:
a value written out is asked by sameness, which any value can answer.

**Option B: `false`.** The pure set reading: 3 is not a text that matches, so it is not in the
set. Consistent with itself, but then regexes and bounds follow a different rule from
everything else that "reads" a value, and the book's sentence goes.

### 6. Recommendation

Option A, so that regexes and bounds follow one rule (see the recommendation for question 26).
The book's sentence in section 2 stays, with one addition:

> A regex is a set of texts, as a bound is a set of numbers. Like a bound, which reads the `cmp`
> of what it is asked about (section 9), it asks only about something known to be a text: on a
> value that might be something else, narrow it with a `match` first, or with `&`:
> `Str & r"[a-z]+"` can be asked of anything.

### 7. What it would take to build

The refusal exists; add the `&` order (shared with question 26) so `3 is (Str & r"a")` is
`false`. Small.

# D. Lists, stores and the Rust boundary

Questions covered: 28 (with the `counter` point of 11), 11, 6, 18, 39, 29, 42, 31 (list-type
point), 25, 32.

Every result marked "today" below was produced by running the compiler in a copy of the
repository (`work-rust/`), either through `graph_compiler::book::compile_book` (`show` and
`type_of` on a path) or by printing the Rust that `graph!` generates.

## Recommendations at a glance

| Question | Recommendation |
| --- | --- |
| 28 | The Rust type of everything that crosses into or out of Rust is written in the program: it is the store of the named set the field is *said* to be in (`total: Int64 & …`). The library gives those stores with `extern` lines (`extern Int64 = i64;`). The compiler never picks a Rust integer from a proven range. That the proven value fits is the ordinary "a needed value may not be empty" check. |
| 11 | `%` follows Rust (`-7 % 2` is `-1`). `counter` must bring `total` into `Int64` itself (`wrap`). Inputs keep their value; `clicks` resets because `next` says so (`next: { clicks: [] }`). A value read from a source is in the set the program says the source's members are in; if it says nothing, the source cannot be given by Rust. |
| 39 | Re-analysed as an open comparison (below): the type's owning crate derives a graph-std "shape" trait (`#[derive(graph_std::Store)]`, like serde/prost derives); the program writes only `export Node = graph_html::Node;` and reads every store through the shape traits. |
| 29 | A field called `add` is an ordinary field; drop the rule that it is never an input. A bound that the Rust type guarantees (a pool of 4) is assumed, checked once by a constant assertion; anything else is tested when the value is given. |
| 42 | `[].sum` is `0` (exact), written in the library; float lists get `Float64 \| 0`, and `xs.sum + 0.0` is the idiom when a `Float64` is needed. Quick Rust versions of `split`, `join` and the rest are stores of those sets, named with `extern`, the same mechanism as `VecList` answering `len`. |
| 31 | One Rust list type at the edge: a Rust function's list result is the store of the set its signature states, `graph_std::VecList`. |
| 32 | Built choices stand; change the book's `km_per_h` to what the compiler can write. |

---

## 0. The Rust boundary as one design

This section is the frame for every question below. Each question section restates what it
needs, so this can be skipped, but it shows how the answers fit together.

### What "the Rust boundary" is

A program in this language lives inside a Rust crate, in `graph! { … }`. Rust code talks to
it. Some values go from Rust into the program, some come back out:

```
scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
```

```rust
let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });   // Rust gives a and b
let s = g.settle();                                       // the program works
println!("{}", s.double());                               // Rust reads double
```

- An **input** is a field nothing in the program decides and something needs (`a`, `b`).
- An **output** is a computed field Rust can read (`double`, `triple`).
- **`settle`** is the Rust method that brings the outputs up to date after inputs changed.
- A **store** is the Rust type that holds the values of a set: `f64` for `Float64`, a Rust
  `struct` for a struct, `graph_std::VecList<T>` (a `Vec`) for a list.
- **`extern Name = rust::Path;`** says which Rust type is the store of the set `Name`.

Every value that crosses has to be a definite Rust type: Rust has no "integer of whatever size
the compiler proved". So the question for every crossing value is: who chooses that Rust
type, and how do we know the value fits in it?

### What happens today

The compiler picks. For

```
t: { a: Int32, b: a + 1, c: Int8 & > 0, d: c, e: c * 300,
     xs: [Int32 for _ in Finite], s: xs.sum };
```

the generated Rust is (today):

```rust
pub struct TInputs { pub a: i32, pub c: i32, pub xs: graph_std::VecList<i32>, … }
pub fn b(&self) -> &i64     // a + 1 may be 2^31, so it chose i64
pub fn d(&self) -> &i32     // d is 1..=127; it chose i32
pub fn e(&self) -> &i32     // 300..=38100
pub fn s(&self) -> &i128    // a sum of up to 2^63 Int32s
```

Note `c: Int8 & > 0` arrives as an `i32`, not an `i8`. That is because the set `Int8 & > 0`
is the numbers 1 to 127, and a set does not remember how it was written (book section 3:
"`Int8 | Int16` is the same set as `Int16`"). The compiler sees 1..=127 and picks its
smallest default, `i32`. If someone later proves a tighter bound, or loosens one, the Rust
type of an output can change, and Rust code that reads it stops compiling.

The designer's comment on question 28: "The output has to be a rust type you explicitly
list, so it has to be something that fits into a normal type. Whatever size the compiler
proves has to fit into that."

### The recommended design, in six rules

1. **Every Rust type at the boundary is a store, and stores are named with `extern`.** The
   table in section 12 ("`Int32` becomes `i32`") stops being compiler knowledge and becomes
   lines of the library, like the `extern List = graph_std::VecList;` line that is already
   there:

   ```
   extern Int8    = i8;     extern UInt8  = u8;     …
   extern Int64   = i64;    extern UInt64 = u64;
   extern Float32 = f32;    extern Float64 = f64;
   extern Bool    = bool;   extern Str    = graph_std::Str;
   extern List    = graph_std::VecList<_>;
   ```

2. **A value is kept by the store of the set it is said to be in.** This is section 10's
   existing rule ("A field is kept by the store of the set it is said to be in"), used for
   every value, not just lists. "Said to be in" is about what is written: `total: Int64 & …`
   says `Int64`; `d: c` says whatever `c` says; `x: (format & { … }).value` says what the
   library says `format`'s `value` is (`Str`). When nothing is said, and the known set is
   exactly a set that has a store (a float product is exactly `Float64`, a comparison is
   exactly `Bool`), that store is used. Otherwise the value has no Rust form.

3. **That the value fits is ordinary narrowing.** `total: Int64 & (count + clicks.len * step)`
   is the set of values in both. If the compiler cannot show that the sum is always in
   `Int64`, the field may be empty, and a field that may be empty does not build where its
   value is needed (sections 3 and 6). No new check exists: "whatever size the compiler
   proves has to fit" is the rule the book already has.

4. **What the Rust type guarantees is assumed; the rest is tested when given.** An `i8`
   cannot hold 300, so `Int8` needs no test. `Int8 & > 0` needs a test of `> 0`, and the
   setter returns a `Result` (section 12 already says this). A pool of 4 cannot hold 5, so
   `len: <= 4` needs no test.

5. **A store's limits are written in the language and checked against Rust once, when Rust
   compiles.** The pool's `64` and the set's `len: <= 64` are two statements of one fact; the
   generated code holds `const _: () = assert!(PoolVec::<Reading, 64>::MAX_LEN <= 64);`, so a
   mismatch is a Rust compile error, not a silent bug.

6. **The code that says how a Rust type keeps a set lives where Rust allows it**: in the
   crate that owns the Rust type, or the crate that owns the set (question 39).

What the programmer states, what the compiler works out, and what checks it:

| Thing | Stated by the programmer | Worked out by the compiler | Checked by |
| --- | --- | --- | --- |
| Rust type of an input or output | the named set the field is said to be in, and that set's `extern` store (the library gives the usual ones) | nothing | — |
| that a computed output fits its Rust type | — | the proven set of the value | narrowing: `Int64 & value` must not be empty |
| that a given value fits its set | — | which parts the Rust type already guarantees | the setter (returns `Result`) for the rest |
| a store's limit (pool size) | twice: in the set (`len: <= 64`) and in the Rust type (`PoolVec<_, 64>`) | — | a generated `const` assertion |
| which outputs exist | nothing extra: every computed field that has a Rust form | the list of them | a note lists computed fields with no Rust form |
| Rust names | nothing (section 12: no `export`) | `scale` becomes `Scale`, etc. | — |

This keeps section 12's "there is no `export`": nothing says which names Rust may see. What
the designer asks to be "explicitly listed" is the Rust *type*, and that is said with the
set, in the language's own words.

### How other systems draw this line

- **Rust itself, between crates**: types are nominal; a value of `u8` cannot appear where
  `i64` is expected without `From`/`TryFrom`. `i64::try_from(x)` is "test when given";
  `i64::from(x_u8)` is "the type guarantees it". The design above uses the same split.
- **PyO3 (Python to Rust)**: every exported Rust function states Rust parameter types; a
  Python `int` is converted with `FromPyObject`, and an int too big for `i64` raises
  `OverflowError` at the boundary. Same as rule 4.
- **wasm-bindgen**: `#[wasm_bindgen] pub fn f(x: u32) -> i64` states the types; `i64`
  becomes a JavaScript `BigInt` because that is the stated type, not because of the value.
- **Protocol Buffers / Cap'n Proto**: the schema says `int32` or `int64` for each field. The
  wire format is fixed by what is written, never by the values seen. That is rule 1.
- **Haskell FFI**: `foreign import ccall "sin" c_sin :: CDouble -> CDouble`. The foreign
  types (`CInt`, `CDouble`) are written; Haskell's `Integer` (unbounded, like this
  language's `Int`) cannot cross, and you convert with `fromIntegral` yourself.
- **Elm ports**: `port send : Int -> Cmd msg`. Ports are the only way out, every port has a
  stated type, and incoming JSON is decoded and checked at the port.
- **SQL**: a column is `INTEGER`, `BIGINT` or `NUMERIC(10,2)`; a `CHECK (x > 0)` is tested on
  insert. A value out of range is an error at the boundary, not a silent wrap.

All of them write the boundary type down, and none lets a proof or an inference choose it.
They differ only in where the writing goes (signature, schema, port). Here it goes on the
field, as a set, which the language already has.

---

## Question 28. Outputs whose size is not stated, and lists from Rust

### 1. In one sentence

When an output's value is a whole number whose size the compiler proved but nobody stated
(`b: a + 1`), what Rust type does Rust see: one the compiler picks, or one the program must
write, and how long may a list from Rust be?

### 2. Background, from zero

**Exact numbers.** A number in this language is exact: `Int` is every whole number, with no
size, and `2000000000 + 2000000000` is `4000000000`, never a wrapped-around negative. Sets
like `Int32` are the whole numbers that fit in 32 bits. Adding two `Int32`s gives an `Int`,
because the answer may not fit in 32 bits.

```
a: Int32;
b: a + 1;          // b is in Int & >= -2147483647 & <= 2147483648
```

The compiler keeps track of the range. Today, `type_of("t.b")` for the program in section 0
prints `Int & >= -2147483647 & <= 2147483648`.

**Rust needs a size.** Rust's integers are `i8`, `i16`, `i32`, `i64`, `i128` and the
unsigned ones. A value Rust reads must be one of them. `Int` with no bound fits none.

**A struct Rust runs.** A struct with fields still to give becomes a Rust type. Its given
fields are **inputs** (set by Rust), its computed fields are **outputs** (read by Rust after
`settle`). Example from the book, section 12:

```
counter: {
    clicks: [Int32 for _ in Finite],     // a list of any length
    step:   Int32,
    count:  Int64,
    total:  count + clicks.len * step,
    next:   { count: (wrap & { n: total, into: Int64 }).value },
    big:    next.count > 5,
};
```

`total` is an output. `count` is an `Int64`, `clicks.len` may be anything from 0 to about
2^63, and `step` is an `Int32`, so `total` can be far bigger than `Int64` allows.

**`wrap`** is a library struct: `(wrap & { n: 300, into: Int8 }).value` is `44`, the value
brought into `Int8` the way Rust's wrapping arithmetic does. `saturate` clamps instead.

**"Section 12 says there is no `export`."** In Rust you mark what other code may use with
`pub`. Section 12 says the language has no such mark: every name a program defines becomes a
Rust item. It also says "How a name looks in Rust is the compiler's choice, unless you fix it
with `extern`", and gives a table of defaults (`Int32` is `i32`, a list is a `Vec`).

### 3. The problem

Three concrete cases.

**Case A: the compiler chooses, and the choice moves.** In the program of section 0, `b`
comes out as `i64` and `d` (which is `1..=127`) as `i32`. If someone changes `a: Int32` to
`a: Int32 & < 1000`, `b` becomes `i32`, and Rust code that stored `s.b()` in an `i64`
variable stops compiling. The Rust interface depends on proofs, which the programmer does
not see.

**Case B: the value does not fit any Rust integer.** Section 8's

```
fact: { n: UInt8, value: Int & match n {
    0       => 1,
    m & > 0 => m * (fact & { n: m - 1 }).value,
} };
```

Today the compiler writes a note and no Rust item: "`fact`: E-UNBOUNDED: the output `value`
is in `Int in [-inf, +inf] | …`, which has no Rust form (narrow it to a sized set with a
`match`)". That is the right outcome, but the book does not say it.

**Case C: a hole found while checking this.** For the counter with
`next: { count: total }` (no `wrap`), the compiler builds, and the generated Rust is:

```rust
let total: i128 = (self.n_count as i128)
    + (((&self.p_clicks).len() as i64) as i128) * (self.p_step as i128);
…
self.n_count = (self.s48.clone().expect("output settled") as i64);   // silent wrap
```

`count` is said to be an `Int64`, `total` may be outside `Int64`, and Rust's `as i64`
silently cuts it. By sections 3 and 6 this should not build: a kept field's next value must
be in its set. Whatever is decided here, this should become an error.

**The length of a list from Rust.** `xs.len` of a list Rust gives is today taken to be below
2^63, because a Rust `Vec` cannot be longer. Nothing in the program says so. On a 32-bit
machine (the sensor case study is for small machines), a `Vec` is limited to 2^31, which is
smaller, so the assumption is safe but not stated anywhere.

### 4. What other languages do

- **Rust**: `let b = a + 1;` with `a: i32` is an `i32`, and overflows (panic in debug, wrap in
  release). The type is fixed by the operand types. To get more room you write
  `i64::from(a) + 1`. You always say the size.
- **Python**: integers are unbounded, like `Int`. At the Rust edge, PyO3 needs the Rust
  signature to say `i64`, and a value that does not fit raises `OverflowError` when crossing.
  Fits the model well: the size is stated at the edge, the check is at the edge.
- **Haskell**: `Integer` is unbounded, `Int64` is sized. `fromIntegral` converts and wraps
  silently, which is the trap of Case C. The FFI only accepts sized C types (`CLong`).
- **Protocol Buffers**: a field is `int32`, `int64` or `sint64`, written in the schema.
  The schema is the boundary; nothing is inferred.
- **SQL**: `total BIGINT` is stated; inserting a too-large value is an error, not a wrap.
- **Zig**: has arbitrary-width integers (`u7`, `i33`), and its compiler tracks
  comptime-known ranges, but a runtime value still has the width you wrote. A comptime value
  must "fit" the declared type, or it is a compile error: exactly rule 3 of section 0.
- **Ada**: `type Small is range 1 .. 127;` and the compiler picks the machine size. This
  is the "compiler picks from the range" option, and it works in Ada because the *name*
  `Small` is a stated type that other code uses; the range of an intermediate expression
  never becomes an interface.

The common thread: the boundary type is written, and a proven range is checked against it.

### 5. Options

**(a) The compiler picks the Rust type from the proven range (what is built).** Rule: "an
output is the smallest of `i32`, `i64`, `i128` (or `f64`, …) that holds its proven set."
- Nothing changes in book examples.
- The Rust interface changes when proofs change (Case A). The programmer cannot see from the
  program what Rust gets.
- An input written `Int8 & > 0` arrives as `i32` (a set has no memory of `Int8`).
- Against the designer's comment.

**(b) Every boundary value must be said to be in a named set that has a store (recommended).**
Rule: "A value that crosses to Rust is kept by the store of the set it is said to be in
(section 10). The library gives the stores of the sets of section 2 with `extern`
(`extern Int64 = i64;`). A field said to be in no set with a store, and whose known set is not
exactly one, has no Rust form: it is not an output." The fit check is the existing rule that
a value that may be empty does not build.
- `scale` is unchanged: the compiler knows `a * 2.0` to be in exactly `Float64` (it does not track
  float ranges), so `double` is kept by `f64` without saying so.
- `t.b: a + 1` is no longer an output. To read it from Rust: `b: Int64 & a + 1`. This
  builds, because the proven range is inside `Int64`.
- `counter.total` must be written with `wrap` or `saturate`; `Int64 & count + …` does not
  build, since the sum may not fit (Case C becomes an error, as it should).
- `fact` runs from Rust only with a bound the compiler can check, e.g. `n: UInt8 & <= 20`
  and `value: Int64 & match …` — and the prover must then bound a product that mentions
  itself, which it cannot do today, so in practice the program writes
  `(saturate & { n: …, into: Int64 }).value`.
- Input `c: Int8 & > 0` arrives as `i8`, and `> 0` is tested in the setter.
- Section 12's table of defaults becomes library lines. That removes compiler knowledge (the
  designer's "no magic" and "minimal provided fields").
- Interaction: the same rule chooses list stores (`Readings` in a pool) and number stores, so
  there is one rule, not two.
- Cost: book examples whose outputs are integer arithmetic need a set word. In the book, that
  is `counter.total` (already flagged), section 14's `samples.sum` (inside, not an output), and
  section 11's `pace` (its output is a `Float64`, fine).

**(c) An explicit list of outputs and their Rust types per struct**, e.g.
`extern counter { total: i64, big: bool };`. Rule: "only the names listed cross, with the
listed type".
- Closest to the designer's words "a rust type you explicitly list", and to Elm ports and
  wasm-bindgen.
- But it brings back `export` (section 12 says there is none), and it states each type
  twice: once as a set in the struct, once as a Rust type here. The two can disagree, which
  needs a check that is option (b)'s check anyway.
- Rust types written in the program (`i64`) are a second vocabulary for things the
  language already names (`Int64`).

**(d) Forbid `Int` outputs entirely; every output must be narrowed by a `match`.**
- Simple, but heavy: `b: a + 1` where `a: Int8` is obviously in `Int16`, and a `match`
  proving it is busywork. Option (b) gets the same safety with `Int16 &`.

**On the length of lists from Rust**, with any option:
- (i) Keep the built assumption (below 2^63) as an unwritten fact about `Vec`.
- (ii) Write it in the language, next to the store: the library's list store keeps
  `List & { len: <= 9223372036854775807 }`, and a generated `const` assertion checks the
  Rust store's maximum against it. This follows the book's own rule "a store's limits are
  part of its set". For a pool, the user already writes `len: <= 64`.

### 6. Recommendation

Option (b), with (ii) for list lengths. It is what the designer asked for, said in the
language's own terms: "a rust type you explicitly list" is the named set the field is said to
be in, and `extern Int64 = i64` makes that set a Rust type. "Whatever size the compiler
proves has to fit into that" is the narrowing rule the book already has. It keeps "there is no
`export`" true, because the choice is about *type*, not *visibility*.

How it fits section 12: section 12's defaults table becomes "the library's stores", and the
sentence "How a name looks in Rust is the compiler's choice, unless you fix it with `extern`"
becomes "How a name's *Rust item* is named and laid out is the compiler's choice; the Rust
*type* of every value that crosses is the store of the set it is said to be in."

Wording for section 12, "What the compiler makes":

> Every value that Rust gives or reads is kept by a store, and its Rust type is that store.
> The store is the one of the set the value is said to be in (section 10): `total: Int64 & …`
> is kept by the store of `Int64`, which the library names with `extern Int64 = i64;`. When
> nothing names a set, a value whose set is exactly one that has a store is kept by it: a
> float product is a `Float64`, a comparison a `Bool`. The compiler never chooses a size for
> you. That the value fits is ordinary narrowing: `Int64 & (count + clicks.len * step)` may be
> empty, so it does not build, and the program brings the sum into `Int64` itself, with
> `wrap`, `saturate` or a `match`. A computed field with no Rust form is used inside the
> program but is not an output; the compiler lists such fields in a note.
>
> A list that arrives from Rust is as long as its store can hold: the library's `Vec` store
> keeps lists with `len: <= 9223372036854775807`.

### 7. What it would take to build

- Medium. The lowering already chooses list stores by "said to be in" (that is how
  `Readings` gets its pool). Extend the same lookup to numbers, Bools and texts, and replace
  the range-to-integer table with the store of the named set.
- Add the library `extern` lines; the code generator must accept a primitive Rust type as a
  store (a trivial `Store` impl for `i64` exists in `graph-std/src/scalar.rs` already).
- Fix Case C: a kept field's next value, and any value put in a sized field, must be proven
  inside the field's set; `as i64` must never appear without that proof.
- Risk: some tests and examples that read integer outputs today need a set word. The
  remembered-proof machinery is unaffected.

---

## Question 11. Smaller points

The designer: "Q11 I have no idea what this is talking about." This section explains each
point from nothing. The five points are independent.

### Background for all five, from zero

**Settle.** A struct Rust runs is a little machine. Rust sets inputs, then calls `settle`,
and the program brings its outputs up to date. Then Rust reads the outputs. Then it may set
inputs again and settle again. Each `settle` is one step of the machine.

```
scale: { a: Float64, b: Float64, double: a * 2.0 };
```

```rust
let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
g.settle();            // double is 2.0
g.set_a(4.0);
g.settle();            // double is 8.0; b was not set again and is still 1.0
```

**Kept fields.** Sometimes the machine must remember something from one settle to the next,
like a running total. The language has no changing of values, so it says it this way: a field
`next` holds what some fields will be *at the next settle*.

```
tally: { add: Int32, count: Int64, next: { count: count + add } };
```

Rust gives `count` once, at the start. At each settle after that, `count` is what
`next.count` was at the settle before. `count` is a **kept field**.

**Sources.** A source is a field that looks like a map (a struct whose field names are only
known as the program runs), and whose entries Rust fills in only when the program asks.
Reading it uses the library's `get`:

```
UserProfile: { db: {}, user_id: Str,
    user: (get & { from: db, at: user_id }).value,   // a name, or the tag Missing
};
```

If `db` is a source, the program asks Rust for the entry `user_id`, Rust answers with
`provide_db(…)`, and until it has, `get` gives `Missing`.

### Point 11.1: `%` with negative numbers

**In one sentence.** Is `-7 % 2` equal to `-1` (Rust) or `1` (Python)?

**Background.** `%` is the remainder of a division. `7 % 2` is `1` everywhere. With a
negative number, there are two common conventions:

| | `-7 % 2` | `7 % -2` | rule |
| --- | --- | --- | --- |
| truncated (Rust `%`, C, Java) | `-1` | `1` | the remainder has the sign of the left side |
| floored (Python `%`, Haskell `mod`) | `1` | `-1` | the remainder has the sign of the right side |
| Euclidean (Rust `rem_euclid`) | `1` | `1` | the remainder is never negative |

**The problem.** Section 2 says "`a % b` is the remainder of two whole numbers" and stops.
Today the compiler gives `-7 % 2` = `-1` (checked in the REPL). The book's own examples
(`match n % 2 { 0 => …, _ => Odd }`, `x % 2: 0`) work either way. Code that tests for odd
with `x % 2: 1` fails on negative odd numbers under Rust's rule; code that wraps an index
with `(i - 1) % n` gives a negative index under Rust's rule.

**What other languages do.** Rust and C: truncated, plus `rem_euclid`. Python: floored.
Haskell: both, `rem` (truncated) and `mod` (floored). Lean: `Int.emod` (Euclidean) is `%`.

**Options.** (a) Rust's truncated rule for `%`, on exact numbers and floats alike. (b) A
mathematical rule (Euclidean) for exact numbers, Rust's for floats.

(a) keeps one meaning for the operator field `rem` across all kinds of number, and matches
the field's name and Rust. (b) is nicer arithmetic, but gives `%` two meanings depending on
the kind of number, which is a special case. A Euclidean remainder can be written in the
library in the language itself, so nothing is lost:

```
modulo: { n: Int, by: Int, value: ((n % by) + by.abs) % by.abs };
```

**Recommendation: (a).** Book wording for section 2: "`a % b` is `rem`, the remainder with the
sign of `a`, as in Rust: `-7 % 2` is `-1`." Nothing to build.

### Point 11.2: `counter`'s `total` is an `Int`

**In one sentence.** May an output be an exact `Int` whose size the compiler can bound, or
must the program bring it into a sized set?

This is question 28. With the recommendation there, `total` must be brought into `Int64` by
the program. The counter example becomes:

```
counter: {
    clicks: [Int32 for _ in Finite],
    step:   Int32,
    count:  Int64,
    total:  (wrap & { n: count + clicks.len * step, into: Int64 }).value,
    next:   { count: total, clicks: [] },
    big:    total > 5,
};
```

(`clicks: []` in `next` is point 11.3.) The compiler found that the book's current form, and
a form without `wrap`, silently cut an `i128` to `i64` in the generated Rust; see question
28, Case C.

### Point 11.3: does `clicks` reset after each settle?

**In one sentence.** If Rust sets the list input `clicks` once and then settles twice, does
the second settle see the same clicks again?

**Background.** In `counter`, `clicks` is "what happened since the last settle". Say Rust
sets `clicks` to `[1, 1]` and settles: `count` goes up by `2 * step`. Rust then settles again
without setting `clicks`.

**The problem.** Inputs keep their values between settles (that is how `scale` works: `b`
keeps its value when only `a` is set). So the second settle counts the same two clicks again,
which is wrong for something that means "since the last settle". Either Rust must remember to
set `clicks` to `[]` every time, or the program needs a way to say "this input empties after
each settle".

**What other systems do.** Elm: messages are events, delivered once, and the model is the
only memory; an event is never "still there". React: state persists, event handlers run
once per event. Spreadsheet cells: persist until edited. Hardware (a register with a clear):
an event register is explicitly cleared on read. FRP (Elm's old signals, Reflex in Haskell):
`Event` (happens at an instant) and `Behavior` (has a value at all times) are two different
kinds of thing.

**Options.**
- (a) Inputs always keep their value; Rust must set `[]` itself. No new rule, but easy to get
  wrong, and the program cannot say what it means.
- (b) List inputs (or inputs marked somehow) reset to `[]` after each settle. This is a
  special rule: why lists, and why `[]`? It is the kind of exception the designer avoids.
- (c) Say it with the mechanism that already exists: a field named in `next` is set from
  `next` at each settle, so `next: { clicks: [] }` says "after each settle, `clicks` is
  empty". Rust may still set `clicks` before a settle; what Rust sets replaces the kept value
  for that settle.

(c) needs one sentence: Rust may set a kept field, as well as give its first value. This is
not an exception: a kept field is a given field whose value between settles comes from
`next` unless Rust gives a new one.

**Recommendation: (c).** Wording for section 12, "Kept fields": "Rust gives a kept field its
first value, and may set it again before any settle. When Rust has not set it, it is what
`next` said at the settle before. So an input that holds what happened since the last settle
empties itself: `next: { clicks: [] }`." To build: allow `set_…` on kept fields (the setters
exist for inputs; a kept field gets the same setter), and take Rust's value over `next`'s when
set. Small.

### Point 11.4: what set does a value read from a source lie in?

**In one sentence.** When the program reads `get & { from: db, at: id }` and `db` is a source
Rust fills, what is the answer known to be: a text, a number, anything?

**The problem.** In `UserProfile`, `db: {}` says only that `db` is a struct. `{}` is every
struct, and says nothing about what its fields hold. So the answer of `get` is "anything, or
`Missing`". Nothing tells Rust what to give, and nothing tells the program what it got: the
`name` in `match user { Missing => user_id, name => name }` could be a number, and `shown`
then has no Rust form.

**What other systems do.** Elm ports and flags: incoming data goes through a decoder that
states its type. GraphQL: the schema states the type of every field a client may ask for.
Rust `HashMap<String, String>`: the value type is part of the map's type.

**Options.** (a) The program states the set of the source's members, as a set of maps:

```
Names: { [k, v] for [k, v] in [[Str, Str] for _ in Finite] };   // every map from texts to texts
UserProfile: { db: Names, user_id: Str, … };
```

then `get` gives `Str | Missing`, Rust's `provide_db` takes a `String`, and everything has a
Rust form. (b) A source with nothing said about its members is refused when Rust is to give
it. (Both together are the rule: say it, or it cannot be given.)

**Recommendation: (a) and (b) together**, following question 28: what Rust gives must be in a
stated set. Wording for section 12, "Sources": "A source is asked for the names the program
reads with `get`. What Rust gives for a name must be in the set the program says the
source's fields are in, as for any value from Rust; a source whose fields nothing is said
about cannot be given by Rust." To build: sources are not built yet; when they are, their
value type comes from the stated map set. A named set of maps, written with a `for` in
braces over a set of lists, is "not built yet" in section 16 and is needed first.

### Point 11.5: a pool shared by several stores

**In one sentence.** If several values share one fixed pool of memory, the pool can run out
even when each value fits its own set: how does that show in the language?

**Background.** Section 10 lets a list be kept in a fixed pool (`PoolVec<Reading, 64>`), so a
small machine needs no heap. If each list has its own pool, "at most 64" in the set is the
whole story. If, to save memory, ten lists share one pool of 100 places, each may hold 64 but
all together may not exceed 100.

**The problem.** "A store never fails on its own" (section 10). A shared pool can fail on its
own, because the failure depends on other values.

**Options.** (a) Do not allow shared pools: each store has its own fixed space, sized by its
set. Safe, uses more memory. (b) Make the sum part of a set: a struct whose condition says
`a.len + b.len <= 100`, and keep the struct's lists in one pool sized 100. The condition is
in the language, so the failure is a value that a `match` handles, and the store never fails
on its own. (c) A shared pool returns a tag (`PoolFull`) when it is full: a failure that is a
value (section 5's "failures are values"), but one that appears in the set only because of
the store, which breaks "the definition is the meaning".

**Recommendation:** (a) now, (b) later. Leave it in section 16 as not built. Nothing else in
this group depends on it.

---

## Question 39, rewritten. A store from another crate: the tradeoffs compared

This rewrite treats the question as open. The earlier write-up took "it's in Rust so use Rust
rules" as the answer and worked out one design from it. Here every realistic design is put on
equal footing, each was tried in small Rust crates, and the recommendation is argued from what
the experiments showed.

All experiments are in `/home/alex/.claude/jobs/8d19ff31/tmp/analysis/work-q39/` (outside the
repository): `repo/` is a copy of the repository used to run today's compiler, and `exp/` is a
Cargo workspace of small crates, one per design. Every crate named below compiles on stable
Rust 1.97.1 unless the text says it is meant to fail.

---

## 1. In one sentence

When a program says "keep the values of my set `Node` in the Rust type `graph_html::Node`",
which crate writes the Rust code that connects the program's `Node` to that type, and how does
that code learn both what the program's `Node` means and how `graph_html::Node` is laid out?

---

## 2. Background, from zero

### 2.1 Sets and definitions

In this language every name stands for a set of values. A statement `name: pattern;` narrows a
name to a set. A struct pattern `{ x: Int32, y: Int32 }` is the set of every value that has an
`x` and a `y` that are 32-bit whole numbers. `A | B` is what is in either set. A list is
written `[Attr for _ in Finite]`: any number of `Attr`s.

Here is a small program that describes HTML as data. A page is a list of nodes in document
order: an opening tag, some text, a closing tag.

```
Attr:  { name: Str, value: Str };
Open:  { node: "open", kind: Str, attrs: [Attr for _ in Finite] };
Text:  { node: "text", words: Str };
Close: { node: "close" };
Node:  Open | Text | Close;
```

`Node` is one of three structs. They are told apart by the field `node`, which in each
alternative is known to be one fixed text. A field known to one value is not stored: it costs
nothing at run time. So the stored fields are: `Attr` keeps `name` and `value`; `Open` keeps
`kind` and `attrs`; `Text` keeps `words`; `Close` keeps nothing.

### 2.2 What the compiler makes in Rust

A program lives inside Rust, in `graph! { … }`. Rust sees only what the program exports.

```
page: { who: Str, nodes: [Text & { words: who }] };
export page;
```

`export page;` makes a Rust type `Page` that Rust code can give a `who` and read `nodes` from.
For each set whose values it must keep, the compiler picks a Rust form. Its defaults (book,
section 12): a struct becomes a Rust `struct` of its stored fields; a choice of structs
becomes an `enum` with one variant per alternative (`enum Node { Open(Open), Text(Text),
Close(Close) }`); a list becomes a `Vec`-backed list; `Str` becomes a `String`.

### 2.3 Stores

The book separates what a value **means** (its definition) from how it is **kept** (its
store). A store is a Rust type that holds values of one set. By default the compiler makes
one, of the plain kind above. A program may choose another:

```
Point: { x: Int32, y: Int32 };
export Point = crate::PackedPoint;    // keep every Point in this Rust type
```

Here `PackedPoint` might keep both numbers in one `u64`. The definition still says what a
`Point` is; the store only decides the bits. A store must answer what the definition lets you
look at (for `Point`: its `x` and its `y`), must be able to make a value from its parts, and
is **closed**: it holds exactly the stored fields of the definition, no more.

The line `export Name = rust::Path;` (book section 12) is the one this question is about. It
says: the values of the set `Name` are kept in this Rust type.

### 2.4 How a store looks in Rust today

A store is a Rust type that implements the `Store` trait of the library crate `graph-std`.
A **trait** in Rust is a named list of operations a type can offer; an **impl** (`impl Trait
for Type { … }`) is the code that gives them for one type.

```rust
pub trait Store: Sized {
    type Look<'a> where Self: 'a;   // how a value is looked at (borrowed)
    type Parts;                     // what it takes to make one (owned)
    fn look(&self) -> Self::Look<'_>;
    fn make(parts: Self::Parts) -> Self;
    fn from_look(look: Self::Look<'_>) -> Self;
}
```

`Look` and `Parts` are Rust types the code generator writes **from the definition**, once per
program. For `Point` it writes:

```rust
pub struct PointLook<'a> { pub x: i32, pub y: i32 }
pub struct PointParts   { pub x: i32, pub y: i32 }
```

and every store of `Point` must use exactly these: `impl Store for PackedPoint { type Look<'a>
= PointLook<'a>; type Parts = PointParts; … }`. That is what makes a store closed, and lets
generated code work with any store of `Point` the same way: it only ever writes
`p.look().x` and `S::make(PointParts { x, y })`. For a choice, `NodeLook` is an `enum` with
one variant per alternative.

Who writes the body of `impl Store for PackedPoint`? Today, the programmer, by hand, in Rust.
The compiler only checks that the type is a store of the set: it emits

```rust
const _: () = { fn is_store<S: for<'a> Store<Look<'a> = PointLook<'a>, Parts = PointParts>>() {}
                let _ = is_store::<crate::PackedPoint> as fn(); };
```

so Rust refuses to compile if the impl is missing or uses other `Look`/`Parts` types.

Lists are different, and the difference matters below. The library's list stores
(`VecList`, `PoolVec`) implement `ListStore`, a trait written once in `graph-std` from the
definition of `List`. Nothing in it names a type of any program: a list store says "my
members are kept by the store `Member`", and works for every program. So any crate can ship a
list store, and it works for every program. Struct and choice stores do not work that way
today: their `Look` and `Parts` belong to one program.

### 2.5 Known values built in `const` code

Values the compiler knows are built when Rust compiles, inside a `const { }` block, so that a
known list for a small machine sits in fixed memory. Stable Rust has no `const` methods in
traits, so `graph-std` uses a trick: the generated code writes each known value as a
zero-sized type `K` with its data in an associated constant (`Known`), and a store implements
`FromKnown<K>`, whose `const VALUE: Self` builds the value. A store that cannot build its
values in `const` code is refused by rustc at that line. One fact matters below: a Rust
`String` with content cannot be made in `const` code (it needs the heap), so a store that keeps
text in `String` can never hold a known text as a constant. `graph-std`'s own `Str` store keeps
a second, static form for this reason.

### 2.6 Allocators

It was decided (question 18) that every library store is generic over an allocator (Rust's
`Allocator` trait, through the `allocator-api2` crate until the standard one is stable), with
the global allocator as default. So a list store is `VecList<T, A = Global>`, and a program on
a small machine can pass its own arena.

### 2.7 Crates and Rust's orphan rule

A **crate** is one Rust library or program. A program using the language is a crate (here
called "the program's crate"); `graph-std` is a crate; `graph-html` is a crate.

Rust's **orphan rule**: you may write `impl Trait for Type` only in the crate that defines
`Trait` or the crate that defines `Type`. The reason is **coherence**: if two crates could
both write `impl Display for Vec<u8>`, a third crate using both would have two answers and
nothing to choose between them. Rust prefers to refuse the second impl before that happens.

There are two sanctioned ways round it, and both are part of the rule itself:

- **A local trait.** If the trait is defined in your crate, you may implement it for any type,
  foreign or not.
- **A local type parameter.** If the trait takes type parameters, `impl ForeignTrait<Local>
  for ForeignType` is allowed, because `Local` makes the impl yours: no other crate can write
  the same one. (Rust RFC 2451.)

A third, common workaround is a **newtype**: wrap the foreign type in a local one,
`struct MyNode(graph_html::Node);`, and implement anything for the wrapper.

### 2.8 The crate that motivates the question

`graph-html` is a crate in this workspace that turns a page into HTML. It has Rust types,
written by hand:

```rust
pub struct Attr  { pub name: String, pub value: String }
pub struct Open  { pub kind: String, pub attrs: graph_runtime::Vector<Attr> }
pub struct Text(pub String);
pub struct Close;
pub enum   Node  { Open(Open), Text(Text), Close(Close) }

pub fn render(nodes: &[Node]) -> String { … }
```

and it ships `html.graph`, the same shapes in the language (the definitions in 2.1). A program
that builds a page in the language would like its `Node` values kept directly in
`graph_html::Node`, so that `graph_html::render` can read them as they are:

```
export Node = graph_html::Node;
```

### 2.9 The two things any answer must provide

Writing `impl Store for graph_html::Node` needs two pieces of knowledge at once:

1. **The definition**: what `NodeLook` and `NodeParts` are (which alternatives, which stored
   fields). The program's compiler has this; `graph-html` does not, unless it compiles the
   definitions itself.
2. **The Rust type's insides**: that the text of a `Text` is its field `.0`, that `attrs` is a
   `graph_runtime::Vector`. `graph-html` has this. The program's compiler does not: `graph!` is
   a Rust macro, and a macro sees only the tokens written inside it. It cannot look at a type
   defined in another crate, or even elsewhere in the same crate.

And the code must sit in a crate where Rust allows it (2.7). So there are two separate
questions, and the orphan rule answers only the second:

- **Knowledge**: who knows both sides, and writes the body?
- **Legality**: in which crate may that body live?

---

## 3. The problem

### 3.1 What the compiler does today

In a copy of the repository (`work-q39/repo/crates/graph/tests/q39_today.rs`):

```
graph::graph! {
    Attr:  { name: Str, value: Str };
    Open:  { node: "open", kind: Str, attrs: [Attr for _ in Finite] };
    Text:  { node: "text", words: Str };
    Close: { node: "close" };
    Node:  Open | Text | Close;
    export Node = graph_html::Node;
    page: { who: Str, nodes: [Text & { words: who }] };
    export page;
}
```

```
error[E0277]: the trait bound `Node: Store` is not satisfied
 --> crates/graph/tests/q39_today.rs:7:19
7 |     export Node = graph_html::Node;
  |                   ^^^^^^^^^^^^^^^^ the trait `Store` is not implemented for `Node`
note: required by a bound in `is_store`
```

That is the check from 2.4 doing its job: nobody implemented the store.

### 3.2 Writing the impl by hand in the program's crate is refused

Experiment `exp/user0_plain`: the program's crate writes `impl graph_std::Store for
graph_html::Node` with its own `NodeLook`:

```
error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
  = note: impl doesn't have any local type before any uncovered type parameters
  = note: define and implement a trait or new type instead
```

And `graph-html` cannot write it either: it would need the program's `NodeLook` and
`NodeParts`, which it cannot name. This is the dead end the book records in section 16.

### 3.3 What people do instead today: copy

The reactive page example (`crates/graph/examples/reactive_page.rs`) keeps its nodes in the
program's own generated types and copies every node into `graph_html::Node` before rendering:
20 lines of hand-written Rust that walk the list and clone every `String`.

Measured (`exp/bench`, release build, 100,000 nodes, a third each kind):

| What | Time |
| --- | ---: |
| `graph_html::render` on nodes already in `graph_html::Node` | 338 µs |
| the same, after copying from the program's own types | 4,234 µs |
| the copy alone | 3,620 µs |

The copy costs ten times the rendering it exists to feed. That is not "as good as you'd
write it": written by hand in Rust, nobody would copy.

### 3.4 Why "use Rust's rules" does not settle it

Rust's rules are not a choice the language can make or decline: rustc enforces the orphan
rule on whatever the generator writes. Every design in section 5 except the refused one in
3.2 already obeys it. Option 1 (the owning crate writes the impl), option 2 (the impl names a
local marker type), option 3 (a local wrapper), option 5 (a local trait) and option 6 (a trait
the owner implements) are all legal Rust; the experiments compile. The rule says *where* code
may live. It says nothing about *who knows enough to write it*, which is the hard part (2.9).

### 3.5 What makes it harder in practice

- **`graph_html`'s types do not spell the definition.** `Text(String)` has a field `.0`, not
  `words`. `attrs` is a `graph_runtime::Vector`, not a graph-std list store. Any design that
  connects them by names needs `graph-html` to change, or a way to say "`words` is `.0`".
- **Known nodes cannot be constants.** `graph_html` keeps text in `String`. In every design
  except copying, a known `Text & { words: "Comments" }` kept in `graph_html::Node` cannot be
  built in `const` code. Experiment `exp/user2_noblanket`:
  `error[E0015]: cannot call non-const associated function <String as From<&str>>::from in constants`.
  This is a fact about `graph_html::Node`, the same whichever design is chosen.
- **Programs may narrow the sets.** A program may include `html.graph` and add
  `Attr: { name: r"[a-z-]+" };`. Its `Attr` is a narrower set, but it keeps the same fields.
  Should `graph_html::Attr` still be its store? The book says a store "answers what the
  definition lets you look at", which is unchanged, so it should.
- **A program cannot include a file from another crate today.** `include "file";` is read
  relative to the program's own crate (`CARGO_MANIFEST_DIR`). A design that requires the
  program's definitions to be exactly `graph-html`'s file needs a way to reach that file.

---

## 4. What other languages do

The same problem appears wherever a "capability" (trait, type class, protocol, interface) and
a type are defined in different places, and a third party wants to connect them.

**Rust, the owner implements it.** Most crates offer `serde` support themselves, behind a
feature flag (`chrono = { features = ["serde"] }`): the impl lives with the type. Cheap for
users, but each owner must opt in.

**Rust, serde: a structural protocol.** `serde`'s traits do not mention any data format.
`#[derive(Serialize)]` on a type describes its *shape* (field names, in order, and their
values) in terms serde defines; every format crate (JSON, CBOR, …) reads that shape. The
owner writes one derive; any number of formats, unknown to the owner, use it. This is the
model of option 6.

```rust
#[derive(Serialize)]
pub struct Attr { pub name: String, pub value: String }   // in the owning crate
// serde_json, written by someone else, reads it without knowing Attr
```

**Rust, serde's remote derive.** When the owner did not derive, the user writes a mirror of
the foreign type's fields, and serde's derive writes code that reads the foreign type's fields
directly:

```rust
#[derive(Serialize, Deserialize)]
#[serde(remote = "Duration")]
struct DurationDef { secs: i64, nanos: i32 }   // must match Duration's (public) fields
```

The generated code names each field, so rustc refuses a mirror that does not match. Private
fields need `#[serde(getter = "…")]`. This is the model of option 5.

**Rust, prost (Protocol Buffers).** Message types are generated from a `.proto` file once, in
one crate. A crate whose `.proto` refers to messages defined elsewhere tells the generator
`Config::extern_path(".google.protobuf", "::prost_types")`: "do not generate these, use that
crate's types". This is the model of option 1. It works because the shared definitions are
compiled once and the type is nominal: two crates that each generate the same message get two
unrelated types.

**Rust, diesel.** Its traits take the SQL type as a parameter: `ToSql<SqlType, Backend>`.
Because an application can define its own SQL type (a marker), it can write
`impl ToSql<MySqlType, Pg> for SomeForeignType`. This is the model of option 2.

**Rust, wasm-bindgen.** `#[wasm_bindgen] extern "C" { type Element; }` generates a local
`#[repr(transparent)]` wrapper around a JavaScript value, and implements traits on the wrapper.
The model of option 3.

**Haskell.** Instances may be written anywhere; an instance defined in neither the class's
module nor the type's is an *orphan*, accepted with a warning (`-Worphans`), because two
orphans for the same pair break coherence. Haskell also has `GHC.Generics`: `deriving
(Generic)` gives a structural description of a type, and a class such as aeson's `ToJSON` gets
an instance from that description for free (option 6). And `newtype` deriving gives wrappers
the instances of what they wrap at no run-time cost (option 3). Unlike a Rust macro, the
Haskell compiler can see the constructors of a type from another module, so `deriving
instance Generic Foreign` works on a foreign type.

**Swift.** "Retroactive conformance", `extension Foreign: ForeignProtocol`, is allowed. Since
Swift 6 it warns unless marked `@retroactive`, for the coherence reason above.

**Scala 3.** A type class instance (`given`) can be defined anywhere and is chosen by what is
imported. No global coherence: two modules can disagree.

**Kotlin.** A class cannot be made to implement an interface after the fact; extension
functions only add helpers. Users write adapters (option 3 or 4).

**C++.** A traits template can be specialised for any type, in any file:
`template<> struct store_traits<html::Node> { … };`. Two different specialisations in one
program are an ODR violation: undefined behaviour with no diagnostic.

**Go.** Interfaces are structural: a type satisfies one by having the methods, with no
declaration. But methods can only be declared in the type's own package, and generic code
cannot read struct fields through a type parameter, so a foreign type without the methods
needs a wrapper.

**TypeScript.** Typing is structural all the way down: a foreign object type fits an interface
if it has the properties. Nothing is implemented; the compiler checks the shape at each use.

**Python.** `typing.Protocol` is structural, checked by a type checker. For run-time dispatch
on a foreign type, `functools.singledispatch` lets anyone `register` an implementation:
coherence is "the last registration wins".

**OCaml.** A functor builds a module from another: `module NodeStore = Store.Make (Html.Node)`.
Module signatures are structural: any module with the right members fits. The result is an
ordinary value, explicitly named, so there is nothing global to conflict.

**How these fit this language.** The language is structural at its core: "a value meets an
interface by having the fields. Nothing is declared to make it so" (book, section 5), and
"two things with the same definition are the same thing; where they were written does not
matter" (section 1). The designs that match that model are the structural ones: TypeScript,
Go, OCaml signatures, serde's shape, Haskell's `Generic`. The nominal designs (prost's
generate-once, Haskell orphans, Swift retroactive conformance) tie the connection to *where*
something was written, which the language says does not matter. Rust itself is nominal, so
the structural designs must be built from traits that name fields; options 5 and 6 show two
ways to do that.

---

## 5. Options

Each option is described by: what the programmer writes on each side; what is generated;
what rustc checks; run-time cost; known values in `const` code; allocators; many programs
sharing one library type; what happens when `graph-html` changes (semver); fit with the
principles "pay for what you use, and what you pay for is as good as you'd write it" and "no
magic, no special cases"; and the book change.

Measured cost of looking at every node through the store (`exp/bench`, 100,000 nodes; the
spread between runs is about ±5 µs, so these are all the same):

| Option | Look at every node |
| --- | ---: |
| 1 owning crate's generated impl | 43–49 µs |
| 2 marker type | 40–44 µs |
| 2b program's own trait | 42–44 µs |
| 3 newtype | 42 µs |
| 5 generated direct field access | 39–42 µs |
| 6 through derived shape traits | 35–37 µs |

The machine code for options 5 and 6 is the same loop (`exp`, `cargo rustc --emit=asm`: 27
and 24 instructions, one discriminant test and two loads per node). All options except 4 cost
nothing at run time beyond what hand-written Rust would do.

### Option 1. The owning crate compiles the definitions; the program reuses its types

**What is written.** `graph-html` uses the language itself:

```rust
// in graph-html
graph::graph! {
    include "html.graph";
    export Node = crate::Node;    // and Attr, Open, Text, Close
}
// … plus, by hand, impl Store for Node using the NodeLook/NodeParts generated just above
```

The program includes the same `html.graph` and writes `export Node = graph_html::Node;`.

**What is generated.** In `graph-html`: `NodeLook`, `NodeParts`, the store check, and a
fingerprint of the definition (`impl Defined for Node { const DEFINITION: u128 = 0x…; }`). In
the program: no `NodeLook` of its own; instead
`type NodeParts = <graph_html::Node as Store>::Parts;`, plus
`const _: () = assert!(<graph_html::Node as Defined>::DEFINITION == 0x…);` with the program's
own fingerprint.

Note that the impl's body still needs someone who knows both sides. Inside `graph-html` that
is legal and possible, but the generator still cannot see `crate::Node`'s fields (2.9). So
`graph-html` either writes the body by hand, or uses option 5 or 6 inside its own crate.
Option 1 only moves the problem to the crate where the hand-written impl is legal.

**What rustc checks.** That the impl exists (in `graph-html`), and, through the fingerprint,
that the program's definition is exactly `graph-html`'s. Experiment `exp/user1_owner` builds;
`exp/user1_bad` (fingerprint off by one) fails:

```
error[E0080]: evaluation panicked: export Node = ghtml::Node: this program's Node is not the definition ghtml compiled
```

**Run time.** Nothing extra.

**Const.** `graph-html`'s generated `FromKnown` impls. Same limit as everyone: its `String`s.

**Allocators.** Whatever `graph-html` chose. If `graph_html::Node<A>` is generic, its
generated impl is generic, and the program picks `A`. The program cannot choose a store shape
other than the one `graph-html` compiled.

**Many programs.** Excellent in one sense: one impl, one `NodeLook` type, shared by all. But
only for programs whose definition is *exactly* `graph-html`'s. A program that narrows `Attr`
(3.5) has a different fingerprint and is refused, although `graph_html::Attr` keeps every
value of its narrower set perfectly well.

**Semver.** Any change to `html.graph`, even a comment-free reformat if the fingerprint is
taken from text, or a narrowing that keeps the stored fields, breaks every program with its
own copy. The fingerprint must also be stable across compiler versions: if `graph-html` is
built with one version of the `graph` compiler and the program with another (two versions in
one build graph is ordinary in Cargo), the printed form may differ and the check fails for no
real reason.

**Pay for what you use.** `graph-html` must depend on the whole language compiler (the `graph!`
macro), and every Rust-only user of `graph-html` compiles it, unless it is put behind a
feature flag. The program needs a way to include a file from a dependency, which does not
exist (3.5).

**No special cases.** The generator must treat a store path in another crate differently from
one in the program's crate (reuse its `Look` versus generate one). Crates are not a concept of
the language; this is a rule about Rust's packaging showing through. And the fingerprint is a
second notion of "same definition" next to the language's own.

**Book.** "A crate that offers a Rust type as a store compiles the definitions itself. A
program that names that type uses what the crate made, and must have the same definition."

### Option 2. The impl names something local to the program

Two spellings of one idea, both legal by the rule in 2.7:

- **2a, a marker parameter.** The trait takes the set as a type parameter:
  `trait StoreOf<Set> { … }`. The generator makes a marker `pub struct NodeSet;` for the
  program's `Node`, and the impl is `impl StoreOf<NodeSet> for graph_html::Node`.
- **2b, a local trait.** Question 18 decided that every definition gets a store trait
  generated from what it lets you look at. Generated in the program's crate, `trait NodeStore`
  is local, so `impl NodeStore for graph_html::Node` is allowed.

**What is written.** The program writes `export Node = graph_html::Node;`. Someone writes the
body of the impl in the program's crate. Option 2 by itself does not say who: the generator
cannot (2.9), so by default it is the programmer, by hand, in Rust (about 25 lines for
`Node`, the same size as today's conversion).

**What rustc checks.** That the impl exists and has the right `Look`/`Parts`. Experiments
`exp/user2_marker` and `exp/user2b_localtrait` build. Two programs in one binary each write
their own impl for `graph_html::Node` with their own markers, with no conflict
(`user2_marker::other_program`).

One trap, found in the experiment: today's `FromKnown<K>` cannot be implemented for a foreign
type from the program's crate (`impl<K> FromKnown<K> for graph_html::Node`):

```
error[E0210]: type parameter `K` must be used as an argument to some local type
```

so the const trait must name the set too: `FromKnownOf<NodeSet, K>` builds
(`user2_marker::CLOSE` is a `graph_html::Node` built in `const` code).

**Run time.** Nothing extra.

**Const.** As above, through `FromKnownOf<Set, K>`; text still impossible with `String`.

**Allocators.** `impl<A: Allocator + Default> StoreOf<NodeSet> for graph_html::Node<A>`
builds. (`make` needs an allocator value to build the `attrs` list in: here `A: Default`; in
general the library's `make` will need to be handed the allocator. That is a graph-std design
point shared by every option.)

**Many programs.** Each program writes its own impl. The *values* are the same Rust type,
`graph_html::Node`, in every program, so a node made by one program can be handed to another,
or to `render`, with nothing done. (The earlier write-up said two programs get two Rust types;
that is true only of the empty marker types, never of the values.) Programs may have
different definitions as long as their impls fit.

**Semver.** If `graph-html` renames a field, the hand-written impl stops compiling. Detected,
not silent.

**Principles.** Pays nothing at run time. No language rule changes. But the programmer writes
Rust glue for every foreign store, which is what the language was meant to save.

**Book.** Nothing beyond "a store implements the store trait of its set"; the trait being the
program's is a fact about generated code.

Option 2 answers **legality** completely and **knowledge** not at all. It combines with 5 or 6,
which supply the body.

### Option 3. A newtype generated around the foreign type

**What is written.** `export Node = graph_html::Node;`; the generator makes
`#[repr(transparent)] pub struct Node(pub graph_html::Node);` in the program's crate, and the
impl is for the wrapper.

**Generated / checked.** Legal with today's plain `Store` (`exp/user3_newtype`). The body still
needs someone who knows `graph_html::Node`'s insides: same gap as option 2.

**Run time.** Zero for single values. But the program's lists are lists of the wrapper, and
handing them to `graph_html::render(&[graph_html::Node])` needs an `unsafe` cast:

```rust
pub fn as_foreign(xs: &[Node]) -> &[graph_html::Node] {
    unsafe { &*(xs as *const [Node] as *const [graph_html::Node]) }   // sound by repr(transparent)
}
```

and a `Vec` needs `Vec::from_raw_parts`. Measured: rendering through the cast costs the same as
rendering directly (334 µs vs 338 µs). Nested containers (`Vec<Vec<Node>>`, a list store whose
member is the wrapper) need a cast per level.

**Many programs.** Each program's wrapper is a different Rust type, so a node from one program
must be unwrapped and rewrapped to reach another. Rust code using the program sees `Node`, not
`graph_html::Node`, against what the `export` line promised ("Rust code can rely on it").

**Principles.** Generated `unsafe`; a wrapper the programmer did not ask for; every edge with
foreign Rust code needs unwrapping. Given that question 18's local trait (2b) makes the impl
legal without a wrapper, the newtype buys nothing.

### Option 4. Convert at the edge (today)

**What is written.** The program keeps its own generated types. Rust code converts:
`impl From<&Node> for graph_html::Node` is legal in the program's crate (the trait `From<…>`
names a local type), and could even be generated if the generator knew `graph_html::Node`'s
fields (which is option 5's knowledge).

**Run time.** A full copy of every value that crosses: 3.6 ms per 100,000 nodes, ten times the
render (3.3). Every `String` is cloned and every list reallocated.

**Const.** The program's own stores can hold known values as constants; but a known value
crossing to `graph_html` is copied at run time anyway.

**Allocators, many programs, semver.** Each program converts its own way; a change in
`graph-html` breaks the conversion at compile time.

**Principles.** Fails "what you pay for is as good as you'd write it". And `export Node =
graph_html::Node;` would not mean what section 12 says; the book would have to say a store
must be a type of the program's crate.

### Option 5. The generator writes the body from names, without a trait on the other side

**What is written.** `graph-html` writes its types so they spell the definition in the
compiler's own default form (2.2): one public field per stored field, with the same name; one
enum variant per alternative, named after it. The program writes `export Node =
graph_html::Node;`.

**What is generated.** In the program's crate, with option 2b's local trait (or 2a's marker),
the generator writes the same body it writes for its own default struct:

```rust
impl NodeStore for graph_html::Node {
    fn look(&self) -> NodeLook<'_> {
        match self {
            graph_html::Node::Open(x) => NodeLook::Open(OpenLook { attrs: x.attrs.look(), kind: x.kind.look() }),
            graph_html::Node::Text(x) => NodeLook::Text(TextLook { words: x.words.look() }),
            graph_html::Node::Close(_) => NodeLook::Close,
        }
    }
    fn make(p: NodeParts) -> Self { /* struct literals naming every field */ }
}
```

Each field is looked at through *its own* store (`x.attrs.look()`), so a field's Rust type
need only be some store of the field's set: `attrs` may be an allocator-generic `Vec`, a pool,
anything.

**What rustc checks.** Every name: a missing field or variant, a field of the wrong kind of
store. And closedness: `make` writes struct literals naming every field, so a Rust type with an
extra field is refused ("missing field"). Experiment `exp/user5_direct` builds;
`exp/user5_renamed` runs the same code against today's `Text(String)`:

```
error[E0560]: struct `ghtml::real::Text` has no field named `words`
error[E0609]: no field `words` on type `&ghtml::real::Text`
  = note: available field is: `0`
```

**Run time.** None (same machine code as option 6).

**Const.** The generator writes struct literals in `const` code; works whenever the field
stores can be built in `const` code. `String` cannot.

**Allocators.** The impl can be generic over the foreign type's parameters
(`graph_html::Node<A>`), written in the export line.

**Many programs.** Each program generates its own (identical) impl; values are one Rust type.
Narrowed definitions work, since only the stored fields' names matter.

**Semver.** `graph-html` never agreed to anything: its public fields simply happen to be
read. Renaming a public field is already a breaking change in Rust, so nothing new breaks
silently, but a library author who adds a private field, or reorders an enum into a different
form, breaks programs without knowing they depended on the form.

**What becomes impossible.**
- A type with private fields (one that protects an invariant) cannot be a store this way.
- A type with a different representation (`PackedPoint(u64)`) cannot use the generated body.
  The generator cannot tell from `export Point = crate::PackedPoint;` which kind it is, because
  it cannot see the type. So the book needs two kinds of export line, or a marker on the line,
  saying "generate the body" or "I wrote it". That is a special case.
- `graph-html` must rename `Text(String)` to `Text { words }` (or the language needs a way to
  map names, like serde's `#[serde(rename)]`, in the export line: more syntax).

**Principles.** Pays nothing. Matches the language's structural model. But the distinction
between "same form" and "own representation" stores is a special case, and the library has no
way to say "this is my contract".

### Option 6. The Rust type states its own shape; programs read the shape

**The idea.** Make the contract of a struct or choice store like the contract of a list store
already is (2.4): written by `graph-std` once, mentioning no program. A store states its
*shape* in terms of names:

- "I have a field called `words`, kept by the store `S`, and here is how to look at it";
- "I am a choice; here is how to tell whether I am the alternative called `Text`, and how to
  wrap one";
- "I am a choice of exactly these alternatives";
- "here is how to make me from my fields, in the order of their names".

```rust
// in graph-std: stable Rust has no text-valued generic parameters (checked: `&'static str`
// as a const parameter is refused), so a name is a number, a hash of the name worked out in
// const code.
pub const fn name(s: &str) -> u64 { /* FNV-1a */ }
pub trait FieldLook<const N: u64> { type Store: Store; fn look_field(&self) -> <Self::Store as Store>::Look<'_>; }
pub trait Variant<const N: u64>  { type Ty; fn variant(&self) -> Option<&Self::Ty>; fn wrap(v: Self::Ty) -> Self; }
pub trait Choice                  { const VARIANTS: &'static [u64]; }
pub trait Build<Fields>           { fn build(f: Fields) -> Self; }
```

**What is written.** In `graph-html`, one line per type:

```rust
#[derive(graph_std::Store)]
pub struct Text { pub words: String }
// or, keeping today's form:  pub struct Text(#[store(name = "words")] pub String);
```

The derive writes the impls of these traits (the experiment writes by hand exactly what it
would write: `exp/ghtml/src/lib.rs`, module `shape`). It needs no program and no compiler; it
works in a crate that never uses the language. A type with another representation
(`PackedPoint(u64)`) implements the same traits by hand, which is legal because the type is its
own (`exp/user6_packed`: one generated body handles both `Point { x, y }` and `PackedPoint`).

The program writes `export Node = graph_html::Node;` and nothing else.

**What is generated.** The program's generated code reads every store, its own default ones
included, only through these traits:

```rust
if let Some(t) = Variant::<TEXT>::variant(node) { … FieldLook::<WORDS>::look_field(t) … }
```

Question 18's per-definition trait becomes a name for "states `Node`'s shape", implemented
automatically for every type that does:

```rust
#[diagnostic::on_unimplemented(message = "`{Self}` is not a store of `Node`: it does not state Node's shape (alternatives Open, Text, Close)")]
pub trait NodeShape: Variant<OPEN> + Variant<TEXT> + Variant<CLOSE> + Choice {}
impl<T: Variant<OPEN> + Variant<TEXT> + Variant<CLOSE> + Choice> NodeShape for T {}
```

Nobody writes `impl NodeShape for graph_html::Node`; it holds by itself. So the orphan rule
never comes up: the only impls written are of graph-std's traits for a crate's own types.

**What rustc checks.** That every field the definition stores is stated, with a store of the
right set; that the alternatives are exactly the definition's (a `const` assertion on
`Choice::VARIANTS`, `exp/user6_derive`); that `Build` takes exactly the stored fields
(closedness). The errors (experiments `exp/user6_missing`, `exp/user6_alias`) read:

```
error[E0277]: `ghtml::real::Text` is not a store of `Node`: it does not state Node's shape (alternatives Open, Text, Close)
error[E0277]: `ghtml::real::Text` does not say it has this field (graph-std `Field`)
```

The generator knows the names, so it can put them into its own messages; rustc's own message
shows the hashed number (`Field<5725522489348690314>`) if the generator does not.

**Run time.** None. Same machine code as direct field access (option 5); the `if let` chain
over `Variant`s folds into one discriminant test.

**Const.** The derive also writes `FromKnown` impls whose data is program-independent (a tuple
of the field values in name order), and `FromKnownAlt<N, K>` for a choice's alternative.
Experiment `user6_derive::TITLE`: a `Label & { text: "Comments" }` kept in a foreign
`Piece` enum, built in `const` code, when the foreign type keeps text in graph-std's `Str`-like
static-capable store. With `String`, as everywhere, impossible.

**Allocators.** The derive writes `impl<A: Allocator> FieldLook<…> for Open<A>`; built.

**Many programs.** One set of impls, in `graph-html`, serves every program, including programs
whose definitions narrow the sets or are written independently but store the same fields.
Values are one Rust type everywhere. This is the language's "same definition is the same
thing, wherever written" held across crates without a fingerprint: matching is by names, as
the language's own matching is.

**Semver.** The derive is `graph-html`'s declared contract, like `Serialize`. Adding a field to
`Open` changes its `Build` and breaks programs whose `Open` lacks it, at compile time, which is
right (a store is closed). Renaming the Rust field while keeping `#[store(name = "words")]`
breaks nobody.

**What becomes impossible / what remains.**
- A third-party type whose owner did not derive cannot be a store from the program's crate
  (graph-std's trait, someone else's type: the orphan rule again). Remedies, in order: ask the
  owner for the derive (as with serde features); a later "remote shape" with a local marker
  parameter on the shape traits (option 2a's trick, already shown to compile); or copy
  (option 4).
- Alternatives must have names that both sides agree on. Named sets (`Open`) are fine. An
  unnamed alternative (`Tree: Leaf | { left: Tree, right: Tree }`) needs the book to say what
  its name is; the default Rust form (section 12) already has to name it, so the same rule
  serves.
- Names as hashed numbers: a collision between two field names of one type would show as a
  conflicting-impl error in the derive, never silently.

**Principles.** Pays nothing at run time; the cost (a small derive) is paid only by crates
that offer stores, and can sit behind a feature flag. No special cases: one contract for every
struct and choice store, local or foreign, default or hand-made, exactly as lists already
work. No compiler knowledge of crates.

**Book.** See section 6.

### Option 7. Only types of the program's crate (or graph-std) can be stores

**What is written.** The book says so. `graph-html` either keeps converting (option 4), or
inverts: its renderer becomes generic over a trait `graph-html` defines (`trait HtmlNode {
fn kind(&self) -> …; }`), and the program implements it for its own generated `Node` by hand
(legal: the type is local). Or the page is rendered in the language itself, as section 15 of
the book does, and only a `Str` crosses.

**Run time.** Copy (option 4), or zero with the hand-written inversion.

**Principles.** Honest and simple. But `export Name = rust::Path;` would work only for some
paths, a limit stated in terms of crates, and every library that wants to take the program's
values must invent its own trait and every program must implement it by hand.

### Side by side

| | Who writes the body | Legal where | Run time | Program narrows a set | Library needs the compiler | Private fields | Own representation (`PackedPoint`) | Special case |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 owner compiles | owner (by hand, or 5/6 inside) | owner | zero | refused (fingerprint) | yes | yes | yes | crate-based rule, fingerprint |
| 2 marker / local trait | program, by hand | program | zero | fine | no | no (fields must be reachable) | yes | none |
| 3 newtype | program, by hand | program | zero + `unsafe` casts | fine | no | no | yes | wrapper type in API |
| 4 convert | program, by hand | program | full copy (10× render) | fine | no | no | yes | `export` limited |
| 5 names, generated | generator | program (via 2) | zero | fine | no | refused | needs a second kind of export line | two kinds of store |
| 6 shape, derived | owner's derive (or by hand) | owner | zero | fine | no (small derive) | fine | by hand, same traits | none |
| 7 forbid | — | — | copy or hand inversion | — | no | — | — | crate-based limit |

---

## 6. Recommendation

**Option 6: a struct or choice store states its shape by names, in traits `graph-std`
defines; the owning crate derives them; programs read every store through them. Option 2's
local trait stays as the per-definition name (question 18), implemented automatically.
Copying (option 4) remains what you do for a type whose owner offers no shape.**

The reasons, from the tradeoffs:

1. **It answers the real question, knowledge, where the knowledge is.** The body of a store
   needs the definition and the Rust type's insides (2.9). Option 6 splits that knowledge
   along the crate boundary instead of forcing it into one place: the owner states its insides
   in a program-independent form; the program's generator brings the definition and matches by
   name. Options 2 and 3 leave the body to hand-written Rust; option 1 moves the hand-written
   Rust into the owner and adds a fingerprint; option 5 guesses the insides from names nobody
   promised.

2. **It is the language's own model.** The language matches structs by their fields, never by
   where they were written. Option 6 matches stores the same way. Option 1 is the nominal,
   generate-once model (prost); it refuses a program that narrows `Attr` while keeping the same
   fields, and it needs a second notion of "same definition" (the fingerprint) that can break
   across compiler versions.

3. **No special case, and it removes one that exists.** Today list stores are written once in
   graph-std and work for every program, while struct and choice stores are tied to one
   program's generated `Look`/`Parts`. Option 6 makes them work like lists. The compiler never
   asks which crate a type is in, and never needs two kinds of export line (option 5's
   problem): a default-form type derives its shape, a different representation states the
   same shape by hand, and generated code treats both alike.

4. **Pay for what you use.** Zero run-time cost, measured and checked in the machine code.
   `graph-html` pays a small derive, not the whole language compiler (option 1), and can put
   it behind a feature flag. Copying is paid only by programs that use a type with no shape.

5. **Rust's rule is followed without being the design.** Every impl written is "graph-std's
   trait for my own type", the plainest case the orphan rule allows. This is what the
   designer's "use Rust rules" asks for, reached without making crates part of the language.

What option 6 costs, plainly: a new trait family in graph-std and a derive; field names
carried as hashed numbers (stable Rust has no text-valued generic parameters), hidden behind
the generator's own error messages; and the book must give every alternative of a choice a
name both sides can use. And it does not help with a type whose owner never derives; that case
copies, as today, until a "remote shape" (option 2a's marker trick applied to the shape
traits) is wanted.

On the earlier recommendation (option 1): it works, and it is the right model for Protocol
Buffers, where a message is a nominal type. Here it costs more than it gives: the library
depends on the compiler, the program must include the library's file exactly (which cannot be
done today), narrowing is refused, and the body is still hand-written inside the library.

Wording for the book, section 10 ("Stores"), replacing the last paragraph before "One thing is
not settled":

> A store of your own is a Rust type that says which shape it keeps, in the terms of the
> library's store traits: for a struct, each field it keeps, by name, and the store of that
> field; for a choice, which alternative a value is, by name, and that these are all of them;
> and how to make a value from its fields. A Rust type written in the plain form of section 12
> says so with `#[derive(graph_std::Store)]`; a type that keeps its values another way says the
> same by hand. Nothing in it names a program: the type can be in any crate, and it is a store
> of every set whose definition keeps those fields under those names. `export Name =
> rust::Path;` then works whichever crate the type is in; Rust refuses the program, at that
> line, if the type does not keep exactly the fields of `Name`.

And in section 16, the entry "A store from another crate" is replaced by what remains: a Rust
type whose crate does not derive the shape cannot be a store; copy it instead.

---

## 7. What it would take to build

- **graph-std** (medium, about 300 lines): the shape traits (`FieldLook<N>`, `Variant<N>`,
  `Choice`, `Build`, and their `const` forms `FromKnown`/`FromKnownAlt` with
  program-independent data), the `name` hash, and `#[diagnostic::on_unimplemented]` messages.
  `Store`'s `Look`/`Parts` stay as the generated code's own types, no longer part of any
  impl. Lists keep `ListStore` unchanged.
- **graph-macros** (medium, about 300 lines): `#[derive(graph_std::Store)]` for structs, tuple
  structs (with `#[store(name = "…")]`) and enums; refusing two fields whose names hash alike.
- **graph-codegen** (medium, 200–400 lines changed): read and make every struct and choice
  value through the shape traits; emit the per-definition trait with its blanket impl and a
  message naming the fields; emit the default stores with the derive instead of the
  hand-built `impl Store`; replace the `is_store` check by the shape check.
- **graph-html** (small): derive on its five types; rename or annotate `Text(String)`; move
  `attrs` from `graph_runtime::Vector` to a graph-std list store (needed by every option); move
  text to graph-std's `Str` if known nodes should be constants. The reactive page example then
  drops its 20-line conversion.
- **Book** (small): section 10 paragraph above; section 12's "your struct, with the store
  derived for it" becomes literally true; section 16 entry.

Risks:
- **Compile time.** Every field read becomes a trait lookup in rustc. It vanished in the
  release machine code, but large programs will spend more time in rustc's trait solver.
  Worth measuring on the sensor and reactive page examples before committing.
- **Error messages.** Without care, users see hashed numbers. The generator must put the field
  and set names into `on_unimplemented` messages, as the experiment does.
- **Making values with an allocator.** `Build` and `make` need the allocator value for stores
  generic over one; this is a graph-std design point the allocator decision raises for every
  option, not only this one.
- **Names of unnamed alternatives** must be fixed in the book before the derive can match
  them.

## Question 29. Two Rust-side points

### Point 29.1: a field named like an operator

#### 1. In one sentence

May a struct have an ordinary given field called `add` (`{ add: Int32 }`), and if so, is it
an input like any other?

#### 2. Background, from zero

Operators read fields (section 9): `a + b` reads `a.add` and `b.add`, each a struct with
`left`, `right` and `value`. A struct that gives `add` can be added. Section 10 says the
operator names are not reserved: "any struct may give them". An input is a field nothing
decides and something needs.

#### 3. The problem

```
k: { add: Int32, x: add * 2 };
```

Today this builds, and `k.x` is known to be `Int & >= -4294967296 & <= 4294967294`. So `add` is
read as a number, which is right. But the built rule is "such a field is never an input", so
Rust cannot give `add`, and `k` cannot run. And if someone writes `k + k`, the `+` reads
`k.add`, which is an `Int32`, not a struct with `left`, `right` and `value`: the operator
gives `never`, and does not build where needed.

#### 4. What other languages do

Python: a field named `__add__` that holds a number makes `+` fail at run time
(`TypeError: 'int' object is not callable`). Rust: a struct field called `add` is unrelated to
the `Add` trait. Lua: a table key `__add` is meaningful only on the metatable.

#### 5. Options

(a) Keep the special rule: an operator-named field is never an input. A special case.
(b) It is an ordinary field: an input if nothing decides it and something needs it.
Using `+` on such a struct gives `never` by section 9's definition, with no extra rule.
(c) Forbid such fields. Contradicts section 10 ("any struct may give them").

#### 6. Recommendation

(b). The special rule exists only because operator fields' `left`/`right` are never inputs,
and that already follows from "something needs it": nothing needs `left` as a value. Book
wording: none needed; delete the built exception.

#### 7. What it would take to build

Small: remove the exception in the input finder.

### Point 29.2: a value from Rust and the bound of its set

#### 1. In one sentence

When Rust gives a list for `Small: [Int32 for _ in Finite] & { len: <= 4 }` kept in a pool of
4, may the program assume `len <= 4`, or must it test it?

#### 2. Background, from zero

A set may have a bound (`len: <= 4`). A store may have a limit (a pool of 4 places cannot hold
5 members). Section 10 says "a store's limits are part of its set". Section 12 says "an input
whose set has a condition is tested when it is set, and `new` returns a `Result`".

#### 3. The problem

```
Small: [Int32 for _ in Finite] & { len: <= 4 };
extern Small = graph_std::PoolVec<i32, 4>;
s: { xs: Small, n: Int8 & xs.len };     // fits Int8 only because len <= 4
```

If the pool's Rust type cannot hold more than 4, testing `len <= 4` at every set is wasted
work, and the setter's `Result` is noise. But if someone writes `PoolVec<i32, 8>` by mistake,
assuming `len <= 4` is wrong and `xs[3]`-style proofs built on it are unsound.

#### 4. What other languages do

Rust: `u8` needs no check to be `<= 255`; `NonZeroU8::new(x)` returns `Option` because
`u8` does not guarantee non-zero. "Parse, don't validate": a type that guarantees a property
lets you skip the check. SQL: a `CHECK` is tested on insert even if the column type would
make it true. Ada: range checks are removed by the compiler only when it proves them.

#### 5. Options

(a) Always test when given. Safe, wasted work, a `Result` where none is needed.
(b) Assume, trusting the store. Unsound if the `extern` line is wrong.
(c) Assume what the store's Rust type guarantees, checked once when Rust compiles; test the
rest when given. The store declares its limit as a Rust constant (`PoolVec::<_, N>::MAX_LEN`),
and the generated code asserts `const _: () = assert!(PoolVec::<i32, 4>::MAX_LEN <= 4);`. If
the assertion holds, `len <= 4` is not tested; a condition on members (`Int32 & > 0`) is still
tested in the setter.

#### 6. Recommendation

(c), matching rule 4 and 5 of section 0. Wording for section 10, "A store's limits are part of
its set": add "What the store's Rust type guarantees is not tested when a value is given: the
compiler checks, when Rust compiles, that the store's limit is inside the set's bound. What
the type does not guarantee is tested when the value is given."

#### 7. What it would take to build

Small: a `MAX_LEN` constant on list stores (`usize::MAX`-like for `VecList`), one generated
assertion per `extern` list store, and skipping the length test when it applies.

---

## Question 42. Two decisions from review round 2

### Point 42.1: the sum of an empty list

#### 1. In one sentence

Is `[].sum` equal to `0`, or does `sum` need a list known not to be empty?

#### 2. Background, from zero

The library writes `sum` in the language as a field of the non-empty shape of `List`:

```
List: { len: 0, reversed: [], sorted: [], repr: "[]" }
    | { first: _, rest: List, len: rest.len + 1,
        sum: match len { 1 => first, _ => first + rest.sum }, … };
```

The empty shape has no `sum`. So by the definition `[].sum` does not build, and a list that
might be empty has a `sum` only when a `match` shows it is not empty.

#### 3. The problem

Today the compiler and the generated Rust disagree:

```
e: []; s: e.sum;           → error E-NO-FIELD: `sum` needs a list known not to be empty
r: { xs: [Float64 for _ in Finite], s: xs.sum };   r.s is in Float64, and is 0.0 for []
```

The compile-time rule follows the definition; the run-time code returns `0` (Rust's
`iter().sum()`). Section 14's sensor uses `samples.sum` on a window that may be empty, so
making run time follow the definition breaks it. Static and dynamic must agree (a principle
of the language), so one of them has to change.

There is a twist for floats. If the empty shape says `sum: 0`, that `0` is an *exact* zero,
not a `Float64` (section 2: "a float set holds no plain numbers"). The empty list has no
members, so it cannot know they would have been floats. So for a list of floats,
`xs.sum` is in `Float64 | 0`.

#### 4. What other languages do

- Python: `sum([])` is `0` (an int, even for a list meant to hold floats); `sum([], 0.0)` takes
  a start value for that reason. Exactly the twist above.
- Haskell: `sum [] = 0`, where `0` is the zero of whatever number type the list has: the type
  class carries it. The language has no per-type zero to carry.
- Rust: `Iterator::sum` uses the `Sum` trait: `0` of the item type; `iter::empty::<f64>().sum()`
  is `0.0`.
- SQL: `SUM` over no rows is `NULL`, not 0 (a famous trap; people write `COALESCE(SUM(x), 0)`).
- Lean/Mathlib: `List.sum [] = 0` by definition.

#### 5. Options

(a) `sum: 0` on the empty shape, in the library. `[].sum` is `0`. A float list's sum is
`Float64 | 0`; where a `Float64` is needed, write `xs.sum + 0.0` (an exact `0` meeting a float
becomes a float; see below for one detail). The sensor example works unchanged (its members are `UInt16`s, so the sum is
exact).
(b) Refuse: `sum` needs a list known not to be empty, at compile time and at run time.
The sensor example must write `match samples { [] => …, s => s.sum.float / s.len.float }`.
That is arguably better there: the mean of an empty window is `0 / 0`, which the current code
turns into NaN without anyone noticing.
(c) A library struct with a stated zero: `(total & { of: xs, from: 0.0 }).value`, like
Python's `sum(xs, start)`. Explicit, but a second way to sum.

The `-0.0` detail: the library's sum of a one-member list is that member, so the sum of
`[-0.0]` is `-0.0`, and the exact `0` is never added to a list that has members. But
`xs.sum + 0.0` turns `-0.0` into `0.0` (IEEE addition, as in Rust). This matters only for code
that tests the sign of zero.

#### 6. Recommendation

(a), as the previous round recommended, because it is set meaning written in the library
(0 is the exact zero, and exact zero meets every kind of number correctly), no special case,
and it keeps static and dynamic equal. With question 28's rule, the float twist shows up
exactly where it matters: an output `total: Float64 & xs.sum` does not build (the sum may be
the exact `0`), and the fix `Float64 & xs.sum + 0.0` is visible in the program. Separately,
the sensor example should still handle an empty window, since `0 / 0` is the real bug there.

Wording for section 10: "`sum` of the empty list is `0`, the exact zero: `[].sum` is `0`. A
list of floats may be empty, so its sum is a `Float64` or `0`; add `0.0` for a `Float64`."
And in the library: `{ len: 0, sum: 0, reversed: [], … }`.

#### 7. What it would take to build

Small: one field in `library.graph`, make the run-time float sum start from the exact `0`
(which, for an `f64` output, it effectively does), and the remembered proofs for `sum` pick up
the new field automatically.

### Point 42.2: quick Rust versions of library definitions, without looking at names

#### 1. In one sentence

When `split` is given a text that arrives as the program runs, the compiler uses Rust's own
`str::split` instead of the definition written in the language; how should the language say
"this Rust code answers this definition", instead of the compiler recognising the name
`split`?

#### 2. Background, from zero

`split`, `join`, `replace`, `same` and `get` are written in the library in the language
itself. When their inputs are known while compiling, the compiler works the definition out.
When the inputs arrive while the program runs, walking the definition step by step would be
slow, so the generated Rust uses Rust's own text code. Today the compiler finds these by
name: a table in `library.rs` says `"split" => ProvidedOp::Split`, and so on. A program's own
struct called `split` would be confused with the library's (it is not, today, only because
the library scope is separate; but the dispatch is still by spelling).

#### 3. The problem

The designer's rule is "no magic": compiler knowledge the language cannot state. A table of
names is exactly that. The book already has a mechanism that says "this Rust code answers
fields of this set more quickly than the definition": a store (section 10: "A store may answer
a field more quickly than its definition. `VecList` gives `len` as the `Vec`'s length"). But
`split` is not a list or a record that is "kept"; it is a struct used by giving it fields.

#### 4. What other languages do

- GHC: `RULES` pragmas and `SPECIALIZE` say "replace this with that" in the source, next to
  the definition; built-in primops are a fixed table, as here.
- Lean 4: `@[implemented_by fastImpl] def slow …` says, on the definition, which code runs.
  The reference definition stays the meaning, the fast one is trusted. Very close to what
  is needed.
- Idris: `%foreign` on a definition names the backend code.
- Rust: `#[lang = "…"]` items are the compiler's name table; the standard library hides it.

#### 5. Options

(a) A store for the set `split`: `extern split = graph_std::text::Split;`. `split` is a set of
structs (each with a `text`, a `by` and a `parts`), like any other definition; `Split` is a
Rust type whose `Parts` are `{ text, by }` and which answers `parts` quickly. Then
`(split & { text: t, by: " " }).parts` is "a value of the set `split`, whose store answers
`parts`". This is not a new mechanism: it is "a store may answer a field more quickly", the
`VecList`/`len` case. The store is trusted and tested against the definition, as list stores
are.
(b) A table keyed by the definition itself (its fingerprint, as in question 39), not its
spelling. No language change, still compiler knowledge.
(c) Leave the name table.

What (a) needs: section 10 says stores are for values that are kept. A `split` value is
usually not kept; it is made, read once and dropped. The wording must say that a store
answers fields of every value of its set, kept or not. That is the same separation as in
question 18 (looking versus keeping): looking at `parts` goes through the store.

#### 6. Recommendation

(a). It is Lean's `implemented_by` in this language's own terms, and needs no new idea.
Library lines: `extern split = graph_std::text::Split; extern join = graph_std::text::Join;`
and so on. Wording for section 10, "Stores": "A store answers what the definition lets you
look at, for every value of its set, kept or not. The library's `split`, `join`, `replace`,
`same` and `get` are stores of those definitions: their fields are worked out by Rust's own
text code when the inputs arrive as the program runs, and mean what the definitions say."

#### 7. What it would take to build

Medium: turn each `ProvidedOp` into a `graph_std` store type with a quick answer for one
field, make the lowering find the store through the `extern` line, and delete the name table.
The checker that tests stores against definitions extends to these. Risk: low; the generated
Rust for these cases can stay byte-for-byte the same.

---

## Question 31 (list-type point). Two Rust list types at the edge

### 1. In one sentence

A Rust function named with `extern` that returns a list gives `graph_runtime::Vector`, while
list inputs and outputs are `graph_std::VecList`: should there be one?

### 2. Background, from zero

`extern name: fn (A, B) => C = rust::path;` names a Rust function; in the language it is a
struct with a field `of` to give and a field `value` to read. `graph_runtime` is the older
runtime crate; `graph_std` is the store library. Both have a list type.

### 3. The problem

A program that passes a Rust function's list result on as an output must convert between the
two. `graph_html::Open` also holds `graph_runtime::Vector<Attr>`, which blocks question 39.

### 4. What other languages do

PyO3 and wasm-bindgen: one Rust type per boundary type, chosen by the stated signature.

### 5. Options

(a) The Rust type of a function's argument or result is the store of the set its signature
states (question 28's rule): `C` is said to be a list, so it is `VecList<…>`, or a pool if `C`
names a set with a pool store. (b) Keep two types and convert.

### 6. Recommendation

(a). No book wording beyond question 28's rule, which already covers it: "`extern name: fn
(A, B) => C`: the Rust types are the stores of `A`, `B` and `C`." Move `graph_html` to
`graph_std::VecList` as part of question 39.

### 7. What it would take to build

Small to medium: change the generated wrapper for `extern fn`, and retire `graph_runtime::Vector`
from the edge.

---

## Question 32. Section 13 details

### 1. In one sentence

Three small choices about how "what is left" of a program is written: the names of constants
the compiler works out, how a program given all its inputs is written, and what the REPL shows
as "waiting".

### 2. Background, from zero

Section 13: after compiling, what is left of a program is still a program in the language,
with every known value written in as a constant. For `pace` (a speed from a distance in km and
a time in hours), the unit km/h is worked out while compiling, and the book writes it as a
constant named `km_per_h`.

### 3. The problem

- The compiler cannot invent the name `km_per_h`. It names the constant by where it sits:
  `pace_speed_unit`. A known struct that is already the value of a name in the program is
  written by that name (`unit: kilometre`).
- "What is left of `given` is its value": built as the whole value written out. It could also
  be written `pace & { distance: …, taken: … }`.
- REPL "waiting": a value worked out in the language from a set whose store is your own Rust
  type (`level.y`, where `level` is a `Reading` kept by your Rust struct) is answered normally;
  only names that need running Rust (an `extern fn`, or looking inside an `extern` type with no
  definition) are shown as waiting.

### 4. What other languages do

GHC's Core output names floated-out constants by place (`lvl_s1x2`); Lisp `macroexpand` writes
the expanded value; the Lean `#reduce` command writes the value itself, not the expression.

### 5. Options and 6. Recommendation

All three built choices stand. They follow from the principles: no invented names; the answer
to "what is `given`" is its value; a store is how a value is kept, not what it means, so a
value kept by your Rust type is answered by its definition in the REPL. Change the book: write
`pace_speed_unit` (or write the unit in place: `unit: { dims: …, short_name: "km/h" }`) instead
of `km_per_h`, and add one sentence to the REPL section: "A name is shown as waiting only when
the answer needs Rust code to run: a Rust function, or a look inside a Rust type with no
definition."

### 7. What it would take to build

Nothing beyond the book text.

# Group E: the library, `fields`, `repr`/`display`, `format`

Questions covered, in this order: 7 (what `fields` lists, and metadata on fields), 14 (how a
value is written out), 27 (derives), 30 (`display` of an exact number), 24 (`format` precision
on exact numbers), 17 (small library details), 16 (order of `not`/`and`/`or`), 23 (`for`
details), 34 (`is` and regex details), 33 (the library written in the language).

Questions 7, 14 and 27 are one design seen from three sides, and the recommendations fit
together. They are written so each can be read alone, so some background repeats.

All outputs below were produced by the current compiler, in a copy of the repository, either by
piping lines into the REPL (`cargo graph repl`) or by a scratch test that compiles a program
and prints `show` (the compiler's own writer of a value) and `type_of` (the set it knows a
value is in).

---

## Question 7, rewritten: a taxonomy of walking and looking inside (with `repr` and `display`)

This replaces the Question 7 section of `E-library.md`, and folds in the decision on `repr` and
`display` (questions 14 and 27) that came while it was being written.

The designer's words (question 7): "for the question 7, I feel like we should have a better
taxonomy of iteration/reflection. Structs that are meant to act like containers should have some
way to iterate over what they consider iteratable and not include the library functions. Like, a
list would provide a .values, a map would provide .entries or whatever. We may be missing a list
primtiive to make this better... not sure."

The designer's words (questions 14 and 27): "same answer for repr and display, you decide what's
important. Though, repr should by default show like some compromise, a shallow view of the
potentially infinite structure, intelligently … python has the same issue but it works still."
Taken by the manager as: every value can be written with `repr` by default, as a shallow, bounded
view of its data fields; a struct may give its own `repr`, which wins; `display` is opt-in.

Every output below was produced by today's compiler in a private copy of the repository, by
piping lines into its REPL (`cargo graph repl`).

---

## 1. In one sentence

Decide three separate things that the book now runs together under "`fields`": how a value says
**what it holds** so that `for` can walk it (a list its members, a set its members, a container
of yours what you choose); how the language lets a program **look inside** any struct (all its
fields, the decided meaning of `fields`); and how library code tells a struct's **data** fields
from its **behaviour** fields (`add`, `eq`, `repr`), so that `by_fields`, the default `repr` and
the REPL use only the data.

---

## 2. Background, from zero

This section explains everything the rest needs. Nothing here assumes the book.

### 2.1 Names, sets, structs

A program is a list of statements `name: pattern;`. Each says that the name lies in the set the
pattern writes. `a: Int32;` says `a` is some 32-bit whole number. `a: 3;` says it is exactly 3. A
type and a value are the same kind of thing: `Int32` is a set of many values, `3` a set of one.

A **struct** is values by name, written in braces:

```
point: { x: 3, y: 4 };
px:    point.x;                // 3
```

A struct is **open**: `{ x: 3, y: 4 }` means "every value whose `x` is 3 and whose `y` is 4,
whatever else it has". A field can be read only when the value is known to have it:
`point.colour` does not build.

A field can be **computed** from the others. Here `w` and `h` are given and `area` is computed:

```
room: { w: 3, h: 4, area: w * h };   // room.area is 12
```

As a value, `room` is the same as `{ w: 3, h: 4, area: 12 }`: a set does not remember how it was
written. That is why the designer decided that "the fields of a struct" means **all** of them,
computed ones included.

`&` combines two structs (the values that meet both), and `..s` inside braces copies the field
statements of `s`:

```
Room:    { w: Int32, h: Int32, area: w * h };
kitchen: Room & { w: 3, h: 4 };          // area 12
above:   { ..point, y: 5 };              // { x: 3, y: 5 }
```

### 2.2 There are no functions; behaviour is a field

The language has no functions and no methods. Anything that "does something" is a struct with
some fields left to give and a field to read. A **tag** is a value equal only to itself
(`tag NotMine;`).

**Operators are fields.** `a + b` reads a field called `add` on each side. That field holds a
struct with two fields to give, `left` and `right`, and one to read, `value`:

```
Vec2: { x: Rational, y: Rational };
Vec2: { add: { left: _, right: _, value: match [left, right] {
    [a & Vec2, b & Vec2] => Vec2 & { x: a.x + b.x, y: a.y + b.y },
    _                    => NotMine,
} } };

p: Vec2 & { x: 1, y: 2 };
q: p + p;                     // { x: 2, y: 4 }
```

`a + b` is short for "combine `a.add` with `{ left: a, right: b }` and read `value`" (and the same
on `b`'s side; the tag `NotMine` means "I don't know this pair"). `==` reads a field `eq`, and
`<`, `>` read `cmp`. So `p` has three fields: `x`, `y` and `add`. I call `x` and `y` **data** (what
the value is) and `add` **behaviour** (what can be done with it). `add` is not one value: its
`left` and `right` are "anything", so it is a set of endlessly many structs, one per pair of
sides.

### 2.3 Lists

A list is a struct of a particular shape. The recent decision names the two shapes:

```
Empty: { len: 0 };
Cons:  { first: _, rest: List, len: rest.len + 1 };
List:  Empty | Cons;
```

`[10, 20]` is short for `{ first: 10, rest: { first: 20, rest: { len: 0 } } }`. `List` mentions
itself, and (decided) holds only what can be built in finitely many steps, so **every list
ends**. The library adds more fields to every list, written in the language from `first` and
`rest`: `sum`, `min`, `max`, `sorted`, `reversed`, and today `repr`. In memory the library keeps a
list in a Rust `Vec`; `first`/`rest` are how the language looks at it, not how it is stored.

### 2.4 Walking: `for`

`for` is the language's only loop. It walks a list from `first`, following `rest` to the empty
list, and what surrounds it says what it builds:

```
xs:      [3, 1, 2];
doubled: [x * 2 for x in xs];                  // [6, 2, 4]   brackets: a list
big:     [x for x & > 1 in xs];                // [3, 2]      a pattern also filters
twice:   { [k, v * 2] for [k, v] in point.fields };   // { x: 6, y: 8 }   braces: a struct
```

In braces, each result is a `[name, value]` pair and gives that field. The pattern `in xs` (no
`for`) is the set of the members of `xs`: `Prime: in [2, 3, 5, 7];` is `2 | 3 | 5 | 7`.

### 2.5 Looking inside: `fields`

Every struct has a field `fields` that the compiler provides: a list of `[name, value]` pairs,
names that are numbers first, then the others in alphabetical order. `keys` is the names alone.

```
point.fields              // [["x", 3], ["y", 4]]
```

Section 7 of the book says "a struct is walked through its `fields`". That is the only way to
walk a struct today.

### 2.6 Maps and sets as data

A **map** is a struct whose field names arrive while the program runs, built from pairs with a
`for` in braces, and read with the library's `get`:

```
incoming: [[Str, Float64] for _ in Finite];          // given by Rust
rates:    { [k, v] for [k, v] in incoming };         // a map (or NotUnique, if a name came twice)
```

A **set made from a list** can be walked (decided): `seen: in ["ann", "bo", "ann"];` is
`"ann" | "bo"`, and `for` walks it, each member once.

### 2.7 Writing a value out: `repr` and `display`

Following Rust, there are two ways to write a value as text. `repr` is like Rust's `Debug`: the
value as you would write it in the language (`[1, "x"]` writes as `[1, "x"]`). `display` is like
Rust's `Display`: text for people (`"x"` displays as `x`, no quotes). The library's `format`
follows Rust's `format!`: `{:?}` writes a value's `repr`, `{}` its `display`.

```
label: (format & { text: "{} of {:?}", with: [2, "three"] }).value;   // "2 of \"three\""
```

Today numbers, texts and Bools have both, lists have `repr`, and a struct has neither until it
gives them.

### 2.8 Words used below

- **Walking** (other languages: iteration): going through what a value holds, one at a time.
- **Looking inside** (other languages: reflection): a program asking what fields a value has,
  without knowing its shape in advance. Used by generic library code: "compare field by field",
  "write every field".
- **Container**: a value whose job is to hold other values: a list, a set, a bag, a tree, a queue.
- **Record**: a value whose job is to have named parts: a point, a room, a quantity.
- **Members**: the book's own word, already used throughout, for what a list or set holds.

---

## 3. The problem

### 3.1 Walking a struct reaches its behaviour

Walking with `fields` works on plain data. With behaviour in the struct it breaks:

```
> dims_a: { m: 1, s: -1 };
> dims_b: { m: 1, s: 0 };
> { [k, x + y] for [k, x] in dims_a.fields, [k, y] in dims_b.fields }
{ m: 2, s: -1 }

> DE: { m: Int, s: Int, eq: { left: _, right: _, value: NotMine } };
> da: DE & { m: 1, s: -1 };
> db: DE & { m: 1, s: 0 };
> { [k, x + y] for [k, x] in da.fields, [k, y] in db.fields }
error E-NO-FIELD: this struct is not known to have the field `add`, so it cannot be a side of
this operator (section 9: both sides must be known to have the field)
```

The second walk reaches the `eq` field and tries to add two operators. This is exactly the
book's units case study (section 11): it joins two `Dims` structs with
`{ [k, x + y] for [k, x] in a.dims.fields, … }`. The day `Dims` copies `..by_fields` to get `==`,
that line stops building. "Not include the library functions", in the designer's words.

The same happens with a list. A list's fields are not only `first`, `rest` and `len`: the library
gives every list `sum`, `min`, `max`, `sorted`, `reversed` and `repr`. A program that walked a list
"as a struct" would meet all of them. Today it cannot even ask:

```
> [1, 2].fields
error E-UNSUPPORTED: not built yet: the library's `.fields` (section 10)
> room: { w: 3, h: 4, area: w * h };
> room.fields
error E-UNSUPPORTED: not built yet: `fields` and `keys` of a struct with computed fields (OPEN_QUESTIONS 7)
```

### 3.2 `by_fields` compares itself

`Point: { ..by_fields, x: Int32, y: Int32 };` is meant to give `==` and `<` that compare field by
field. But `..by_fields` copies `eq` and `cmp` into `Point`, so the fields of a `Point` are `cmp`,
`eq`, `x`, `y`. Comparing "field by field" compares `p.eq` with `q.eq`: operators, which have no
`eq`, so it does not build; and `eq` is the very thing being worked out. Today `by_fields` is not
built at all:

```
> P: { ..by_fields, x: Int32, y: Int32 };
error E-NAME: nothing called `by_fields` is here
```

And `fields` lists behaviour (decided, and as built):

```
> Vec2: { x: Rational, y: Rational, add: { left: _, right: _, value: NotMine } };
> v: Vec2 & { x: 1, y: 2 };
> [k for [k, _] in v.fields]
["add", "x", "y"]
```

### 3.3 Containers of your own cannot be walked

```
> Bag: { items: [Int32 for _ in Finite], members: items };
> b: Bag & { items: [5, 6] };
> [x * 2 for x in b]
error E-NOT-LIST: `for` walks a list, and this is not one
> [x * 2 for x in b.members]
[10, 12]
```

Only lists (and sets made from a list, by a rule of their own) can follow `in`. A tree, a queue
kept as two lists, or a bag cannot say "walk me like this". The designer's point: a container
should choose what it offers to be walked.

### 3.4 Maps: data names share the space with behaviour and with `fields`

A map's names are data, and they live in the same space as the operator fields and the provided
`fields`. Two experiments:

```
> m: { [k, 1] for k in ["add", "x"] };
> m.fields
[["add", 1], ["x", 1]]
> m + m
error E-NEVER: `.value` reads a value whose set is empty

> f: { [k, 1] for k in ["fields", "x"] };
> f.fields
1
```

In the first, a key that happens to be called `add` is taken as the map's `+` operator. In the
second, a key called `fields` hides the provided `fields`, so walking the map gives `1`. This is
the same mistake JavaScript made with plain objects as dictionaries (a key called `__proto__` or
`constructor` collides with the language's own), and the reason it later added a separate `Map`.

### 3.5 Writing a value out has no default

```
> point: { x: 3, y: 4 };
> (format & { text: "{:?}", with: [point] }).value
error E-NO-FIELD: this struct gives no `repr`, so it cannot be written that way (section 10)
```

The designer now wants every value writable with `{:?}`, as a shallow view. That view must write
data and leave out behaviour (`add`, `eq`, and the struct's own `display`), so it needs the same
data/behaviour line as `by_fields`.

### 3.6 The real shape of the problem

One word, "fields", is doing three jobs:

| Job | Who chooses | Wants |
| --- | --- | --- |
| walking: `for x in c` | the container | its members, nothing else |
| looking inside: tooling, `get` | the language | every field, honestly |
| comparing, writing out, the REPL | library code | the data fields only |

---

## 4. What other languages do

### Rust

Walking and looking inside are completely separate, and Rust has no looking inside while running.

```rust
for x in &v { }                         // IntoIterator: the container chooses
for (k, v) in &map { }                  // a HashMap walks pairs
map.keys(); map.values();               // views, chosen by the container
#[derive(Debug, PartialEq)]             // looking inside, at compile time, by a macro
struct Point { x: i32, y: i32 }
```

`for x in c` calls `c.into_iter()`, a method of a trait. A struct that does not implement it
cannot be walked. A container can offer several walks (`iter`, `iter_mut`, `into_iter`,
`keys`, `values`) for ownership reasons that do not exist here. A derive sees only data, because
methods are not fields. Fit: the shape (walking chosen by the container, a protocol `for` reads)
fits well and is what operators already do here. The derive does not carry over: here behaviour
*is* in fields, so a derive must be told which fields are behaviour.

### Python

```python
for x in xs: ...              # xs.__iter__(): the container chooses
for k in d: ...               # a dict walks its KEYS
for k, v in d.items(): ...    # pairs, asked for
dataclasses.fields(p)         # looking inside: data fields only (methods live on the class)
vars(p)                       # p.__dict__: every attribute
repr(p)                       # Point(x=3, y=4) for a dataclass; <Point object at 0x…> otherwise
```

The walking protocol lives in a reserved name space (`__iter__`), apart from data attributes.
Looking inside is done by functions *outside* the value (`vars`, `dataclasses.fields`), not by an
attribute of it, so a dict key or attribute called `fields` cannot collide with it. `dict`
walking keys is often regretted (people almost always want `items()`). Fit: the protocol idea
fits; the separation of namespaces is not available here (one namespace: fields), so collisions
must be dealt with by rule.

For writing out: `repr` exists on every object; `reprlib` gives a bounded view (defaults:
`maxlevel` 6, `maxlist` 6, `maxdict` 4, `maxstring` 30, `maxother` 30). Plain `repr` of a list that
contains itself writes `[[...]]`. `str()` falls back to `repr()` when a class gives no `__str__`.

### JavaScript

The closest to the designer's words: arrays give `values()`, maps give `entries()`.

```js
for (const x of arr) {}                  // arr[Symbol.iterator] = arr.values
for (const [k, v] of map) {}             // map[Symbol.iterator] = map.entries
Object.keys(o); Object.entries(o);       // looking inside, from OUTSIDE the object
```

The protocol key is a `Symbol`, a name that no text can equal, so it never collides with data.
Looking inside is a function on `Object`, again outside the value. A plain object is not
walkable with `for…of` (only with `for…in`, which walks keys and is a known trap). Fit: the
taxonomy fits exactly; the `Symbol` trick would need a second kind of field name here.

### Haskell

```haskell
class Foldable t where foldr :: (a -> b -> b) -> b -> t a -> b   -- walking: chosen per container
data Point = Point { x :: Int, y :: Int } deriving (Eq, Show, Generic)  -- looking inside
```

Two different libraries: `Foldable`/`Traversable` for walking what a container holds; `Generic`
(or `Data`) for looking at the shape of any record, used by derives. A record holding a function
cannot derive `Eq` or `Show`: the compile fails. `Show` is unbounded; GHCi prints with `show`.
Fit: the clean separation (walking ≠ looking inside) is the lesson. Haskell avoids the
data/behaviour problem by never putting behaviour in records; this language does put it there.

### Swift, Kotlin, C#

```swift
for x in seq { }                         // Sequence protocol: makeIterator()
Mirror(reflecting: p).children           // looking inside, from outside
```

Kotlin `Iterable` / `operator fun iterator()`; C# `IEnumerable` / `GetEnumerator()` and, apart,
`typeof(T).GetProperties()`. Same split everywhere: a protocol member for walking, a separate
facility for looking inside. Swift's default `print` of a struct writes its stored properties via
`Mirror`, which is exactly "a default `repr` of the data fields".

### Go

```go
for i, x := range slice {}    // positions and members
for k, v := range m {}        // pairs, in a deliberately random order
reflect.ValueOf(p).NumField() // looking inside, from outside
fmt.Printf("%v %+v", p, p)    // a default writer for every value: {3 4}, {x:3 y:4}
```

`range` works only on built-in containers (since Go 1.23 also on functions that yield). Go
randomises map order so nobody relies on it. Every value has a default writer.

### Clojure

Everything walkable answers `seq`, which gives a sequence: a map's `seq` is its entries
(`[k v]` pairs), a set's its members. A record is also a map, so walking a record walks its
fields. Fit: "everything walkable gives one list-like thing" is the idea recommended below; but
Clojure's records-are-maps is the same conflation as this language's maps-are-structs.

### CUE and Jsonnet

The nearest relatives: open structs, values and types one lattice.

```cue
for k, v in s { (k): v * 2 }       // CUE walks a struct's regular fields
_hidden: 1                          // not listed, not exported
#Def: {}                            // definitions: not listed
```

```jsonnet
{ hidden:: 1, shown: 2 }            // `::` hides a field from output and std.objectFields
std.objectFields(o); std.objectFieldsAll(o)   // visible fields only; all fields
```

Both answer the data/behaviour question with a **mark on the field**: CUE by spelling (`_x`,
`#X`), Jsonnet by the colon (`::`). Jsonnet has the exact pair the designer decided on:
`objectFieldsAll` (everything) beside `objectFields` (what is meant to be seen). Functions are
fields in Jsonnet too (`add(a, b):: a + b` is usually written hidden), which is our situation.
Fit: the mark is the right idea; a new colon or a spelling rule would be new syntax or a magic
spelling, so here the mark is better written as an ordinary field value (section 5, part C).

### What this teaches

1. Every language with a protocol for walking lets the **container** say what it holds, and
   `for` reads that, as `a + b` reads `add` here.
2. Every language keeps **looking inside** apart from walking, and most keep it outside the value
   so data names cannot collide with it.
3. Languages that put behaviour in fields (Jsonnet, JavaScript) **mark** the behaviour, and their
   "list the fields" tools skip it.
4. A default writer exists on every value in Python, Go, Swift; Rust and Haskell require a
   derive. Bounded writers (Python's `reprlib`) cap depth, members and text length.

---

## 5. Options

The design has four parts: A (walking), B (looking inside), C (data and behaviour), D (writing a
value out), plus E (the "missing list primitive") and F (maps). Each part's options are below.

### Part A: walking

**A1. Keep the book.** `for` walks lists, and sets made from a list by a rule of their own. A
struct is walked through `fields`. Consequences: the problems of 3.1 and 3.3 stay; the set rule is
an exception the designer dislikes.

**A2. Explicit lists, no protocol.** `for` walks lists only. Containers offer lists as ordinary
fields with conventional names: `bag.items`, `s.members`, `m.entries`; the program names one:
`for x in bag.items`. Consequences: simplest compiler; no new rule; a set needs `.members` written
(the book's `for` over a set changes); generic code ("count anything walkable") must agree on a
name anyway, so a convention appears, just unenforced.

**A3. A protocol: `for` reads one field, `members` (recommended).** `for p in c` walks the list
`c.members`. A list gives `members` itself (in the library's definition, so not built into the
compiler):

```
Empty: { len: 0, members: [] };
Cons:  { first: _, rest: List, len: rest.len + 1, members: [first, ..rest] };
```

`[first, ..rest]` is the list itself, written again from its parts. `for` reads `members` once and
then walks that list by `first` and `rest`; it never asks the result for its `members`, so there is
no regress, just as `a + b` reads `add` once. The pattern `in c` reads the same field: `in c` is
some member of `c.members`, so `x is in bag` works where `for x in bag` does.

- A list: `members` is itself. Nothing changes for any list in the book.
- A set made from a list: `members` is its members, each once, in the set's order (question 36
  chooses that order). The book's "for walks it" becomes this rule instead of an exception.
- A container of yours: says it. `Bag: { items: [Int32 for _ in Finite], members: items };` then
  `[x * 2 for x in b]` is `[10, 12]`. A tree: `members: [..left.members, value, ..right.members]`
  (with part E).
- A record such as `point`: has no `members`, so `for p in point` does not build, with the error
  "`point` has no `members`; to walk its fields, walk `point.fields`".
- Numbers, Bools, tags: no `members`. Texts: no `members` either; walk `t.chars` (Rust's choice:
  "character" could mean bytes, code points or graphemes, so say which).
- Consequence for names: any struct with a field called `members` that is a list becomes walkable.
  That is the same bargain the operators already made (any struct with a field `mul` can be
  multiplied); it is a meaning, not a reserved name.
- Cost: every walk of a list reads `xs.members`, which the list's store answers as the list
  itself (section 10 lets a store answer a field faster than its definition), so nothing is copied.

**A3′. The same with another name.** The designer wrote `values`. The reasons for `members`:
(1) the book already says "member" for what a list and a set hold, everywhere ("the member at
position `i`", "each member once"); (2) `in` means "member of", so `for x in c` reads "for each
member `x` of `c`"; (3) `value` (singular) is already the output of every library struct and
operator (`(wrap & …).value`), and `values` beside it invites typos; (4) in Python, Rust and
JavaScript `values` of a map means the values without their names, so it would mislead when maps
are discussed; (5) question 36's recommendation already gives sets `members`. If the designer
prefers `values`, nothing else in the design changes.

**A4. `for` over a record walks its data fields by default.** Then `for [k, v] in point` works.
Consequence: a default that a container must override, and in a set language a field cannot be
overridden, only narrowed: a struct that says `members` and also has a default from the library
would have two different `members` and be empty. It needs a special case. Rejected.

### Part B: looking inside

**B1. `fields`: every field, as decided; drop `keys` (recommended).** `fields` lists every field the
value is known to have, given, computed, copied, from the library's definitions it is in (a list's
`sum`), operators included, as `[name, value]` pairs. It does not list `type`, `graph` and `fields`
itself, which every value has because the language provides them: they are about the value, not
part of it (and listing `fields` inside `fields` would never end). `keys` goes: it is
`[k for [k, _] in s.fields]`, and every provided name is one more name a map's data cannot use
(3.4). Looking inside is for tools and library code; nothing walks a container through it.

**B2. `fields` outside the value**, as Python's `vars(p)` and JavaScript's `Object.keys(o)`:
`(fields_of & { of: p }).value`. Removes the collision of 3.4 entirely. But it is still provided by
the compiler (the language cannot list fields any other way), so it is the same magic in another
place, and every use is longer. `type` and `graph` would have to move too. Not worth it now; see F.

### Part C: data and behaviour

**C1. No mark.** `by_fields` and the default writer use every field. They cannot work on any
struct with an operator, including a struct that copies `by_fields`. Rejected.

**C2. Guess by shape.** "A field whose value has `left` and `right` is an operator." A binary
tree node `{ left: Tree, right: Tree, value: Int32 }` has that shape and would silently be left out
of `==`, making two different trees equal. Rejected.

**C3. Guess by "holds one value".** A field is data when it holds one value once the struct's
given fields are known; it is behaviour when it still waits for fields of its own (`add` waits for
`left` and `right`). This is a real property, not a shape, and it lines up with Rust and Haskell
(you cannot compare a function). But: the compiler must provide it (the language has no pattern
for "exactly one value"), so it is magic; and a data field left waiting by mistake would be
silently skipped by `==`, a wrong answer with no error. Rejected.

**C4. A mark in the behaviour field's own value (recommended; the designer's metadata idea, as in
the earlier analysis).** The library has a tag and two shapes that behaviour fields copy:

```
tag Behaviour;
operator: { role: Behaviour, left: _, right: _ };     // add sub mul div rem eq cmp
shown:    { role: Behaviour, text: Str };             // repr and display (part D)
```

An operator field is written `add: { ..operator, value: match [left, right] { … } }`. The data
fields of a value are then one line of the language:

```
data: { of: {}, value: [[k, w] for [k, w] in of.fields, w is { role: Behaviour }: false] };
```

(`{}` is every struct; the condition after the comma keeps a pair only when it holds.) It runs
today, and it fixes the walk of 3.1:

```
> tag Operator;
> Behaviour: { role: Operator };
> operator: { role: Operator, left: _, right: _ };
> data: { of: {}, value: [[k, w] for [k, w] in of.fields, w is Behaviour: false] };
> DM: { m: Int, s: Int, eq: { ..operator, value: NotMine } };
> ea: DM & { m: 1, s: -1 };
> eb: DM & { m: 1, s: 0 };
> { [k, x + y] for [k, x] in (data & { of: ea }).value, [k, y] in (data & { of: eb }).value }
{ m: 2, s: -1 }
```

(The run used the earlier analysis's names, `Operator` and `Behaviour`; the recommendation renames
the tag to `Behaviour` and drops the separate definition, since `{ role: Behaviour }` says it.)

Consequences:
- Forgetting the mark is loud: `by_fields` then compares an operator, which has no `eq`, and the
  program does not build; the error can say "mark it with `..operator`".
- Only a field whose value is a struct can carry the mark. Every behaviour field is one
  (operators; and `repr`/`display` in part D). A data field cannot be hidden from `==` this way
  (Jsonnet's `::` can); a struct that wants that writes its own `eq`.
- The compiler learns nothing: `+` still reads `add`. Only library code reads `role`.
- Every operator in the book gains `..operator` (about fifteen places), one token longer than
  `left: _, right: _` and saying what the field is.

**C5. Let walking replace the mark.** The manager asked whether `members` could do the job: a
struct lists its own data, `by_fields` compares that. For a container, comparing `members` is
indeed right (two bags are equal when they hold the same). But a record (a `Point`) is not a
container: it would have to write `members: [x, y]` by hand, which loses the names and is exactly
what a derive exists to avoid. So walking does not replace the mark; the two answer different
questions. Rejected as a replacement.

### Part D: writing a value out (`repr` and `display`), as now decided

The decision: every value can be written with `{:?}`, as a shallow, bounded view of its data; a
struct may give its own `repr`, which wins; `display` is opt-in.

**How "which wins" is said without a special case.** If the library gave every struct a `repr`
field, a struct that also gives its own would have two different `repr`s, and `&` would leave
nothing: in a set language a field cannot be overridden, only narrowed. So the default is not a
field. Instead `format`'s `{:?}` asks, the way section 5's `area_of` asks whether a value has an
`area`:

```
{:?} of v   is short for   match v {
    r & { repr: _ } => r.repr.text,          // the value gives its own
    other           => (view & { of: other }).text,   // the library's shallow view
}
```

"Every value can be written" is true, "its own wins" is true, and no rule beyond `match` is used.
`v.repr` itself builds only when `v` gives one, like any field.

**D1. `repr` and `display` hold a marked text (recommended).** They hold a `shown`, a struct with
`role: Behaviour` and a `text`:

```
Quantity: { display: shown & { text: (format & { text: "{} {}", with: [amount, unit.short_name] }).value } };
```

`{}` reads `v.display.text`, `{:?}` reads `v.repr.text` when there is one. Because `display` is
marked, the shallow view of a quantity does not write its own display text among its fields.
Numbers, texts and Bools have `display` (and `repr`) of the same shape, provided: `3.display.text`
is `"3"`. Nobody normally writes `.display.text`; they write `format`.

**D2. `repr` and `display` hold a bare text** (the manager's literal wording). Shorter to write
(`display: (format & …).value`). But a text cannot carry the mark, so the shallow view of a struct
that gives `display` and not `repr` writes the display text as one of its fields:
`{ amount: 50, display: "50 km/h", unit: {…} }`. Rust's derived `Debug` never shows `Display`. To
avoid it the view would have to skip the names `repr` and `display` by spelling, which is a magic
spelling. If the designer accepts the extra field in the view, D2 is fine; otherwise D1.

**The shallow view, `view`.** A library struct: given `of`, it gives `text`. Its rules:

| The value | Written |
| --- | --- |
| a number, text, Bool | as written in the language: `3`, `1 / 3`, `"a\"b"`, `true` (the text-making is provided) |
| a tag | its name: `NotMine` |
| a value that gives `repr` | its `repr.text` |
| a value with `members` (a list, a set, a container of yours) | its members in brackets: `[1, 2, 3]` |
| any other struct | its data fields (C4), in `fields` order: `{ x: 3, y: 4 }` |
| a field that holds a set, or a value not known (REPL, compile time) | the set, as written: `Int32`, `Float64 & >= 0` |

Bounds (proposed exact defaults):

- **Depth 4.** The value itself is level 1. A struct or container at level 5 is written `{…}` or
  `[…]`. A quantity, the deepest thing in the book, needs 3 (`quantity.unit.dims.m`).
- **10 members or fields.** A list with more is written as its first 10 and `… 90 more`:
  `[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, … 90 more]`. A struct with more than 10 data fields likewise.
- **60 characters of a text.** A longer text is written as its first 60 and `…` before the closing
  quote: `"Lorem ipsum…"`.
- **`{:#?}` writes everything**, with no bounds, one field per line, like Rust's pretty `Debug`.
  It is the way out of the bounds.

Python needs `[...]` for a list that contains itself. Here there are no such values (every value
is built in finitely many steps, decided), so the bounds are about size only, never about cycles.
A computed field written by the view is worked out (writing `room` works out `area`), but only to
the depth shown, so a deep value costs only what is written.

Why these numbers: Python's `reprlib` uses 6 levels and 6 members with 30-character texts, tuned
for one-line error messages; Rust and Haskell have no bounds. A REPL line wants a little more than
`reprlib` (a whole `Dims` has 7 fields, a list of 10 readings is common), and depth 4 shows every
value in the book whole.

A container of yours is written as its members, so `b` above writes `[5, 6]`, like a list. Its
other data fields are not shown; one that wants them gives `repr`. This is how Rust's `Debug` of a
`Vec` and Python's `repr` of a dict subclass behave.

**`display` is opt-in.** Numbers, texts and Bools have it. Lists, tags and structs do not, unless
they give it, so `{}` of a `point` does not build, as in Rust (`Vec` has no `Display`). Python's
`str()` falls back to `repr()`; Rust deliberately does not, so that text meant for people is always
chosen. Follow Rust.

**The REPL.** Section 13 already says the REPL shows the value itself, written in the language,
not its `repr`. Keep that, and make it this view: the REPL writes every answer with `view`
(depth 4, 10 members, 60 characters), leaves out behaviour fields, and does **not** use a struct's
own `repr` (which need not be the language, `50 km/h`). `:full name` writes it with no bounds.
Today's REPL already leaves `add` out (`v: { x: 1, y: 2 };`).

### Part E: "We may be missing a list primitive"

Examined against what containers need to say their `members`:

1. **Joining lists (real gap).** The book allows `..xs` only as the rest, at the end of brackets:

   ```
   > [..xs, ..ys]
   error E-SYNTAX: `..rest` is the rest of the list, so it comes last in the brackets
   > [0, ..xs, 9]
   error E-SYNTAX: `..rest` is the rest of the list, so it comes last in the brackets
   ```

   A tree's members are its left members, its value, then its right members. Today that is written
   with two `in` parts, which flatten: `[m for part in [left.members, [value], right.members], m in
   part]`. Section 15 already does this (`nodes: [n for part in [[opening], …, [closing]], n in
   part]`). Proposal: `..xs` may stand anywhere in brackets, any number of times; `[a, ..xs, b,
   ..ys]` is short for that flattening `for`. No new meaning, only notation, and the list's
   `[x, ..rest]` is the case where the spread comes last. As a pattern, `[p, ..more]` stays as it
   is (only one `..`, last), since splitting a list two ways has many answers.
2. **Positions with members.** Walking `[[i, xs[i]] for i in 0..xs.len]` already works (section 7).
   Not a gap.
3. **Lazy views, without copying.** `members: items` is the same list; a `members` written with
   `for` is worked out only as far as the walk reads it, since the language is lazy. Not a language
   gap, but a compiler duty: walking `c.members` where `members` is itself a `for` must become one
   loop in Rust, not a loop that fills a `Vec` and a second loop over it.
4. **Order.** Every `members` is a list, so every walk has an order. Sets need one fixed by the set
   (question 36: `cmp` order, so equal sets walk the same); maps walk `fields` order. There is no
   "unordered walk", and none is needed.
5. **A "walkable" interface.** `Walkable: { members: List }` is ordinary. Not a gap.

So the designer's hunch points at something real, joining, but it is notation, not a primitive.
The list stays the one thing walked.

### Part F: maps

A map is a struct whose names are data. So it cannot also have a field `members` that says how it
is walked: a name `"members"` could arrive. Two options:

**F1. A map stays a struct (recommended for now).** Its entries are its fields, so it is walked
through `fields`: `for [k, v] in rates.fields`. Nothing here is behaviour, so `fields` is exactly
its entries. Fix 3.4 by a rule that already exists in spirit: a pair whose name is one the
language provides (`type`, `graph`, `fields`) is refused as section 10 refuses a field of that
name; for pairs that arrive from Rust, the result is `NotUnique`, as for two pairs that give one
name different values. A known map with a key called `add` is still read by `+`; that is what
"a map is a struct" means, and it can only happen with names known when compiling.

**F2. A map becomes a container**, the designer's "a map would provide .entries": the library's
`Map: { entries: [[Str, _] for _ in Finite], members: entries }`, read with `get`, made with a
new form. Then `for [k, v] in m` works and data names never meet behaviour (JavaScript's `Map`,
Python's `dict`). But it undoes the decided "map is a struct" (section 10, question 35's mixing of
known fields with arriving ones, `get` on any struct), and the `for` in braces would make two
different kinds of thing. A larger change, for its own question.

---

## 6. Recommendation

**One design, three words: `members` is what a container holds (it chooses); `fields` is what any
struct has (the language says, all of it); the data fields are the ones not marked as behaviour
(library code reads them).** Concretely: A3 (`members`), B1 (`fields` all, drop `keys`), C4 (the
`role: Behaviour` mark), D1 (marked `repr`/`display`, the shallow `view` with depth 4, 10 members,
60 characters, `{:#?}` unbounded, `display` opt-in, the REPL uses `view`), E1 (`..xs` anywhere in
brackets), F1 (maps stay structs, walked through `fields`).

Reasons:
- It answers the designer's three points: containers say what they hold (`members`); walking never
  meets library fields or operators; the "missing primitive" is joining, added as notation.
- It adds no new idea. `for` reads `members` as `+` reads `add`. The default `repr` is a `match`,
  like `area_of`. The mark is a field holding a tag. `List`'s `members` is written in the library.
- It removes a special case (sets walked by a rule of their own) and a reserved name (`keys`).
- It matches what every language surveyed does: a walking protocol owned by the container, looking
  inside kept apart, behaviour marked where it lives in fields (Jsonnet), a bounded default
  writer (Python's `reprlib`).

### The book, rewritten

**Section 2, patterns table:**

> | `in xs` | every member of `xs`: of a list, or of anything with `members` (section 7) |

**Section 4, Lists**, first paragraph:

> A list is a struct. The empty list is `Empty`, `{ len: 0 }`. Any other list is a `Cons`, with
> `first`, its first member; `rest`, the list of the others; and `len`, which is `rest.len + 1`.
> Every list also has `members`, which is the list itself (section 7).

**Section 6, "What is looked at is what is known":** "reading a field, taking it apart, listing its
fields (section 10), and the fields below."

**Section 7, replacing the opening through the end of "Structs":**

> ## 7. Walking with for
>
> `for p in c` walks the members of `c`: the list `c.members`, from its `first`, following `rest`
> until the empty list. Anything with `members` that is a list can be walked. A list's `members` is
> the list itself, a set made from a list gives its members (section 8), and a struct of yours says
> what it holds:
>
> ```
> Bag:  { items: [Int32 for _ in Finite], members: items };
> b:    Bag & { items: [5, 6] };
> more: [x * 2 for x in b];                 // [10, 12]
> ```
>
> `for` reads `members` once, as `a + b` reads `add` once (section 9). What is around it says what
> it writes:
>
> | Written | Writes |
> | --- | --- |
> | `[e for p in c]` | a list: `e` for each member kept, in order |
> | `{ e for p in c }` | a struct: each `e` is a `[name, value]` pair, and gives that field |
>
> ```
> xs:      [3, 1, 2];
> doubled: [x * 2 for x in xs];             // [6, 2, 4]
> ```
>
> (pattern, conditions, two `in` parts: unchanged.)
>
> A struct that is not a container has no `members`, and is not walked: `for p in point` does not
> build. Its fields are a list, `point.fields` (section 10), and that list is walked:
>
> ```
> prices: { apple: 3, pear: 2 };
> counts: { apple: 4, pear: 5 };
> cost:   { [k, p * c] for [k, p] in prices.fields, [k, c] in counts.fields };
>                                           // { apple: 12, pear: 10 }
> twice:  { [k, v * 2] for [k, v] in point.fields };     // { x: 6, y: 8 }
> ```
>
> `fields` lists every field, operators included. To walk only the data of a struct that also has
> behaviour, walk `(data & { of: s }).value` (section 10). A text is not walked either: walk its
> `chars`.
>
> (Two pairs with one name: unchanged.)

**Section 8**, the listed-set paragraph: "A set made with `in` from a list can be listed too, since
its members are finitely many: its `members` is a list of them, each once, and its `len` counts
them, so `for` walks it (section 7)."

**Section 9**, the operator example and `by_fields`:

> ```
> Vec2: { add: { ..operator, value: match [left, right] {
>     [a & Vec2, b & Vec2] => Vec2 & { x: a.x + b.x, y: a.y + b.y },
>     _                    => NotMine,
> } } };
> ```
>
> `..operator` brings `left` and `right`, the two sides, and marks the field as behaviour
> (section 10), so that library code that compares or writes the data of a `Vec2` leaves it out.
> …
> The library's `by_fields` gives both, comparing the data fields one by one, in the order of
> `fields`: `Point: { ..by_fields, x: Int32, y: Int32 };`. Its own `eq` and `cmp` are behaviour,
> so they are not compared.

**Section 10**, table "What a value already has":

> | any value | `type` `graph` |
> | a number | `abs` `floor` `ceil` `round` `float` `float32`, and `add` `sub` `mul` `div` `rem` `eq` `cmp` `repr` `display` |
> | a list | `members` `sum` `min` `max` `sorted` `reversed` (`first`, `rest` and `len` are its own) |
> | a text | `len` `trim` `upper` `lower` `chars` `int` `float`, and `repr` `display` |
> | a Bool | `repr` `display` |
> | a struct | `fields` |
> | a set made from a list | `members` `len` |

Reserved names: "`type`, `graph` and `fields`: no struct of yours may have a field of that name,
and a pair that gives one does not make a field (section 7)."

Section 10, new subsection after the table, **"Walking, looking inside, and data"**:

> Three things are kept apart.
>
> - **What a value holds** is its `members`, a list, and it is the value's own choice. `for` and
>   `in` read it (section 7). Lists and sets made from lists have it; a struct of yours gives it
>   when it is a container.
> - **What a struct has** is its `fields`: a list of `[name, value]` pairs, one for every field
>   the struct is known to have, given or computed, copied or from another piece, operators
>   included. Names that spell a number come first, in order, then the others in alphabetical
>   order. `type`, `graph` and `fields` are not listed: they are about the value, not part of it.
> - **Which fields are data.** A field that is behaviour says so in its value: it copies the
>   library's `operator` (for `add` … `cmp`) or is a `shown` (for `repr` and `display`), both of
>   which have `role: Behaviour`. The library's `data` gives the pairs of `fields` whose value
>   is not `{ role: Behaviour }`:
>
>   ```
>   tag Behaviour;
>   operator: { role: Behaviour, left: _, right: _ };
>   shown:    { role: Behaviour, text: Str };
>   data:     { of: {}, value: [[k, w] for [k, w] in of.fields, w is { role: Behaviour }: false] };
>   ```
>
>   `by_fields` compares `data`, the default writing of a value (below) writes it, and so does
>   the REPL (section 13).

Section 10, replacing the `repr`/`display` bullet:

> - `repr` and `display` follow Rust's `Debug` and `Display`. Each holds a `shown`, whose `text`
>   is the text. `format`'s `{:?}` writes a value's `repr.text` when it gives a `repr`, and
>   otherwise the library's `view` of it: numbers, texts and Bools as written in the language, a
>   tag by its name, a value with `members` as its members in brackets, any other struct as its
>   data fields in braces, a set as written. `view` is shallow: below four levels a struct is
>   written `{…}` and a list `[…]`, after ten members or fields it writes `… N more`, and after
>   sixty characters a text is cut with `…`. `{:#?}` writes all of it. `display` is chosen, never
>   made up: numbers, texts and Bools have it, and a struct only when it gives it, so `{}` of a
>   struct without one does not build. A quantity (section 11) gives
>   `display: shown & { text: (format & { text: "{} {}", with: [amount, unit.short_name] }).value }`.
> - `fields` (see "Walking, looking inside, and data" above). `keys` is gone: it is
>   `[k for [k, _] in s.fields]`.

`by_fields` row of the second table: "| `by_fields` | (copied in with `..`) | `eq` and `cmp` that
compare the data fields (`data`) one by one |". Add a row: "| `data` | `of` (a struct) | `value`:
the pairs of `fields` that are data |".

Section 10, Lists:

> ```
> Empty:  { len: 0, members: [] };
> Cons:   { first: _, rest: List, len: rest.len + 1, members: [first, ..rest] };
> List:   Empty | Cons;
> Finite: List;
> ```

Section 10, maps: "A map's fields are not known, so it is read with `get`, and walked through its
`fields`, which are its entries: `[k for [k, _] in rates.fields]` are its names."

**Section 11**: each of `add`, `sub`, `mul`, `div`, `cmp` becomes `{ ..operator, value: match
[left, right] { … } }`. The `dims` joins keep `a.dims.fields` (`Dims` is all data); if `Dims`
ever takes `..by_fields`, they become `(data & { of: a.dims }).value`. The REPL comment "50 km/h"
becomes possible with `display` above: `(format & { text: "{}", with: [trip / time] }).value` is
`"50 km/h"`.

**Section 13**, REPL bullet: "The answer is the value itself, written in the language by the
library's `view` (section 10): data fields only, four levels deep, ten members, sixty characters
of a text. It is not the value's own `repr` or `display`: those are fields like any other, and you
see them by asking for them. `:full name` writes a value with no bounds."

**Section 15**, `el`'s nodes, with joining:

> `nodes: [opening, ..[m for child in children, m in child], closing],`

**Section 4**, list notation table, with E:

> | `[1, ..xs, 2, ..ys]` | the members of each in turn: `..` before a list in brackets puts its members there |

and replace "`..` before a list in brackets always means 'this list is the rest'" by "`..` before a
list in brackets puts its members there; at the end, that list is the rest. In a pattern, `..`
comes only last."

**Section 16**: drop the `by_fields`/`fields` line from "Waiting on an open question".

**Library (`library.graph`)**: `List` as above, with `repr` removed from it (`view` writes lists);
`Struct: { fields: Finite }` (no `keys`); the operator fields of numbers, texts, Bools and lists
written with `..operator`; `same` compares `data` instead of `fields`; new `Behaviour`,
`operator`, `shown`, `data`, `by_fields`, `view`.

`by_fields` in the language:

```
by_fields: {
    eq:  { ..operator, value: match [left, right] {
        [a & {}, b & {}] => (data & { of: a }).value == (data & { of: b }).value,
        _                => NotMine,
    } },
    cmp: { ..operator, value: match [left, right] {
        [a & {}, b & {}] => (order & { a: (data & { of: a }).value,
                                       b: (data & { of: b }).value }).value,
        _                => NotMine,
    } },
};
```

Two lists of `[name, value]` pairs compare member by member, so this is "field by field", in the
order of `fields`. Computed fields are data and are compared too (for `eq` that changes nothing;
for `cmp` a `Room` is ordered by `area` first, since `area` comes before `h` and `w`; the book
should say so: there is no "order written" in a language whose statements have no order).

### What the designer is asked to confirm

1. The name `members` (or `values`, which changes nothing else).
2. D1 (`repr`/`display` hold a marked `shown`, so a struct's display text never appears in its
   default view) over D2 (bare texts, shorter, but the view then shows `display: "50 km/h"`).
3. The bounds: depth 4, 10 members or fields, 60 characters, `{:#?}` unbounded.
4. Maps stay structs (F1) for now; a container map (F2) would be its own question.

---

## 7. What it would take to build

- **`members` and `for`/`in`** (small to medium). `for` and the pattern `in` read `c.members`; the
  library's `List` gains `members`; `VecList` answers it as the same list (no copy); the old
  "listed set" walk becomes `members` of such a set. Error message for a value without `members`
  pointing at `fields` or `chars`. Risk: the walk of a list must still compile to a plain loop over
  the `Vec`; a test should check the generated Rust is unchanged for every list example.
- **`fields` of every struct** (medium, a few hundred lines). Today it is not built for lists or
  structs with computed fields (3.1). It must keep each pair's value lazy, so that filtering by
  `role` never works out an operator's `value` (which waits for `left`). The prototype shows given
  fields are already lazy. Refuse pairs that name `type`, `graph` or `fields` (3.4). Drop `keys`.
- **The mark, `data`, `by_fields`, `same`** (small: about 30 lines of `library.graph`, already
  shown to run). About fifteen operator definitions in the book, the case studies and the library
  gain `..operator`.
- **`view`, `{:?}`, `{:#?}`, `display`** (medium). `format` asks `repr` by `match`, else `view`;
  `view` is written in the language over `data` and `members`, with the bounds as fields of `view`
  (so a program could use `view & { depth: 8 }`); writing numbers and texts stays provided. Lists
  lose their own `repr`. The REPL's writer becomes `view`, plus `:full`. Every test that reads
  `.repr` or `.display` as a text changes to `.repr.text` or to `format`.
- **`..xs` anywhere in brackets** (small). Parser change and a rewrite to the flattening `for`
  that already works; the case study's `nodes` and any tree example use it.
- **Book**: sections 2, 4, 6, 7, 8, 9, 10, 11, 13, 15, 16 as above.
- **Main risk**: `fields` of a list now lists library fields (`sum`, `min`, `members`, …). Code that
  walks a list through `fields` meets them; the answer is that nobody should, since lists are
  walked through `members`, but it should be checked that no library definition does (today `same`
  and `get` read `fields` only of non-lists).

## Question 14. How is a value written out (the REPL and the compiler's writer)?

> Superseded in part: you decided `repr` and `display` on 2026-11-21; the Question 7 section above now carries the full design for both.

### 1. In one sentence

When the REPL (or a test) asks for a known value such as `trip / time`, what text should it
write, given that the value has operator fields (`add`, `mul`, …) that cannot be written as one
value?

### 2. Background, from zero

There are **two different writers** in this story, and the question is about the second.

**Writer 1: the language's own fields `repr` and `display`.** Decided earlier, following Rust:
`repr` (like Rust's `Debug`) is a text that writes a value as the language would;
`display` (like Rust's `Display`) is a text for people. Numbers, texts and Bools have both;
lists have `repr`; tags have `repr`. **A struct has neither until it gives them**, exactly as
it has no `+` until it gives `add`. `format`'s `{}` reads `display` and `{:?}` reads `repr`:

```
(format & { text: "{} of {:?}", with: [2, "three"] }).value   // "2 of \"three\""
```

This is what the designer means by "you have to implement repr or display", and it is already
what the book says and the compiler does:

```
lab2: (format & { text: "{}", with: [p] }).value;     // p a Vec2
BUILD ERROR: E-NO-FIELD: this struct gives no `display`, so it cannot be written that way
```

**Writer 2: the compiler's own writer, used by the REPL and by tests.** When you type a
question at the REPL, it answers with "the value itself, written in the language" (decided in
question 27: not its `repr`). Inside the compiler this is `BookProgram::show(path)`, which
walks the value and writes every field. It is not a field of the language; it is the tool
telling you what something is.

**Operator fields are sets of many values.** In `Quantity` (section 11), `add` is

```
add: { left: _, right: _, value: match [left, right] { … } }
```

`left: _` means "left could be anything". So `trip.add` is not one struct; it is the set of
all structs `{ left: L, right: R, value: … }` for every possible `L` and `R`. Writing it "as a
value" would mean writing infinitely many structs. That is the sense in which it is
"infinite". It can only be written as its definition.

### 3. The problem

Today writer 2 writes every field, so it reaches `add` on any quantity and fails. Real
outputs, with section 11 loaded:

```
speed: trip / time;

show("speed.amount")  ->  "50"
show("speed.unit")    ->  "{ dims: { A: 0, K: 0, cd: 0, kg: 0, m: 1, mol: 0, s: -1 },
                           offset: 0, scale: 5 / 18, short_name: \"km/h\" }"
show("speed")         ->  Err(E-NOT-KNOWN: field `add`: field `left`: this is not known
                           when compiling: it waits for a value that arrives while the
                           program runs)
show("trip")          ->  the same error
```

The error message is wrong in what it says: nothing about `speed` waits for the running
program. Every one of its data fields is known. What "is not known" is the `left` of an
operator, which is never meant to be one value.

In the REPL this shows as a wrong answer rather than an error, and two paths disagree:

```
> trip / time
trip / time                    <- echoed back as if it were not known yet
> (trip / time).amount
50
> trip
trip: { amount: 12.5, dims: length_dims, unit: kilometre };    <- another path, add left out
```

For `trip / time` the REPL gets the error from `show`, takes it to mean "not known", and
prints the expression back as "what is left". For the name `trip` it takes a third path (it
thinks `trip` is a struct still waiting for fields, and prints its definition), which happens
to leave the operator fields out. For a `Vec2` the same happens: `q` prints `q: { x: 2, y: 4 }`
by the definition path, while `p + p` typed directly is echoed back as `p + p`.

So the decision needed is only this: **what does writer 2 do with behaviour fields?** It is
not about writer 1: structs keep having no `repr`/`display` until they give them, as the
designer wants.

The other details question 14 lists are already settled by what is built, and are consistent;
they need only to be written into the book:

| Value | Written today | Comment |
| --- | --- | --- |
| float 2.5 | `2.5.float` (`repr`), `2.5` (`display`) | `repr` writes what you would type |
| exact 1/3 | `1 / 3` | see question 30 |
| exact 1/4 | `0.25` | a decimal when it ends |
| text with `"` | `"a\"b"` | the reader accepts Rust's escapes; the book should say so |
| tag `Leaf` | `Leaf` | by name |
| `m: here` | `m` | by the name it was given |
| fields | numbers first, then names in text order | the order of `fields` |
| a set (`Int & >= 18`) | written as a set | the REPL already does this |

### 4. What other languages do

**Rust.** The debugger and `dbg!` both go through `Debug`; a type without `Debug` cannot be
printed by `dbg!` at all. A debugger (gdb, lldb) prints raw memory fields; methods are never
fields, so nothing like `add` appears.

**Python.** The REPL prints `repr(x)`. Without `__repr__`, a class prints as
`<__main__.Q object at 0x7f…>`, which is useless, and a dataclass gets a generated `__repr__`
listing data fields only (methods live on the class).

**Haskell (GHCi).** Prints with `show`; a value without a `Show` instance gives "No instance
for (Show Q)". A record holding a function cannot derive `Show`.

**OCaml (utop).** Prints any value structurally from its type, and writes a function-valued
field as `<fun>`:

```ocaml
# type q = { amount : float; add : q -> q -> q };;
# { amount = 1.; add = fun a _ -> a };;
- : q = {amount = 1.; add = <fun>}
```

**Go.** `%v` prints any struct by reflection (`{50 km/h}`), and a func-valued field prints as
its address. `String()` overrides it.

**Nix, Jsonnet, CUE.** Nix's REPL prints a lambda inside an attribute set as `«lambda»`;
`cue eval` prints a struct with its non-concrete fields written as the constraint (`left: _`).

Fit: the closest to this language are OCaml and CUE: the REPL writes the data and writes the
"infinite" parts by a placeholder or as a set. Python's and Haskell's approach (the REPL uses
`repr`/`Show`, refusing otherwise) is what the designer has ruled out for the REPL by deciding
that it shows the value itself.

### 5. Options

**Option 1: write behaviour fields as their set.** `trip / time` would be written as
`{ add: { left: _, right: _, value: { add: … } | NotMine }, amount: 50, cmp: …, … }`. The
compiler can already write this (it is `type_of`), and it is several kilobytes per quantity,
nested (an operator's result is a quantity, which has operators). Unreadable. Rejected.

**Option 2: leave out every field that is not one value.** Simple, and needs no mark. But a
data field that is a set on purpose (section 3's `number_type: NumberKind` holds a set) would
also vanish, and so would a data field that is merely not known yet in a partly known value,
which is the REPL's job to show ("what is left"). It mixes "behaviour" with "not known".
Rejected.

**Option 3: refuse to write a struct that gives no `repr`.** The designer's first idea. It
contradicts the decision that the REPL shows the value itself, and it would make the REPL
useless for the very case study the book uses to teach (`trip / time` would print an error
until `Quantity` writes a `repr`). It also gives no way to see the data of a struct while
writing its `repr`. Rejected.

**Option 4: leave out behaviour fields, by the mark of question 7.** The REPL writes the
fields that are data (`role` is not `Operator`) and nothing else:

```
> trip / time
{ amount: 50, dims: { A: 0, K: 0, cd: 0, kg: 0, m: 1, mol: 0, s: -1 },
  unit: { dims: { A: 0, … }, offset: 0, scale: 5 / 18, short_name: "km/h" } }
```

Consequences: it is the same text the library's `derived_repr` (question 27) gives, so there
is one definition of "a value's data, written out" and the REPL uses it. A struct that writes
`add: { left: _, right: _, … }` without `..operator` still fails, with an error that can now
say what to do. A partly known value is still shown as "what is left", for its data fields.
Behaviour fields do not vanish from the language: `trip.add` is still there, and asking the
REPL for `trip.add` writes it as a set (option 1, for that one field, when asked).

**Option 5: write the value as a named set narrowed** (`Quantity & { amount: 50, unit: … }`),
as section 13 writes what is left. Readable, but a value is in many named sets (`Quantity`,
`Length`, …) and does not remember which one it was made from, so the compiler would have to
choose by how the value was built. Fine as a later refinement for section 13; not needed here.

### 6. Recommendation

**Option 4.** It needs nothing beyond question 7's mark, it matches what OCaml and CUE do, and
it keeps the designer's rule for writer 1: a struct still has no `repr`/`display` until it
gives one. The REPL is not `repr`; it is a view of the data.

Book text (section 13, the REPL bullet):

> The answer is the value itself, written in the language: its data fields, as the library's
> `derived_repr` writes them (section 10). Behaviour fields, those whose value is a
> `Behaviour`, such as operators, are part of the value but are not written; ask for one by
> name (`trip.add`) to see it, as a set. It is not the value's own `display` or `repr`: those
> are fields like any other, and you see them by asking for them.

And section 10 gains the table above as the rules of `repr` for numbers, texts, tags, and
field order.

### 7. What it would take to build

Small once question 7 is built: the writer (`show.rs`) skips fields whose value fits
`Behaviour`; the REPL's three paths are made one (the error-means-"not known" fallback must
distinguish "a behaviour field" from "waits for Rust"). About 100 lines plus tests. Risk: the
REPL's guessing of "not known" from an error code is fragile today and should be replaced by
asking the value directly.

---

## Question 27 (open part). Derives: a library default for `repr` and `display`

> Superseded in part: you decided `repr` and `display` on 2026-11-21; the Question 7 section above now carries the full design for both.

### 1. In one sentence

How can a struct get a `repr` (or `display`) from the library, written in the language, the
way Rust's `#[derive(Debug)]` gives one, when a struct has no name for itself and so cannot
say "walk my fields"?

### 2. Background, from zero

**Rust's derive.** In Rust, `#[derive(Debug)] struct Point { x: i32, y: i32 }` makes the
compiler write `impl Debug for Point { fn fmt(&self, f) { … writes "Point { x: 1, y: 2 }" … } }`.
The generated code reads `self.x` and `self.y`. `self` is the name of the value being written.

**This language has no `self`.** A field is written from its neighbours by name:

```
Room: { w: Int32, h: Int32, area: w * h };
```

`area` reads `w` and `h` because they are names in the same braces. There is no name for
"the whole struct this field is in". The book makes the point with operators: `add` takes
`left` and `right` as fields *because* a struct has no name for itself, so the value is given
to it from outside: `a + b` combines `a.add` with `{ left: a, right: b }`.

**`..` copying.** `{ ..d, x: 1 }` copies `d`'s field statements into the new braces; names in
the copied statements then mean fields of the new struct. **`&` combining.** `p & d` is the
values in both; the two sides do not see each other's field names.

**What a derive needs.** A library definition `derived_repr` that a struct can take in, so
that `p`'s `repr` is the text `{ x: 1, y: 2 }`. To write that, `derived_repr` must read the
fields of the value it ends up in, without knowing their names.

### 3. The problem

Write the obvious version with `repr` as a text:

```
derived_repr: { repr: (join & { by: ", ", parts: [… for [k, v] in fields] }).text };
Point: { ..derived_repr, x: Int32, y: Int32 };
```

Three things go wrong:

1. `fields` here is a name looked up in the braces. It is not a field written there, so it
   does not resolve. Making it resolve needs either a new rule ("provided fields are names in
   every pair of braces") or writing `fields: Finite` into `derived_repr`, which the reserved
   names rule forbids for programs (the library's own `Struct` does it, which is a privilege
   a user's derive would not have).
2. Even when it resolves, `fields` lists all fields (question 7), `repr` among them. Writing
   the pair `["repr", repr]` needs `repr`, which is the text being worked out: the field
   mentions itself and is empty, like `{ n: n - 1 }`. It would have to skip `repr` and
   `display` by their spelling: a special case.
3. It also lists `add`, `eq`, … which have no `repr`.

"At declaration or at combine" is the same difficulty seen twice: at declaration (`..`) the
derive needs the fields to be names in scope; at combine (`p & derived_repr`) it needs to see
the other side's fields, which `&` does not allow.

### 4. What other languages do

- **Rust**: `#[derive(Debug)]`, a compiler plug-in that writes code reading `self`. Magic
  from this language's point of view, and depends on `self`.
- **Haskell**: `deriving Show`, built into the compiler; or generic programming
  (`GHC.Generics`), where a library walks a generic view of any record. The generic view is a
  provided "fields" for every type, which is what this language's `fields` already is.
- **Python**: `@dataclass` writes `__repr__` by looping over `fields(self)` at run time, using
  `self` passed as an argument. The value is given to the method from outside, exactly as
  `left` is given to `add` here.
- **Go**: no derive; `fmt` prints any struct by reflection, and a type may override with a
  `String()` method that receives the value as its receiver.
- **OCaml**: `[@@deriving show]` (ppx), a pre-processor that writes code.
- **CUE / Jsonnet / Nix**: no such thing; they have one fixed way of writing values.

The pattern that fits: **pass the value in**, as Python passes `self` and Go passes the
receiver. This language already does that for operators.

### 5. Options

**Option A: `repr` and `display` take the value in, like operators.** Their value is a
struct with one field to give, `of`, and one to read, `value`:

```
viewer: { role: Operator, of: _ };      // the library's shape for repr and display
```

`format`'s `{:?}` is short for `(v.repr & { of: v }).value`, as `a + b` is short for
combining `a.add` with `{ left: a, right: b }`. A derive is then an ordinary library value
that reads `of.fields`, with no self-naming needed:

```
derived_repr: { ..viewer, of: {}, value: (format & { text: "{{ {} }}", with: [
    (join & { by: ", ", parts: [
        (format & { text: "{}: {:?}", with: [k, v] }).value
        for [k, v] in of.fields, v is Behaviour: false
    ] }).text
] }).value };
```

The `repr` field itself is a `Behaviour` (it copies `viewer`), so the walk leaves it out
without looking at its spelling, and does not work out its `value`: no field mentions itself.

I ran this today, writing `(p.repr & { of: p }).value` by hand in place of `{:?}`:

```
Vec2: { x: Rational, y: Rational, repr: derived_repr };       // at declaration
Vec2: { add: { ..operator, value: … } };
p: Vec2 & { x: 1, y: 1 / 3 };
(p.repr & { of: p }).value               // "{ x: 1, y: 1 / 3 }"
((p + p).repr & { of: p + p }).value     // "{ x: 2, y: 2 / 3 }"

c: { name: "c", n: 3 } & { repr: derived_repr };              // at combine
(c.repr & { of: c }).value               // "{ n: 3, name: \"c\" }"
```

Both ways work, because `derived_repr` never names anything in the struct around it: the
value is given to it through `of`. "At declaration vs at combine" stops being a question.

A struct writing its own `display` does not need `of`, since its fields are names in scope:

```
Quantity: { display: { ..viewer, value:
    (format & { text: "{} {}", with: [amount, unit.short_name] }).value } };
```

Consequences:
- `x.repr` is no longer a text but a struct; the text is `(format & { text: "{:?}", with:
  [x] }).value`. That is how Rust works too: nobody writes `x.fmt(f)`; they write
  `format!("{:?}", x)`. Section 10's example `[1, "x"].repr` becomes a `format`.
- Numbers, texts, Bools, tags and lists get `repr`/`display` of the same shape; for numbers
  and texts the text-making stays provided (only the shape changes).
- One idea for all behaviour: a field whose value takes the value(s) in and gives `value`.
  `left`/`right` for two values, `of` for one.
- A user can write their own derives (a JSON writer, a `display` that writes `name = value`
  lines) with nothing the library has that they lack.
- The order of fields in the text is the order of `fields` (numbers, then names in text
  order), not the order written. Rust writes declaration order; this language has none.

**Option B: `repr` stays a text; derives copy statements and read a `fields` that is a name
in scope.** Needs: a rule that provided fields are names in braces (or lifting the reserved
rule for `fields`), and a spelling-based skip of `repr`/`display`/operators. Two special
cases. Works only at declaration. Rejected.

**Option C: the compiler writes a default `repr` for every struct (Go's `%v`).** Rejected by
the designer ("you have to implement repr or display"), and it is compiler knowledge the
language cannot state.

**Option D: a derive keyword (`derive repr;`).** Magic. Rejected.

### 6. Recommendation

**Option A.** It reuses the operator design exactly (a value given from outside because a
struct has no name for itself), so it adds no new idea; it makes derives ordinary library
values; it works at declaration and at combine; and it gives question 7's mark to `repr` and
`display` too, which is what lets a derive skip them without a special case. It is already
buildable: the prototype above runs on today's compiler.

Book text (section 10, replacing the `repr`/`display` bullet):

> `repr` and `display` follow Rust's `Debug` and `Display`. Like operator fields, each holds a
> struct that is given the value as `of` and gives a text as `value`; the library's `viewer`
> is that shape, and marks the field as behaviour (question 7's `role`). `format`'s `{:?}`
> writes `(v.repr & { of: v }).value` and `{}` writes `(v.display & { of: v }).value`, as `a +
> b` reads `add`. Numbers, texts and Bools have both, lists have `repr` when their members do,
> tags have `repr`. A struct has neither until it gives them. It may write its own, from its
> fields, or take the library's `derived_repr`, which writes its data fields as the language
> would: `Point: { x: Int32, y: Int32, repr: derived_repr };`.

### 7. What it would take to build

`format` reads the protocol instead of a text field; numbers', texts', Bools', tags' and lists'
`repr`/`display` reshaped; `derived_repr` (and perhaps `derived_display`) in `library.graph`;
book sections 10, 11 (the quantity's `display`), 13. A few hundred lines. Risk: every place
that reads `.repr` as text (tests, the list `repr` in the library) changes; the list `repr`
already builds its text with `format` and `join`, so it moves over directly.

---

## Question 30. `display` of an exact number such as 1/3

### 1. In one sentence

What text does `(1 / 3).display` give, given that `display` is "for people" and 1/3 has no
finite decimal?

### 2. Background, from zero

Plain numbers in this language are **exact**: `1 / 3` is the fraction one third, and
`1 / 3 * 3` is exactly `1`. Floats (`Float32`, `Float64`) are a separate kind, made with
`.float`. `repr` writes a value as you would type it; `display` writes it for people.

An important fact: an exact number that is not whole (`Rational`) has no Rust form, so it
never exists while the program runs. Its `display` is always worked out by the compiler.

### 3. The problem

Today:

```
(1/3).display   -> "1 / 3"         (1/3).repr   -> "1 / 3"
(1/4).display   -> "0.25"          (1/4).repr   -> "0.25"
(2/3).display   -> "2 / 3"         12.5.display -> "12.5"
```

So the built rule is "a decimal when it ends, else a fraction", for both. The book does not
say so. A quantity's `display` such as `"{} {}"` with `amount: 1 / 3` gives `"1 / 3 m"`, which
a person may read as "1 divided by 3 m".

### 4. What other languages do

- **Python** `Fraction(1, 3)`: `str` is `1/3`, `repr` is `Fraction(1, 3)`. `Decimal` writes
  exact decimals.
- **Haskell** `Rational`: `show (1 % 3)` is `1 % 3`.
- **Rust** `num-rational`: `Display` gives `1/3`.
- **Julia**: `1//3`. **Common Lisp / Scheme**: `1/3`.
- **SQL `NUMERIC`**: always a decimal, with a declared scale.

Nobody writes a rational as a rounded decimal by default; they leave rounding to an explicit
precision.

### 5. Options

1. **Keep the built rule** (decimal when it ends, else `a / b`), for both `repr` and
   `display`. Exact, so `display` never lies. Precision is asked for with `format` (`{:.3}`).
2. **`display` writes a rounded decimal** to some fixed precision (`0.333333`). The number
   of digits is arbitrary, and the text is not the value.
3. **`display` refuses** a number without a finite decimal. Since it is always worked out by
   the compiler, this is a build error with a clear fix (`{:.3}`), but it makes `display` of
   `Rational` a partial thing for no gain.
4. **`display` writes `1/3` (no spaces), `repr` writes `1 / 3`** (as typed). A small
   difference that helps people read `1/3 m` as one number.

### 6. Recommendation

**Option 1, with option 4's spelling for `display`**: `display` of an exact number is its
decimal when the decimal ends, else `a/b`; `repr` is the same with spaces, `a / b`, as you
would type it. No rounding without a precision. Book text (section 10):

> An exact number is written as a decimal when its decimal ends (`0.25`, `1609.344`) and
> otherwise as a fraction in lowest terms: `repr` as you would type it, `1 / 3`, and `display`
> as `1/3`. Neither rounds; to round, give `format` a precision (`{:.3}`).

### 7. What it would take to build

Trivial (one formatting branch); tests that read `display` of fractions change.

---

## Question 24. `format` with a precision on an exact number

### 1. In one sentence

When `format` is given `{:.2}` and an exact number, does it round the exact value, or turn it
into a float first?

### 2. Background, from zero

`format` follows Rust's `format!`: `(format & { text: "{:.2}", with: [x] }).value` writes `x`
with two digits after the point. Rust has no exact fractions, so Rust only ever does this for
floats. A float is a binary fraction: `0.15` as a float is really `0.1499999999999999944…`.

### 3. The problem

Built: the exact number is turned into a `Float64` first. Real outputs:

```
"{:.2}"  of 1/3                    -> "0.33"                              (fine)
"{:.30}" of 1/3                    -> "0.333333333333333314829616256247"  (exact: 0.333…333)
"{:.2}"  of 100000000000000000000001/10
                                   -> "10000000000000000000000.00"        (exact: …000.10)
"{:.1}"  of 15/100                 -> "0.1"                               (exact 0.15 -> 0.2)
"{:.0}"  of 5/2                    -> "2"
```

The language promises "arithmetic on exact numbers never overflows or rounds", and then
writing them rounds through a float and gives digits that are wrong. And it differs from the
language's own `round`: `(5/2).round` is `3`, but `{:.0}` of `5/2` is `"2"`.

### 4. What other languages do

- **Rust** floats: formats the exact binary value correctly rounded, with ties to even:
  `{:.0}` of `2.5` is `"2"`, `{:.2}` of `0.125` is `"0.12"`. But `2.5f64.round()` is `3`
  (half away from zero). Rust itself uses two rounding rules.
- **Python** `Decimal`: `format(Decimal("0.125"), ".2f")` is `0.12` (half-even by default
  context). `Fraction` has supported `format` with precision since 3.12, rounding the exact
  value half-even.
- **SQL** `ROUND(NUMERIC)`: half away from zero (PostgreSQL).
- **Java** `BigDecimal.setScale(2, RoundingMode.HALF_UP)`: rule chosen explicitly.

### 5. Options

1. **Through a float** (built). Wrong digits for large or long numbers; contradicts "exact".
2. **Round the exact value, ties away from zero**, the same rule as the language's `round`.
   One rounding rule for exact numbers everywhere. `{:.1}` of 0.15 is `0.2`, of 0.05 is `0.1`.
3. **Round the exact value, ties to even**, like Rust's float formatting. `{:.1}` of 0.05 is
   `0.0`, which surprises people; and it differs from `round`.
4. **Refuse** a precision on an exact number. Pointless: rounding an exact value is
   well-defined.

Floats keep Rust's behaviour in every option: for them `format` is Rust's `format!`.

### 6. Recommendation

**Option 2.** Book text (section 10, after `format`):

> On an exact number, a precision rounds the exact value, a half away from zero, as `round`
> does: `{:.2}` of `1 / 8` is `0.13`, and every digit written is right however large the
> number. On a float it is Rust's `format!`.

### 7. What it would take to build

Small: exact decimal expansion of a fraction to n digits with one rounding step (big
integers are already in the compiler). Since `Rational` only exists at compile time, no
run-time code. Width and alignment then apply to the text as in Rust.

---

## Question 17. Small library details

### 1. In one sentence

Seven small rules the book does not fix: text length, rounding a half, the sum of an empty
list, the order of Bools/texts/lists, the order of field names, comparing `Float32` with
`Float64`, and `%` on numbers that are not whole.

### 2. Background, from zero

- A **text** is in double quotes. Section 10 says a text's store keeps it "as a list of
  characters", and gives texts the fields `len` and `chars` (the list of its characters).
- `round` is a field of a number: the nearest whole number.
- A list's `sum` is written in the library as: the sum of a one-member list is its member,
  otherwise `first + rest.sum`.
- `cmp` is the field `<`, `>` read; its answer is `Less`, `Same`, `Greater` or `Unordered`.
- `fields` lists a struct's fields "numbers first, then the others in alphabetical order".
- `%` is "the remainder of two whole numbers".

### 3. The problem, with what is built

| Point | Built today | Why it matters |
| --- | --- | --- |
| `"°C".len` | `2` (characters) | Rust's `str::len` is bytes (3) |
| `2.5.round`, `(-2.5).round` | `3`, `-3` (half away from zero) | to-even would give 2, -2 |
| `[].sum` | refused while compiling; `0` while running | static and dynamic disagree |
| `[true, false].sorted` | `[false, true]` | |
| `["b","B","a","ab"].sorted` | `["B", "a", "ab", "b"]` (code point order) | "B" before "a" |
| `[1, 2] < [1, 2, 0]` | `true` | |
| keys of `{ b, B, a, _1 }` | `["B", "_1", "a", "b"]` | "alphabetical"? |
| `1.float32 == 1.float`, `<=` | `true`, `true` | arithmetic between them is `never` |
| `1.5 % 1` | `never` | Rust floats give `0.5` |

### 4. What other languages do

- **Text length.** Rust `len()` bytes, `chars().count()` scalars; Python `len` code points;
  Swift `count` grapheme clusters; JavaScript UTF-16 units.
- **Round a half.** Rust `f64::round` away from zero; Python 3 `round` to even; C `round`
  away; SQL away.
- **Empty sum.** Rust `Iterator::sum` of nothing is the type's zero (`0.0` for `f64`);
  Haskell `sum [] = 0` by the `Num` class; Python `sum([]) == 0` (and `start=` for others).
- **Order of texts.** Rust `String: Ord` is byte order = code point order; Python the same.
  Natural/locale order only by asking (ICU collation).
- **Bool and list order.** Rust and Python: `false < true`; lists lexicographic, a prefix
  first.
- **f32 vs f64.** Rust refuses `1.0f32 == 1.0f64` (no such impl); C converts silently;
  Python has one float.
- **Remainder on non-integers.** Rust `1.5 % 1.0 == 0.5` (truncated, sign of the left);
  Python `1.5 % 1 == 0.5` (floored); `Fraction(3,2) % 1 == Fraction(1,2)`.

### 5. Options and 6. Recommendations

- **Text `len`: characters (built).** The book already calls a text a list of characters
  and gives `chars`; with bytes, `t.len` and `t.chars.len` would differ, which is a
  contradiction. Grapheme clusters need tables that change with Unicode versions. Say
  "characters, which are Unicode scalar values, so `"°C".len` is 2". In the generated Rust it
  is `chars().count()`, which is linear, not constant time; the store may cache it.
- **Round a half: away from zero (built).** It is Rust's `round` and what people learn at
  school, and question 24 uses the same rule for `format`, so the language has one rule.
  To-even exists in Rust as `round_ties_even`; the library could add `round_even` if wanted.
- **`[].sum`: 0.** Write it in the library as part of the definition of the empty list:
  `List: { len: 0, …, sum: 0 } | { …, sum: match len { 1 => first, _ => first + rest.sum } }`.
  Then compile time and run time agree (today they do not, which breaks "static =
  dynamic"). The `1 => first` arm stays, so a list of quantities never adds `0` to a
  quantity (`q + 0` has no answer); only an empty list of quantities has the sum `0`, and
  using that as a quantity needs a `match`, which is honest. `0` is the exact zero, which
  meets a float as that float's zero (section 2), so a list of `Float64`s that may be empty
  sums to a `Float64` in the generated Rust. This matches Rust and Haskell.
- **Order of Bools, texts, lists: as built**: `false < true`; texts by code point (which for
  UTF-8 is byte order, and is Rust's); lists member by member, a list before any longer list
  it begins. Write these into section 9.
- **Field order: by the text order of the names, not "alphabetical".** Replace
  "alphabetical" in section 10 with "in the order of their names as texts (`cmp`)". Then
  there is no separate notion of alphabetical, capitals come before small letters (`A`, `K`,
  `cd`, `kg`, … in `Dims`), and it is the same rule as `sorted` on the names.
- **`Float32` with `Float64`: comparing allowed, exactly (built).** Section 2 already says an
  exact number and a float compare exactly; extend it to "any two numbers compare by their
  exact values". Every `Float32` is exactly some `Float64`, so this is always well-defined,
  and it is what the library's written `cmp` (`[x & Numeric, y & Numeric]`) already says.
  Arithmetic stays refused, because there the result's kind would have to be chosen.
- **`%` on exact numbers that are not whole: allow it.** Define `a % b` for every exact
  number as `a - b * t`, where `t` is `a / b` with its fraction dropped towards zero. On
  whole numbers that is Rust's `%` (`-7 % 2` is `-1`, built); on floats it is Rust's `%`
  (`1.5 % 1.0` is `0.5`). So all numbers follow one definition, and "of two whole numbers" (a
  restriction) goes. `b` must still be known not to be 0.

Book text for section 2 and 10: the bullets above, one line each.

### 7. What it would take to build

`[].sum` is one line of `library.graph` plus removing the run-time special case; `%` on
fractions a few lines; the rest is book wording. Small.

---

## Question 16. Order of `not`, `and`, `or`

### 1. In one sentence

Do `not`, `and` and `or` share one rank (so `a or b and c` is `(a or b) and c`), or three
(`not` tightest, then `and`, then `or`)?

### 2. Background, from zero

Rank (precedence) decides how an expression without parentheses groups. Section 2 lists:
"`.` binds most tightly, then `* / %`, then `+ -`, then the comparisons, then `not`, `and` and
`or`, then `&`, then `|`. Operators of the same rank group from the left."

Read literally, "`not`, `and` and `or`" is one rank, so `true or false and false` would be
`(true or false) and false`, which is `false`.

### 3. The problem

The parser uses three ranks. Today:

```
true or false and false   -> true     (and before or: true or (false and false))
not true or true          -> true
```

So the compiler and a literal reading of the book disagree.

### 4. What other languages do

Every common language gives `and` a higher rank than `or`: C/Rust/Java `!` > `&&` > `||`;
Python `not` > `and` > `or`; SQL `NOT` > `AND` > `OR`. Python and SQL, like this language, put
`not` below the comparisons, so `not a == b` is `not (a == b)` (in Rust `!a == b` is
`(!a) == b`). Smalltalk and APL have no ranks at all, which is why programmers there
parenthesise everything.

### 5. Options

1. **Three ranks, `not` > `and` > `or` (built).** Matches Python and SQL exactly, and
   mathematics (and is product, or is sum).
2. **One rank, left to right.** Surprises everyone who has used any other language.

### 6. Recommendation

**Option 1.** Book text (section 2): "…then the comparisons and `is`, then `not`, then `and`,
then `or`, then `&`, then `|`."

### 7. What it would take to build

Nothing; book wording only.

---

## Question 23. `for` details

### 1. In one sentence

Three small rules of `for`: what a name means when walking a set of lists, how a condition
written `x: set` is read, and the trap where a top-level name turns a `for` name into a test.

### 2. Background, from zero

`[e for p in xs]` makes a list: for each member of `xs` that fits the pattern `p`, the value
`e`. After the `in` part may come conditions, "written as they are in a struct":

```
xs:    [3, 1, 2];
evens: [x for x in xs, x % 2: 0];      // [2]
```

`Finite` is the set of every list that ends. `[Int32 for _ in Finite]` is "a list of any
number of `Int32`s": walking a list not known yet gives a list of the same unknown length.

**Rust's rule for names in patterns** (decided in question 20): in a pattern, a bare name that
is defined at the top level of the program means that set (a test); any other bare name makes a
new name. So `Str => …` tests, and `n => …` names.

### 3. The problem

Real outputs:

```
> ys: [x * 2 for x in Finite]
error E-NO-FIELD: this value is not known to have the field `mul`

> [x for x in xs, x: > 1]             -> [3, 2]
> [x for x in xs, x > 1: true]        -> [3, 2]
> [x for x in xs, x: "a"]             -> []

> x: 3
> [x * x for x in 1..10]             -> [9]     (not the nine squares)
```

- `for x in Finite`: `x` is a member of a list that is not known, so it could be anything,
  and has no `mul`. The book never says what such a name is.
- `x: > 1` after the comma is read as one more statement narrowing `x`; a member for which
  nothing is left is dropped. The question is whether that is right or should be refused.
- With a top-level `x`, the `x` after `for` is a test against `3`, so only the member 3 is
  kept.

### 4. What other languages do

- **Haskell** list comprehensions: `[x | x <- xs, x > 1]` with guards, and a pattern that does
  not match drops the member (`[a | Just a <- ms]`), as here. Haskell avoids the third trap by
  spelling: in patterns, a capitalised name is a constructor (a test), a lower-case name is a
  new variable.
- **Rust**: `match v { x => … }` with a `const x` in scope tests against it, the same trap;
  Rust avoids it by convention (constants are `UPPER_CASE`) and lints
  `non_upper_case_globals`.
- **Python**: `case x:` always binds (it is an error if other cases follow); a dotted name
  (`case Color.RED:`) tests.
- **Datalog/Prolog**: a variable that already has a value in the clause is a join, which is
  this language's two-`in` join.

### 5. Options and 6. Recommendations

- **A name walking a set of lists.** The consistent answer is what is built: `x` is a member
  of a list not known yet, so it is `_` (anything), and `[x for x in Finite]` is just
  `Finite`. To have members of a set, write it on the pattern: `[x for x & Int32 in Finite]`
  is a list of any number of `Int32`s, with names. Book text (section 7): "Walking a list not
  known yet, a name in the pattern stands for a member not known yet: it is in the pattern's
  set and nothing more." No change to the compiler.
- **A condition `x: > 1`.** Keep it as built. The book says conditions are written "as they
  are in a struct", and in a struct `x: > 1` is a statement narrowing `x`. The `for` is one
  scope; a member for which some name in that scope is left empty is left out. That is one
  rule ("a member is kept when its scope has a value"), and it already explains both `x % 2:
  0` (a statement about an expression) and pattern names that do not fit. Refusing it would be
  an exception to "written as in a struct". Book text: "A member is kept when every statement
  of the `for`'s scope holds for it: a condition `x % 2: 0`, or a narrowing `x: > 1`."
- **The top-level name trap.** Keep Rust's rule (decided), and add a **warning** where a
  bare name in a `for` or `match` pattern is a test against a top-level name that is a single
  value (not a set with more than one member): "`x` here tests against the top-level `x`
  (3); to name a new value, use another name". The meaning does not change; only the tool
  speaks. A spelling rule as in Haskell (capitals test, small letters name) would remove the
  trap fully but is a rule about how names are spelled, which the language does not have.

### 7. What it would take to build

Book wording, and one warning in the pattern checker (tens of lines).

---

## Question 34 (remaining points). `x is y` with a new name; parentheses after `is`; regex features

### 1. In one sentence

Should `x is y` (where `y` makes a new name) be refused, do patterns with `|` and `&` after
`is` need parentheses, and what to do with regex features the compiler's automata cannot
decide?

### 2. Background, from zero

`x is P` is a Bool, defined as short for `match x { P => true, _ => false }`. A `match` arm
that is only a new name, or `_`, is taken "when no other arm fits", and section 5 says **there
is at most one** such arm. `is` "binds as the comparisons do", and `&` and `|` bind more
loosely than comparisons.

A regex `r"…"` is a set of texts (whole-text match, Rust's `regex` crate syntax). The compiler
decides whether two regex arms can both fit, and whether arms cover every text, by turning the
regexes into automata (state machines).

### 3. The problem

```
> match 7 { y => true, _ => false }
error E-MATCH: a `match` has at most one arm that is only a name

> z: 7 is y
> z
true
```

The definition of `is` produces a `match` that the language refuses, yet `is` builds and gives
`true`. The build is inconsistent with its own definition.

```
> n: 1
> n is 0 | 1          -> n is 0 | 1     (echoed: it is the set `false | 1`, not a Bool)
> n is (0 | 1)        -> true
> n is Int & > 0      -> never          ((n is Int) & > 0, which is false & > 0)
> w: n is 0 | 1
> k: match w { true => 1, false => 2 }
error E-MATCH: the arms of this `match` do not cover everything the value could be
```

`n is 0 | 1` is read as `(n is 0) | 1`: the set holding `false` and `1`. Nothing complains
until something needs a Bool, and then the error is far away.

Regex: Rust's `regex` crate has no look-around at all (`(?=a)` is refused by the parser
today, "look-around … is not supported"), so only `\b` and `\B` (word boundaries) are in
question. They make even obviously separate arms unprovable:

```
s: { t: Str, k: match t { r"a\b.*" => 1, r"b.*" => 2, _ => 3 } };
error E-MATCH: the compiler cannot see that no value fits both the arm on line 2 and this one
```

(the first arm starts with `a`, the second with `b`). The implementation log said "such arms
need a default arm", but in fact they cannot be used beside any other regex arm at all.

### 4. What other languages do

- **Rust**: `matches!(x, y)` with `y` a new binding compiles with a warning that the `_` arm
  is unreachable; in a plain `match`, an arm after a catch-all binding is an
  "unreachable pattern" warning. **C#** `x is var y` is always true and allowed (it is used to
  bind).
- **Parentheses**: Rust `matches!(x, 0 | 1)` takes a whole pattern (it is a macro with a
  separate grammar). C# 9 `x is 0 or 1` uses pattern words `or`/`and`/`not` so that `|` and
  `&&` keep their expression meaning. Python's `case 0 | 1:` is inside a separate statement.
- **Regex**: word boundaries are still regular (they look at one character on each side), so
  in principle automata can handle them; Rust's `regex-automata` DFAs handle ASCII `\b`
  but give up on Unicode `\b` for non-ASCII input. RE2 and Rust's `regex` refuse
  look-around and back-references precisely to stay automata.

### 5. Options

**`x is y`, `y` a new name.**
1. Refuse, by the existing rule: `is` is short for a `match` with two default arms, and that
   is already refused. No new rule; the compiler just has to expand `is` as defined.
2. Keep `true` (built). An exception to the definition.
3. Warn only.

**Parentheses after `is`.**
1. Keep the rank of `is` and require parentheses (built), adding a warning when the result of
   `is` is the left side of `|` or `&` ("did you mean `n is (0 | 1)`?").
2. Let `is` take the whole pattern to its right. But in this language patterns *are*
   expressions, `and` included, so `a is Adult and b is Teen` would read as
   `a is (Adult and (b is Teen))`. Worse. Rejected.
3. Pattern words like C#'s `or`: a new piece of syntax for one place. Rejected.

**Regex word boundaries.**
1. Keep (built): arms with `\b` are refused next to other arms. Undocumented and harsher than
   stated.
2. Refuse `\b`/`\B` in regex patterns. With whole-text matching they are rarely needed (`r"a\b.*"`
   is mostly `r"a(\W.*)?"`), and every regex left is then decidable, so "arms are apart" never
   depends on the prover's limits for regexes.
3. Support ASCII `\b` exactly (the automata can), refuse only Unicode `\b`. More work, and
   the line between the two is subtle for users.

### 6. Recommendation

- `x is y` with a new name: **option 1**, refuse with the existing message ("a `match` has at
  most one arm that is only a name"), mentioning `is`. No book change beyond saying `is`
  follows `match` in every rule.
- Parentheses: **option 1**, confirm, and add the warning. Book text (section 5): "`is` binds
  as the comparisons do, so a pattern with `|` or `&` after it takes parentheses: `x is (0 |
  1)`."
- Regex: **option 2**. Book text (section 2): "A regex is Rust's regex syntax without `\b`
  and `\B`: every regex is then a set the compiler can compare exactly with any other."

### 7. What it would take to build

Each is small: expanding `is` through the `match` checks (or one test for a default-arm
pattern); one warning; one check on the parsed regex (`regex-syntax` exposes word-boundary
nodes).

---

## Question 33. The library written in the language: four points

### 1. In one sentence

Four choices left from writing the library in the language: a name for "every struct",
empty separators in `split`/`replace`, helper fields that programs can see, and which fields
of numbers and texts stay provided by the compiler.

### 2. Background, from zero

The designer's rule: a library field is provided by the compiler only if the language cannot
state it. So most of the library is written in the language in `library.graph`, for example a
list's `sum` and `join`:

```
join: { parts: [Str for _ in Finite], by: Str, sep: by,
    tail: match parts { [] => [], [_, ..more] => more },
    text: match parts.len {
        0 => "", 1 => parts.first,
        _ => (format & { text: "{}{}{}", with: [parts.first, by,
                         (join & { parts: tail, by: sep }).text] }).value,
    } };
```

`sep` exists only because inside the braces `{ parts: tail, by: by }` the `by` on the right
would be the field being written (a name finds the nearest field of that spelling), so it
would say "`by` is itself". `sep: by` gives the outer `by` another name.

### 3. The problem

**(a) A name for every struct.** To write `keys` in the language, the library wrote
`Struct: { fields: Finite, keys: [k for [k, _] in fields] }`. It leaks to programs and does not
mean what it says:

```
> Struct
{ fields: [], keys: [] }
> p: { x: 1 }
> p is Struct      -> false        (p is a struct)
> p is {}          -> true
> p.keys           -> ["x"]        (works, by a privilege: the compiler reads Struct's fields
                                     for every struct, which no definition of a program gets)
```

**(b) Empty separators.**

```
> (split & { text: "abc", by: "" }).parts
error E-NEVER: this struct has no value: its field `parts` is empty
> (replace & { text: "abc", this: "", with: "-" }).text_after
error E-NEVER …
```

while for a text that arrives as the program runs, Rust's code gives `["", "a", "b", "c",
""]` and `"-a-b-c-"`. The same definition answers differently at compile time and run time.

**(c) Helper fields are visible:**

```
> (join & { parts: ["a", "b"], by: "-" }).sep    -> "-"
> (join & { parts: ["a", "b"], by: "-" }).tail   -> ["b"]
```

and library helper definitions are names in the program (`number_operators` answers in the
REPL).

**(d) Fields of numbers and texts** (`abs`, `round`, `trim`, `upper`, …) stay provided.

### 4. What other languages do

- **Every struct**: Rust has no such type (`dyn Any` is closest); Python `object`; TypeScript
  `object`/`{}`; CUE `{...}` (open struct, "any struct").
- **Empty separator**: Rust `"abc".split("")` gives `["", "a", "b", "c", ""]` and
  `"".split("")` gives `["", ""]`; `replace("", "-")` gives `"-a-b-c-"` and `"-"`. Python
  `split("")` raises `ValueError`, but `replace("", "-")` gives `"-a-b-c-"`. JavaScript
  `split("")` gives `["a", "b", "c"]`.
- **Private fields**: Rust `pub`/private; Python `_name` convention; CUE fields starting with
  `_` are hidden from output and from other packages; Jsonnet `field:: value` is hidden from
  output.
- **Primitive operations**: every language provides integer arithmetic and character tables
  natively (Rust's `f64::abs` is an intrinsic).

### 5. Options

(a) Every struct:
1. **Drop `keys`.** It is `[k for [k, _] in s.fields]`, one short line. Then the library needs
   no "every struct" definition, and no struct gets fields from a library definition by
   privilege. Fewer provided fields, which is the designer's direction.
2. Keep `Struct` and fix it (make `p is Struct` true, keep it from leaking). It still needs
   the privilege that values get computed fields of a library definition they were never
   combined with (true for `List` too; see the note below).
3. Keep `keys` provided.

(b) Empty separators:
1. **Write Rust's answer in the definition**: `"" => ["", ..text.chars, ""]` as the `split`
   arm for an empty `by`. `replace` is `split` then `join`, so it then gives `"-a-b-c-"` and
   `"-"` with no change, exactly matching Rust in every case I checked.
2. Refuse at run time too: `split: { text: Str, by: Str & != "", … }`. A separator that
   arrives as the program runs then needs a `match` first.

(c) Helper fields:
1. Accept, and document that library structs have helper fields.
2. Hidden fields (a new kind of field, as CUE's `_x`). A new concept.
3. Remove the need. The helpers exist only because a field cannot be passed to an inner
   struct under the same name (`{ by: by }`). That is open question 37 (passing a field down
   under the same name). Whatever answers it removes `sep`, `item`, `left`, `original`, …
   from the library.

(d) Number and text fields:
1. **Keep provided**, with the reason in the book. A number is not a struct and a field
   written in the language has no name for the value it belongs to, so `abs` cannot be
   written as a `match` on itself; and character tables (`upper`) are data the language would
   have to carry.

### 6. Recommendation

- (a) **Option 1, drop `keys`.** Write in section 10: "the names alone are
  `[k for [k, _] in s.fields]`". `fields` stays provided.
  Note for the designer: lists have the same privilege today (a value `[1, 2]` reads `sum`
  from `List`'s definition although nothing combined it with `List`). The clean explanation
  is that brackets are short for `List & { first, rest }`, so every bracket list *is*
  combined with `List`. That explanation works for lists because brackets are their own
  notation; it would not work for structs (every `{ … }` would be `Struct & { … }`, and
  `fields` would list `fields`).
- (b) **Option 1, Rust's answer, written in the language.** Static and dynamic then agree,
  and nothing is refused that has a sensible answer.
- (c) **Option 1 for now, and option 3 as the real fix**, through question 37. No hidden
  fields. Helper *definitions* (`insert`, `number_operators`, `order`) should not be visible
  to programs; that is a matter of the library's scope (only the names in section 10's tables
  are exported), not a language feature.
- (d) **Option 1.** Book text (section 10): "The fields of numbers, texts and Bools, and a
  struct's `fields`, are provided by the compiler: a number or a text is not a struct, so no
  field written in the language can name the value it belongs to. Everything else in the
  library is written in the language."

### 7. What it would take to build

(a) remove `Struct` and `keys` (and adjust tests that read `.keys`); (b) one arm in `split`;
(c) a list of exported library names; (d) book text. All small.

---

## Summary of recommendations

| Q | Recommendation |
| --- | --- |
| 7 | `fields` lists all fields; behaviour fields carry `role: Operator` by copying the library's `operator`/`viewer`; `by_fields` compares `data` (the fields that are not behaviour) in `fields` order. Prototype runs today. |
| 14 | The REPL writes a value's data fields (skipping behaviour fields by the mark); structs still have no `repr`/`display` until they give them. |
| 27 | `repr`/`display` take the value in as `of`, like operators take `left`/`right`; `format` reads them; `derived_repr` is an ordinary library value, usable at declaration or at combine. Prototype runs today. |
| 30 | Exact numbers: decimal when it ends, else a fraction (`repr` `1 / 3`, `display` `1/3`); never rounded without a precision. |
| 24 | Precision on an exact number rounds the exact value, half away from zero (as `round`). |
| 17 | `len` in characters; round half away; `[].sum` is 0, written in the library; texts by code point; field order = text order of names; Float32/Float64 compare exactly; `%` defined for all exact numbers by truncation. |
| 16 | Three ranks: `not` > `and` > `or` (as built). |
| 23 | A name walking an unknown list is `_`; `x: > 1` conditions are statements (as built); warn when a pattern name tests against a top-level single value. |
| 34 | Refuse `x is y` by the existing one-default-arm rule; confirm parentheses for `|`/`&` after `is`, with a warning; leave `\b`/`\B` out of the regex syntax. |
| 33 | Drop `keys` (and `Struct`); `split` by `""` gives Rust's answer, written in the language; accept helper fields until question 37 removes them; number/text fields stay provided. |
