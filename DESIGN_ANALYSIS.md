# Design analysis of the open questions

This is a full analysis of every open question in `OPEN_QUESTIONS.md`, written after your
answers of 2026-11-21. Five analysts, each with no context beyond the book, worked through one
group of related questions. Each question has: the decision in one sentence; the background
from zero; the problem with a worked example (with what the compiler does today); what other
languages do and whether it fits; the options with all their consequences; a recommendation
with the exact wording for the book; and what it would take to build. Your own comments were
given to them verbatim and are addressed in each section.

Nothing here is built unless you say so. Already built from your answers: question 2 (full
checking of empty structs, fast), and the decisions recorded for 25, 39 and 7.

## The recommendations at a glance

### Part A: empty values, `never`, and values without end
One design for all of these: **the language is total**. (1) An empty value is an error where it
is written, read or not; patterns may be empty since they only test. (2) A struct is a set of
whole values, so an empty field empties it. (3) A name that mentions itself holds only what can
be built in finitely many steps, so there are no endless values (`naturals`, `powers`, `1..` go;
no case study uses them). (4) Rust's inputs are checked at the door for every reason.
- **Q3, Q12:** an empty value is an error where it is written, in all cases (your idea). `match`
  never sees an empty value.
- **Q2:** keep and check fully (built). A computed field acts as a condition.
- **Q21, Q41, Q9:** answered by (3): one reading of self-mention; `Finite` is `List`;
  `X: Int32 | X` is `Int32`; `zs: [Int32, ..zs]` does not build.
- **Q13:** replace section 5's example.

### Part B: names, scopes, a struct referring to its members
- **Q37:** keep "a name means the nearest field"; add `^name` (the `name` the nearest one hides)
  and Rust's shorthand `{ viewer }`. Removes the renames in section 15, `total` in `counter`,
  `html.graph`'s renames and the library's helper fields. Your "define first, then derived
  values in a second pass" is weighed: it works but rewrites almost every struct.
- **Q19:** to use a field from the other side of `&`, mention it: `number_type: _`.
- **Q4:** keep what is built (another piece narrows a copied field).
- **Q5:** the left of `:` is a pattern; a condition binds nothing, it narrows names already
  there. `..` copies conditions too. The units library moves its offset check into `mul`/`div`.
- **Q38:** not unique to us: it comes from `include` pasting text like C's `#include`. Each file
  becomes its own scope (as Rust modules and Python imports do).
- **Q40/Q20:** keep Rust's rule; `^b` in a pattern means "the set `b` already is"; refuse an
  unused pattern name that hides another.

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

### Part D: lists, stores, the Rust boundary
- **Q28:** the program states the Rust type of everything that crosses (`total: Int64 & …`); the
  compiler never picks an integer size from a range; the section 12 defaults become library
  `extern` lines. (Found: a kept field silently truncated — being fixed.)
- **Q11:** explained from zero (settles, kept fields, sources). `%` follows Rust; `counter`'s
  total uses `wrap`; `clicks` empties because `next` says so.
- **Q6:** name the two shapes `Empty` and `Cons`; a hand-written list names them.
- **Q18:** explained from zero. Reading `rest` copies nothing; member type written `_`.
- **Q39:** Rust's orphan rule: `graph_html` compiles `html.graph` itself and implements the
  store; programs reuse its types; a generated check proves both mean the same definition.
- **Q42:** `[].sum` is `0`; fast Rust versions of `split` and friends become stores named with
  `extern` (no lookup by name). **Q29, Q31, Q25, Q32:** smaller points settled.

### Part E: the library, `fields`, `repr`/`display`, `format`
- **Q7, Q14, Q27 as one design:** fields that are behaviour carry `role: Operator` (your
  metadata idea), got by copying a library definition; `by_fields` compares data fields only;
  the REPL writes data fields only; `repr` takes the value as `of` (like `left`), so a
  `derived_repr` written in the language works at declaration or at combine.
- **Q30, Q24:** exact numbers are written as decimals when they end, else as fractions; precision
  rounds the exact value. **Q17:** text `len` counts characters; halves round away from zero;
  `[].sum` is 0. **Q16:** `not` > `and` > `or`. **Q23, Q34, Q33:** smaller points settled.
# Group A: empty sets, `never`, and programs that do not end

Questions covered: 3, 12, 2, 21, 41, 9, 13 (numbers from `OPEN_QUESTIONS.md`).

Every compiler output quoted below was produced by running the current compiler (a copy of
the repository, `cargo-graph graph repl`, lines piped in). A line starting with `>` is what was
typed; the indented line under it is the answer.

## Recommendations in one line each

- **Q3 (`match` on an empty value; operators):** an empty value is an error where it is
  written. A `match` and an operator need their values, so `(DegreesC & { amount: 20 }) * trip`
  fails at the `*`, whether or not anything reads the product. A `match` never sees an empty
  value, so "an empty value fits both arms" cannot happen. `never` needs no extra meaning: an
  arm whose result is `never` builds only if the compiler can show the arm is never taken.
- **Q12 (empty where nothing reads it):** yes, it is an error, at the statement. This applies
  to every name and field. `b: a + 1` and `{ n: n - 1 }` are both errors where they are
  written. A set used only as a pattern (to test against) may be empty: it fits nothing.
- **Q2 (a struct with an empty field is empty):** keep it, check it fully, and make it fast by
  checking each definition once. With Q3/Q12's rule, the only case left that matters is input
  that comes from Rust. Recommended: Rust's `new`/`set_…` test that the struct has a value for
  the inputs given, for every reason it might not: given fields, conditions and computed
  fields alike. Today they test conditions but refuse to build for computed fields, and under
  Q2 those two are the same thing.
- **Q21 (is an endless list `Finite`):** the question goes away. Recommended: no endless
  values. Every list ends, `len` is always a whole number, `Finite` is the same set as `List`,
  and the special rule built for it ("a field with no value fits no statement that asks
  something of it") is removed.
- **Q41 (three readings):** read every name that mentions itself as "only what can be built in
  finitely many steps". Then `a: b; b: a;` is `never` and does not build, `X: Int32 | X` is
  `Int32` (not "everything"), and the endless-list-fits-a-set question goes away. Today's
  answer `false` for that case is wrong in some cases: `bits is B` below.
- **Q9 (a set or one value?):** the distinction goes away. Under the "finitely many steps"
  reading, a set that mentions itself and a value that mentions itself mean the same thing.
  `zs: [Int32, ..zs]` holds no finite list, so it is `never` and does not build. Other
  languages agree: Elm, Rust, Lean, Agda's `data`, Datalog.
- **Q13 (the example of a value fitting two arms is itself empty):** replace it with "as a
  value known only to be a `Circle & Square` would here". Checked: the compiler refuses it with
  "the value fits two arms".

Together these make a **total** language: every program the compiler accepts gives a value
for every input it accepts, in finite time. Loops that go on forever belong to Rust, which
settles a struct as often as it likes.

---

# Part 0. The whole picture, from zero

This part explains every idea the seven questions rest on, then gives one design that answers
all of them. The per-question sections after it each stand on their own, so they repeat some
of this in short form.

## 0.1 Names are sets

In this language every name stands for a **set of values it could be**. A statement
`name: pattern;` narrows the name to the set the pattern writes:

```
age:    Int32;          // age is some 32-bit whole number, not known yet
adult:  Int & >= 18;    // every whole number from 18 up
answer: 42;             // a set of one value: answer is known
```

A **type** and a **value** are the same kind of thing. `Int32` is a set with many members.
`42` is a set with one member. A name narrowed to one member is **known**. A name with many
members is **not known yet**: when the program runs, it will be one of them, and Rust (the
host language the program lives in) supplies which one.

Several statements about one name all hold together. They intersect, which `&` writes:

```
a: Int32;
a: > 0;
a: 3;        // the same as a: Int32 & > 0 & 3, so a is 3
```

## 0.2 Structs are sets too

A **struct** is values by name, written in braces. Its fields are statements like those of a
program. A field may be **given** (written with a set or a value) or **computed** (written from
other fields):

```
Room: { w: Int32, h: Int32, area: w * h };
kitchen: Room & { w: 3, h: 4 };      // kitchen.area is 12
```

`Room` is a set: every struct whose `w` and `h` are `Int32`s and whose `area` is `w * h`.
`Room & { w: 3, h: 4 }` is the members of `Room` whose `w` is 3 and whose `h` is 4, and there
is exactly one.

A **list** is a struct of a particular shape: `[]` is `{ len: 0 }`, and `[10, 20]` is
`{ first: 10, rest: [20], len: rest.len + 1 }`. So `len` is a computed field like `area`.

## 0.3 The empty set, `never`

Narrowing can leave nothing:

```
odd: Int8 & > 200;     // no 8-bit number is above 200
```

The set with nothing in it is called `never`. Here are the ways the book makes one:

| Written | Why it is empty |
| --- | --- |
| `Int8 & > 200` | two sets that share nothing |
| `n: 30; n: 31;` | two statements that disagree |
| `[one]: [10, 20];` | taking apart a two-member list with a one-member pattern |
| `Room & { w: "wide" }` | a field given a value outside its set |
| `Span & { lo: 9, hi: 2 }` with `Span: { lo: Int32, hi: Int32, lo <= hi: true }` | a condition that does not hold |
| `trip + 1` (a length plus a number, section 11) | neither side's `add` knows the pair, so the result is written as `never` (section 9) |
| `{ n: n - 1 }` | nothing is one less than itself |
| `a: b; b: a;` | a name defined only through itself (as built today) |

An empty set is a perfectly good **set**: "nothing fits" is a real answer to a question. It is
not a **value**: there is nothing to hold, add 1 to, or give to Rust.

## 0.4 What the book says today, and what the compiler does

The book (section 3) says: **a set may be empty, a value may not**, and the error comes
**where a value is needed, not where the empty set is made**:

```
odd: Int8 & > 200;      // builds: odd is never
a:   odd;               // builds, while nothing reads a
b:   a + 1;             // does not build: a has no value to add 1 to
```

Section 6 adds that checks are made where values are needed even if that place is never
reached while the program runs. A set that nothing needs may be empty.

The compiler today follows this in some places and not in others:

```
> odd: Int8 & > 200;
> a: odd;
> b: a + 1;
  error E-NEVER: this has no value: its set is empty         <- error where written
> u: { k: Int32, m: odd + k };                                <- builds: same + on never, in a struct
> s: { n: n - 1 };                                            <- builds
> m: match odd { 1 => 1, _ => 2 };
  error E-NEVER: this has no value: its set is empty         <- match on never: error where written
> bad: (DegreesC & { amount: 20 }) * trip;                    <- builds (units of section 11 loaded)
> lt: trip + time;                                            <- builds
> n: 30; n: 31;                                               <- builds
> sel: { k: Int8, r: match k { > 200 => k + 1, _ => 0 } };   <- builds: an arm that can never be taken
```

So "is an empty value an error where it is written?" gets different answers depending on
whether the statement is at the top of the file or in braces, and on whether the empty value
comes from an operator or from `+` on numbers. Questions 3 and 12 ask which answer is right.

## 0.5 Alex's idea: an empty value is always an error

Alex wrote: *"I think the moment an empty shows up it's an error, in all cases. Unless it lets
us do something like the never type to express you can't reach somewhere."*

It matters what "shows up" means. If it meant **every empty set anywhere, even inside the
compiler's own reasoning**, the language could not work, because emptiness is the answer to
some ordinary questions:

- `match` must check that no value fits two arms. That is exactly the question "is the
  intersection of the two arms' sets empty?". For `match n { 0 => …, > 0 => … }` the answer
  is yes, and it must not be an error.
- `x is Str` with `x: 3` asks whether `3 & Str` is empty. It is, and the answer is `false`.
- `P: Int32 | (Int8 & > 200);` has an empty piece, and the whole is simply `Int32`. This is
  ordinary set algebra: adding nothing to a set leaves it as it was.

So the rule has to be about **values**, not sets. A workable version:

> No name, field, list member, value looked at by a `match`, or value worked on by an
> operator may be empty. Where the compiler sees that one is empty, or may be empty for some
> input, the program does not build, at that place, whether or not anything reads it. A set
> used only to test against (a pattern) may be empty: it fits nothing.

This is the rule recommended below. It is the rule Rust has: in Rust, a type error in a
function nobody runs is still an error.

### What about "never as a way to say you can't reach somewhere"?

In Rust, the type `!` ("never") is the type of an expression that does not produce a value
because it stops the program or jumps away: `panic!()`, `loop {}`, `return`. It exists because
Rust has functions with declared return types, and such expressions must fit any type:

```rust
fn get(x: Option<i32>) -> i32 {
    match x { Some(v) => v, None => panic!("no value") }   // panic!() has type !, fits i32
}
enum Void {}                       // an empty type: no value can be made
fn absurd(v: Void) -> i32 { match v {} }   // zero arms cover an empty type
```

TypeScript's `never` is the empty type. It is used to check that a `switch` covers every case:

```ts
function area(s: Circle | Square) {
  switch (s.kind) {
    case "circle": return …;
    case "square": return …;
    default: const unreachable: never = s;   // error if a case was forgotten
  }
}
```

This language has no `panic`, no early return and no functions, and the compiler already
refuses a `match` that does not cover every case. So neither reason applies. Under the rule
above, though, a checked "this place cannot be reached" comes for free. **An arm's result is
needed only if the arm can be taken**, so

```
first_of: { xs: [Int32 for _ in Finite] & { len: > 0 }, value: match xs {
    []         => never,      // builds only because xs is known not to be empty
    [x, .._]   => x,
} };
```

builds exactly when the compiler can show the `[]` arm is never taken. No new rule is needed,
but nothing new is gained either, because writing only the second arm already builds when
`xs` is known not to be empty. My advice is to keep `never` as the name of the empty set,
useful in error messages and in reasoning, and to give it no other role.

### What about "at run time, never could mean a match failed"?

Under the rule above, **nothing can be empty while the program runs**. Every place that might
be empty was refused when compiling, or narrowed by a `match` that covers every case. The
language already has the right tool for a failure that can happen at run time: section 5,
"Failures are values". Something that can go wrong gives a tag (`Odd`, `Missing`,
`NotANumber`), and whoever uses it matches. So Alex's last thought, *"maybe match itself should
be used for all that"*, is right, and it is what the book already does.

There is one place where run time meets emptiness: the **door to Rust**. Rust's types are
wider than the language's sets. `i32` has no way to say "an `Int32` above 0". So when Rust
gives an input, the generated code tests it, and `new` returns an error (`Mismatch`) if the
input would leave the struct with no value. This already happens for conditions:

```
Span: { lo: Int32, hi: Int32, lo <= hi: true, width: hi - lo };
```

compiles to a Rust `Span::new(…) -> Result<Span, Mismatch>`. That is the only run-time
"empty", and it never gets inside the language.

## 0.6 Endless values and programs that do not end

Alex also wrote: *"I don't think we should allow non termination, like, we can't give infinite
values to rust, so, we can't have an infinite value/looping?"*

Two different things are mixed together here. It helps to separate them.

**An endless value** is a value with no last part. The book has endless lists (section 8):

```
naturals: [0, ..[n + 1 for n in naturals]];   // 0, 1, 2, 3, …
powers:   [1, ..[p * 2 for p in powers]];     // 1, 2, 4, 8, …
tenth:    powers[10];                         // 1024
```

`powers` is a list whose first member is 1 and whose rest is the doubles of itself. Only the
members that are read are worked out, so `powers[10]` takes 11 steps and stops. This is
**laziness**: nothing is worked out until it is asked for.

**A question that does not end** is the real danger. Some questions about an endless value
never finish:

```
first_negative: [x for x & < 0 in naturals][0];   // walks forever: there is none
```

Rust itself has endless values. An iterator such as `(0..).map(|n| n * 2)` is one, and
`(0..).find(|&n| n < 0)` never returns. So "Rust cannot hold an infinite value" is not quite
true. A lazy endless list can be represented as an iterator or a generator closure. What is
true is that the book says endless lists "have no default Rust form", and that every bad case
is an endless question.

Here is every place the language as written today can run without end, or must give up:

| Where | Example | Today |
| --- | --- | --- |
| `len`, `sum`, `sorted` of an endless list | `powers.len` | refused: these need `Finite` |
| a `for` that drops members, then a position read | `[x for x & < 0 in naturals][0]` | refused when seen (E-ENDLESS), "cannot see them all" (book §8) |
| asking whether a value is in a set made from an endless list | `k is in naturals` with `k` from Rust | not built (E-UNSUPPORTED) |
| asking whether an endless list fits a set that mentions itself | `naturals is S` | built, sometimes **wrongly** (see Q41) |
| a set built from itself by arithmetic | `3 is Pow2` with `Pow2: 1 \| Pow2 * 2` | `Pow2` refused ("nothing is worked out from itself") |
| a struct that combines with itself without end | `up: { n: Int, value: Int & (up & { n: n + 1 }).value }` | known `n`: gives up at a depth limit and calls it `never`; from Rust: refused |
| a list or field defined by itself | `{ n: n - 1 }`, `xs: [xs[0]]` | `never` (cycle found) |

A **total** language is one where every question ends. Lean, Agda, Idris (in `total` mode),
Dhall and Datalog are total. Total languages can still have endless values, as long as every
step of reading one ends. Agda calls these **coinductive** values, and requires each to be
**productive**: every member can be reached in finitely many steps. What total languages forbid
is a *search* with no bound, such as the `first_negative` above. In Agda you cannot write
"the first element of a stream that satisfies `p`" without a proof that one exists.

So there are two total designs:

1. **Finite values only.** Endless lists are gone. This is Lean's `inductive`, Agda's `data`,
   Elm, Dhall, Datalog, and in effect Rust (no value in safe Rust is infinite unless built
   with explicit cycles of `Rc`).
2. **Endless values allowed, but only productive ones, and only questions that end.** This is
   Agda's and Idris's `codata`. It keeps `powers` and `naturals`. It needs a second reading of
   self-mention (section 0.7) and a way to say which reading a name uses, and Agda and Idris
   both need separate keywords for it.

## 0.7 Names that mention themselves: two readings

A statement may mention the name it is about. This is the only way to repeat anything (there
are no loops and no functions):

```
Ints: [] | [Int32, ..Ints];               // a list of Int32s
Tree: Leaf | { left: Tree, right: Tree };
fact: { n: Nat, value: Int & match n {
    0 | 1   => 1,
    m & > 1 => m * (fact & { n: m - 1 }).value,
} };
```

Such a statement is an **equation**: `Ints` is a set equal to "`[]`, or an `Int32` followed by
a member of `Ints`". An equation can have more than one solution, so the language must say
which solution it means. There are two natural choices.

**The smallest solution (the "least" reading, or "built in finitely many steps").** Start with
nothing and keep adding whatever the statement can build from what you have:

- round 1: `[]` (needs nothing from `Ints`)
- round 2: every `[i]`
- round 3: every `[i, j]`
- … and the set is everything reached in some round.

`Ints` is then **every list of `Int32`s that ends**. An endless list is never reached in any
round, so it is not in `Ints`.

**The largest solution (the "greatest" reading, or "no check ever goes wrong").** Start with
everything and remove what fails a check. A value is in `Ints` if checking it one step at a
time never goes wrong. An endless list of `Int32`s passes every step, so it is in. This is
what the book's section 8 says today ("This is how Haskell reads its types").

The two readings agree on ordinary finite values. They differ in these cases:

| Statement | Smallest solution | Largest solution |
| --- | --- | --- |
| `Ints: [] \| [Int32, ..Ints]` | the finite lists of `Int32`s | those, and every endless one |
| `X: Int32 \| X` | `Int32` | everything (`"s"` too) |
| `a: b; b: a;` | `never` | everything |
| `Y: Y;` | `never` | everything |
| `Pow2: 1 \| Pow2 * 2` | 1, 2, 4, 8, … (what was meant) | every number (the book's own complaint) |
| `zs: [Int32, ..zs]` | `never` (no finite list fits) | every endless list of `Int32`s |
| `ones: [1, ..ones]` | `never` | the one endless list 1, 1, 1, … |
| `powers: [1, ..[p * 2 for p in powers]]` | `never` | the one list 1, 2, 4, … |
| `fact & { n: 5 }` | the struct with value 120 | the same |
| `up & { n: 1 }` (never ends) | `never` | anything (`value` is never constrained) |

Note the last row. Under the smallest reading, **a computation that never ends has no value**:
`never`. Combined with Alex's rule ("an empty value is an error"), that gives a total
language from rules the book already has, with no new rule. The compiler must be able to show
each value is not empty, and showing that a value from `fact` is not empty is the same as
showing that `fact` ends.

The compiler today mixes both readings:

```
> a: b; b: a;
> a
  never                       <- smallest reading
> X: Int32 | X;
> "s" is X
  true                        <- largest reading
> Y: Y;
> 5 is Y
  false                       <- smallest reading
> Y2: Y2 & Int32;
> "s" is Y2
  false                       <- smallest reading (largest would give Int32)
> zs: [Int32, ..zs]; z1: zs[1] + 1;     <- builds: zs used as one unknown list
> ones: [1, ..ones]; probe: ones is zs;
> probe
  true                        <- zs used as a set (largest reading)
```

## 0.8 How other languages handle this

| Language | Empty type | Recursive types read as | Self-defined values | Can a program run forever? |
| --- | --- | --- | --- | --- |
| Rust | `!`, `enum Void {}`; a value of it cannot be made | finite (only through `Box`, `Vec`) | no `let rec`; `const X: i32 = X;` is "cycle detected" | yes (`loop {}`); `const` evaluation has a step limit |
| TypeScript | `never`; `string & number` is `never` | `type Ints = [] \| [number, ...Ints]`: finite tuples | `type A = B; type B = A` is an error | yes |
| Haskell | `Void` | includes endless and partial values | `xs = 1 : xs` is fine (lazy); `x = x` runs forever | yes |
| OCaml | empty variant `type t = \|` | finite in principle | `let rec xs = 1 :: xs` builds a cycle; `let rec x = x + 1` is refused | yes |
| Elm | `Never` | finite (strict language) | `ones = 1 :: ones` is refused: "defined directly in terms of itself, causing an infinite loop" | only through recursive functions |
| Lean 4 | `Empty` | `inductive`: finite only | must be structurally decreasing or proven to end (`termination_by`); otherwise `partial` | no, unless marked `partial` |
| Agda / Idris | `⊥` / `Void` | `data`: finite; `codata` / coinductive: endless, must be productive | termination checker refuses non-decreasing recursion | no (Idris: in `total` mode) |
| Dhall | `<>` (empty union) | no recursion at all (encodings instead) | a name cannot mention itself | no: every Dhall program ends |
| CUE | `_\|_` ("bottom"), an error | recursive definitions allowed; values must be finite | `a: b, b: a` is allowed and both are `_` (anything); `a: [a]` is a "structural cycle" error | no |
| Nix / Jsonnet | none | n/a | lazy: `rec { a = b; b = a; }` is an error **only when forced** ("infinite recursion encountered") | yes |
| Datalog | an empty relation | smallest solution | `a(X) :- b(X). b(X) :- a(X).` gives both empty | no (finite data, no arithmetic) |
| Prolog | failure | depth-first search | `pow2(X) :- pow2(Y), X is Y*2.` loops on `pow2(3)` | yes |
| SQL | empty result | `WITH RECURSIVE`: smallest solution | | yes, with `UNION ALL` and no bound |
| Zig | `noreturn` | | compile-time code has a step quota (`@setEvalBranchQuota`) | yes at run time |

The languages closest to this one are **CUE** (open structs, `&` that intersects, an empty
result that is an error) and **Datalog** (sets defined by rules, smallest solution, every
program ends). Both are total. Both make an empty or conflicting value an error where it is.
CUE does this at export, which reads every field. Datalog reads recursive definitions by the
smallest solution.

## 0.9 The recommended design

Four rules. None of them is an exception to another, and together they answer all seven
questions.

**Rule 1: a value is never empty, and this is checked where it is written.** Every name,
field, list member, value looked at by a `match`, and value worked on by an operator must be
known not to be empty. If one is, or may be for some input, the program does not build at that
place, read or not. Sets used only to test (patterns, the right of `is`, a piece of `|`) may be
empty. An arm's result counts only if the arm can be taken. *(Q3, Q12)*

**Rule 2: a struct is a set of whole values.** Each value of a struct holds one value in
every field, so every statement in its braces is something all its values meet. If one field
has no value, the whole struct has none, and so does a struct or list holding it. *(Q2)*

**Rule 3: only what is built in finitely many steps.** A statement that mentions its own name,
directly or through others, means the smallest solution: the values that can be built from it
in some finite number of steps. There are no endless values. A struct that combines with
itself has a value only if the combining ends. *(Q9, Q21, Q41)*

**Rule 4: Rust is checked at the door.** When Rust gives a struct its inputs, `new` and
`set_…` test that the struct has a value for them, and return an error if not. Values the
program makes for itself are never tested while it runs: rules 1 to 3 have already shown they
exist. *(Q2's consequence for inputs)*

How the book's examples fare under these rules:

| Example | Book today | Under the four rules |
| --- | --- | --- |
| `odd: Int8 & > 200;` | builds | does not build, at `odd` |
| `a: odd; b: a + 1;` | `b` does not build | `odd` does not build |
| `{ n: n - 1 }` | `never`, builds | does not build |
| `small & { n: 300 }` | `never` | does not build |
| `small: { n: Int32, small: Int8 & n }` (the definition) | builds | builds: it holds the structs whose `n` is an `Int8` |
| `clamp: { n: Int32, value: Int8 & n }`, given `n` by Rust | does not build | builds; `Clamp::new` returns an error for an `n` outside `Int8`. With the `match`, no error is possible and `new` returns no `Result` |
| `trip + time`, `trip + 1`, `(DegreesC & { amount: 20 }) * trip` | `never`; error where read | error at the operator |
| `Room & { w: "wide" }` | `never` | does not build |
| `[one]: pair;` | `one` is `never` | does not build |
| `Ints`, `Tree`, `List` | include endless values | finite values only |
| `Finite: List & { len: Nat }` | the lists that end | the same set as `List` (kept as a name, or removed) |
| `naturals`, `powers`, `facts` with `1..`, `1..` | endless lists | do not build; write a bound: `powers: [1, ..[powers[i] * 2 for i in 0..63]]` |
| `sums: [0, ..[sums[i] + xs[i] for i in 0..xs.len]]` | builds | builds: it ends, and each member reads an earlier one |
| `Pow2: 1 \| Pow2 * 2` | holds every number | means the powers of two, but asking `3 is Pow2` does not build, because the compiler cannot show the question ends |
| `fact`, `fib` | build | build: each step is given a smaller whole number, bounded below |
| `a: b; b: a;` | `never` (built) | `never`, so does not build |
| `X: Int32 \| X` | everything | `Int32` |
| `[x for x & < 0 in naturals][0]` | never ends | cannot be written (no `naturals`) |
| section 5's `Circle & Square & { r: 1.float, side: 1.float }` | said to fit two arms | does not build (it is empty); the example is replaced |

**What is lost.** Endless lists as a way to write "and so on". The shortest versions of
`naturals`, `powers` and `facts`. And any search whose length depends on run-time data and
cannot be bounded: the steps of the Collatz sequence, Newton's method "until it converges",
"the nth prime" for an `n` from Rust. These are written with a **fuel** field, a whole number
of steps allowed, and a tag for running out:

```
tag OutOfSteps;
collatz: { n: Int & >= 1, fuel: Nat, steps: (Nat | OutOfSteps) & match [n, fuel] {
    [1, _]         => 0,
    [m & > 1, 0]   => OutOfSteps,
    [m, f]         => match (collatz & { n: match m % 2 { 0 => m / 2, _ => 3 * m + 1 },
                                         fuel: f - 1 }).steps {
        OutOfSteps => OutOfSteps,
        s          => s + 1,
    },
} };
```

`fuel` is a whole number that is smaller each time `collatz` combines with itself, so the
compiler sees that it ends. Lean, Agda and Dhall programmers write exactly this. Anything
truly unbounded can also be an `extern` Rust item.

**What is gained.**

- One reading for every name, so question 9 disappears.
- No special rule for `len` of endless lists, so question 21 disappears.
- No run-time failure inside the language. The only run-time error is Rust giving an input
  outside a set, and it is visible in Rust's types as a `Result`.
- `Pow2` and `X: Int32 | X` mean what they look like.
- The compiler never answers wrongly about endless lists (see `bits` in Q41).
- Programs whose structure is a loop are written the way the book already wants: Rust drives
  the outer loop by calling `settle` (section 12), and each settle is a finite step. This is
  the Elm architecture, and it is how CUE and Dhall are used: a total description, run by a
  host that loops.

**Laziness stays, with a narrower meaning.** A field nobody reads is not worked out while the
program runs, and a `match` works out only the arm it takes. That is how the program runs.
What changes is what is checked: every field is checked when compiling, as in Rust, where
every field of a struct must type-check whether or not anything reads it.

**Alternatives considered and not recommended.**

- *Keep the book's "error only where a value is needed".* Questions 3 and 12 then need
  separate rules for a `match` on an empty value (the empty value lies inside every set, so it
  fits every arm). An unused helper that is wrong stays hidden until someone reads it. Nix and
  Jsonnet work this way, and their users find errors late.
- *Keep endless lists with the largest reading (Haskell, and CUE for reference cycles).* `Pow2`
  and `X: Int32 | X` silently mean "everything". `a: b; b: a;` means "anything" and builds.
  Endless lists need the special `len` rule (Q21). Several questions cannot be guaranteed to
  end, and the compiler must refuse them case by case.
- *Keep endless lists, but only productive ones, with a separate marker for them (Agda's
  `codata`).* This is correct and total, but it needs a second kind of definition (a keyword,
  or a rule telling the two apart) for one feature (`powers`) that no case study uses. That is
  a special case in Alex's sense.

## 0.10 Book wording (all four rules)

Section 3, replacing "A set may be empty. A value may not." and the paragraph after it:

> **A set may be empty. A value may not.** `Int8 & > 200` has nothing in it. It is `never`,
> the empty set. As a pattern it simply fits nothing: `Int32 | (Int8 & > 200)` is `Int32`, and
> `5 is Int8 & > 200` is `false`. But a name, a field and a member of a list each hold a value,
> and so do what a `match` looks at and what an operator works on. Each of these must be known
> not to be empty. Where one is empty, or may be empty for some of what it could be given, the
> program does not build, at that place, whether or not anything reads it:
>
> ```
> odd: Int8 & > 200;      // does not build: odd has no value
> ```

Section 3, the struct bullet (already reworded for question 2; extended):

> **A struct with an empty field is empty.** A struct is a set of values, and each value of
> it holds one value in every field. So every statement in its braces, given or computed, is
> something each of its values meets. `{ n: Int32, small: Int8 & n }` is the structs whose `n`
> is an `Int8`: given 300 there is no such struct, and `small & { n: 300 }` does not build. A
> struct held in a field, or as a member of a list, is a value like any other: if it is empty,
> so is what holds it.

Section 8, replacing the two-readings list, "A set that mentions itself" and the endless lists:

> **A name that mentions itself holds what can be built in finitely many steps.** Start from
> what its statement gives without mentioning the name, then build again from that, and so
> on. Every value reached this way is in the set, and nothing else is. `Ints: [] | [Int32,
> ..Ints]` gives `[]`, then every one-member list, then every two-member list, and so on, so it
> holds every list of `Int32`s. A statement with nowhere to start builds nothing:
> `a: b; b: a;`, `xs: [1, ..xs]` and `{ n: n - 1 }` are `never`, so they do not build. So
> every value ends: every list reaches the empty list, and its `len` is a whole number.
>
> A struct that combines with itself, like `fact`, has a value only if the combining ends.
> When what it is given is known, the compiler works it out, and does not build if it cannot
> finish. When what it is given arrives while the program runs, the compiler must see that it
> ends: each time the struct combines with itself, it is given a part of a value it was given
> (a member, a `rest`, a field) or a whole number that is smaller and has a lower bound. A
> search that might not end is given a number of steps it may take, and a tag for running
> out. Repeating without end is Rust's part: Rust settles a struct as often as it likes
> (section 12).

Section 12, after "An input whose set has a condition is tested when it is set":

> **Rust is checked at the door.** A Rust type is wider than a set: `i32` cannot say "an
> `Int8`". When Rust gives inputs, `new` and `set_…` test that the struct has a value for them.
> Every set and condition its statements say is tested, given and computed alike, and an error
> is returned if one does not hold. Where the compiler can see that the struct has a value for
> every input Rust can give, there is nothing to test, and `new` returns the struct itself. To
> take every input, narrow it with a `match` (section 6).

## 0.11 What it would take to build, overall

- **Rule 1 (eager check):** small to medium. The check already exists for top-level
  statements. It must be applied to every field of every definition, and to the values a
  `match` and an operator look at. The risk is speed: checking every field of every
  definition is the work that made full Q2 checking slow (0.2 s became 141 s on the units
  tests). The fix is the same as for Q2 (see that section): check each definition once, not
  each value made from it.
- **Rule 2 (full struct check):** being done by another agent. It must be made fast by
  checking per definition (Q2, part 7).
- **Rule 3 (finite values only):** medium, mostly removal. Remove endless lists, `1..` and
  the code that checks endless lists against sets (about 16 places in `book/lists.rs`, a few
  elsewhere), the special `len` rule, and the run-time trap "a value demanded its own result",
  which can no longer happen. Change the check of sets that mention themselves to the smallest
  reading. On finite values this is a simple walk that always ends, because each step goes
  into a part of the value. New work: a termination check for structs that combine with
  themselves when the input arrives from Rust. Start with the two common shapes (structural:
  given a part of what it was given; numeric: given a smaller whole number, using the range
  prover the compiler already has), and refuse the rest. When inputs are known, keep today's
  depth limit, reworded as "could not show this ends". About 10 to 15 tests on endless lists
  change, plus section 8 of the book.
- **Rule 4 (door):** small. Door tests already exist for conditions (`Mismatch`). They extend
  to computed fields that may be empty, by testing those fields' sets after working them out.
  Only fields the compiler cannot show to be non-empty are tested.

---

# Q3. What does `match` do with an empty value, and so what do operators give?

## 1. In one sentence

When the value a `match` looks at is empty, is the program wrong right there, or is the
`match` itself just empty, and so is `(DegreesC & { amount: 20 }) * trip` an error at the `*`
or only where its result is read?

## 2. Background, from zero

**Sets and `never`.** Every name in this language stands for a set of values it could be.
`n: Int32;` says `n` is some 32-bit whole number. `n: 3;` says it is exactly 3. Sets can be
intersected with `&`. When two sets share nothing, the result is the empty set, written
`never`: `Int8 & > 200` is `never`, because no 8-bit number is above 200.

**`match`.** A `match` looks at a value and picks the arm whose set the value is known to be
in:

```
sign: { n: Int32, word: match n {
    0   => "zero",
    > 0 => "positive",
    _   => "negative",       // taken when no other arm fits
} };
(sign & { n: 5 }).word        // "positive"
```

The arms are not tried in order, so a value must never fit two arms. If the compiler cannot
see that, the program does not build. The arms must cover every value `n` could be.

**Tags.** `tag NotMine;` makes a value equal only to itself, used to say "this case is not
mine". Section 5 calls these "failures are values".

**Operators.** `a * b` is not built into the language. It reads the field `mul` of both sides.
Each side answers with a result, or with the tag `NotMine` if it does not know that pair. The
book writes `a * b` as this `match` (section 9):

```
match (a.mul & { left: a, right: b }).value {
    NotMine => match (b.mul & { left: a, right: b }).value {
        NotMine => never,     // neither side knows the pair: no value
        y       => y,
    },
    x => match (b.mul & { left: a, right: b }).value {
        NotMine => x,
        y       => x & y,     // both know it: the answers must agree
    },
}
```

**The units example (section 11).** A quantity is a struct `{ unit, dims, amount }`. Its
`mul` multiplies two quantities, with a **condition** (a statement every value of a struct
must meet) that neither unit has an offset:

```
[a & Quantity, b & Quantity] => Quantity & {
    …,
    a.unit.offset == 0 and b.unit.offset == 0: true,
},
```

Degrees Celsius have an offset (273.15), so `(DegreesC & { amount: 20 }) * trip` (20 °C times
12.5 km) meets the arm, but the struct it builds breaks the condition. That struct is `never`.

**"Where a value is needed".** Section 3 says an empty set is fine as long as nothing needs
its value. The error comes "where a value is needed, not where the empty set is made". A
`match` needs the value it looks at: it must test it.

## 3. The problem

Follow `(DegreesC & { amount: 20 }) * trip` through the expansion. The left side's `mul`
answers with an empty struct, so the outer `match` is given `never`. Two readings follow:

- **By the letter of section 3:** a `match` needs its value, the value is `never`, so the
  program does not build **at the `*`**, even if nothing reads the product.
- **By section 11's intent:** the product is `never`, and the program fails only "wherever
  its value is needed".

A second problem: `never` lies inside every set, because the empty set is a subset of every
set. So "is the value known to be in the arm's set?" is true for **every** arm. An empty value
fits both `NotMine` and `x`, which section 5 forbids.

What the compiler does today, with section 11 loaded:

```
> bad: (DegreesC & { amount: 20 }) * trip;          <- builds
> bad
  error E-NEVER: this struct has no value: one of its conditions does not hold
> odd: Int8 & > 200;
> m: match odd { 1 => 1, _ => 2 };
  error E-NEVER: this has no value: its set is empty   <- a match on never fails where written
```

So the compiler gives an operator's `match` the lazy reading and a written `match` the eager
one. That is two rules for one construct.

## 4. What other languages do

- **Rust.** A `match` on a value of an empty type is allowed and needs zero arms
  (`match void {}`). It can never run, because no value of the type exists. An expression that
  produces no value (`panic!()`) has type `!` and fits anywhere. Errors are found where the
  code is written, even in code that never runs. Fits partly: Rust's "no value can exist, so
  the match never runs" is the same idea as rule 1 below, but Rust needs `!` for diverging
  code, which this language does not have.
- **TypeScript.** `string & number` is `never`. A conditional type over `never` gives `never`
  (it "distributes" over an empty union), so `never` passes silently through type-level code
  until a value must be assigned to it. Fits poorly: silent propagation is the lazy reading,
  which hides errors far from their cause.
- **Haskell.** `case undefined of …` runs forever or crashes **when forced**. Nothing is
  checked until run time. Fits poorly: the language checks while compiling.
- **CUE.** Closest to this language. `a: 1 & 2` is `_|_` ("bottom"), and it is an error when
  the configuration is exported, wherever it is. CUE's `if` and disjunctions drop an arm that
  is bottom (`(1 & 2) | 3` is `3`): an empty set is fine as a *piece* of a set, an error as a
  *value*. Fits well: this is the distinction recommended here.
- **Python.** No static check. An exception is raised when the bad line runs. Does not fit.

## 5. Options

**(a) A `match` on an empty value is itself empty; the error comes only where its result is
needed.**
- Rule: "A `match` whose value is empty is empty."
- The expansion in section 9 works as written, and section 11's "never, so none of them
  builds wherever its value is needed" stays.
- Needs a special case: the "fits two arms" rule must make an exception for an empty value,
  which fits every arm.
- Errors appear where the result is read, which may be far from the `*` that caused them.
- An unread `bad: (DegreesC & …) * trip;` builds silently.

**(b) A `match` needs its value: an empty value is an error at the `match`.**
- This is the letter of the book. The operator error appears at the `*`.
- But the book's own section 3 example (`a: odd;` builds, `b: a + 1;` does not) then makes a
  distinction that depends on whether you write `+` or something else, unless option (c) is
  also taken.

**(c) Alex's idea, made precise: every value must be known not to be empty, checked where it
is written.** No name, field, list member, value a `match` looks at, or value an operator works
on may be empty. Where one is or may be, the program does not build at that place, read or
not. Patterns (sets used only to test) may be empty.
- `bad: (DegreesC & { amount: 20 }) * trip;` does not build, at the `*`.
- `odd: Int8 & > 200;` does not build either. The book's section 3 example changes.
- A `match` never meets an empty value, so "fits two arms" needs no exception.
- In the operator expansion, the arm `NotMine => never` is a value that is empty. By the rule,
  the operator does not build if that arm can be taken, which is exactly "if both sides answer
  `NotMine`, it does not build". No rule beyond the definition is needed.
- An arm's result counts only if the arm can be taken. With `sign & { n: 5 }`, the arms `0`
  and `_` cannot be taken, and nothing in them is checked. Without this, a known value would
  make the other arms' bodies into errors.
- What becomes impossible: naming an empty set on purpose. Nothing in the book needs one. In
  this language `T | never` is just `T`, so there is no use like Rust's `Result<T, !>`.
- This also answers question 12.

## 6. Recommendation

**Option (c).** It is one rule with no exceptions. It removes the "empty fits every arm"
puzzle by never letting an empty value reach a `match`. It puts the error where the mistake
is (the `*`), and it matches how Rust, CUE and TypeScript users expect type errors to behave.
Alex's further thoughts:

- *"Unless it lets us do something like the never type to express you can't reach
  somewhere"*: it does, for free. `_ => never` as an arm builds only if the compiler can show
  the arm is never taken. That is a checked "unreachable", but it adds nothing, since the arm
  can simply be left out.
- *"Maybe at runtime we can use it to represent the case where a match failed"*: under (c) a
  `match` cannot fail at run time. Its arms cover everything, and nothing empty reaches it.
  The one run-time check is at the door to Rust (an input outside its set gives an error to
  Rust). Failures inside the language are tags you match on (section 5).
- *"Maybe match itself should be used for all that"*: yes. A value that may be missing is
  narrowed with a `match`, as section 6's `clamp` shows.

Book wording, section 3 (replacing "A set may be empty. A value may not." and its paragraph):

> **A set may be empty. A value may not.** `Int8 & > 200` has nothing in it. It is `never`,
> the empty set. As a pattern it simply fits nothing: `Int32 | (Int8 & > 200)` is `Int32`, and
> `5 is Int8 & > 200` is `false`. But a name, a field and a member of a list each hold a value,
> and so do what a `match` looks at and what an operator works on. Each of these must be known
> not to be empty. Where one is empty, or may be empty for some of what it could be given, the
> program does not build, at that place, whether or not anything reads it. A `match` therefore
> never looks at an empty value, and only the arms that can be taken are checked.

Section 9, replacing the bullet "If both sides answer `NotMine`, the result is `never`":

> - **If both sides answer `NotMine`, the result is `never`,** the empty set, so the operator
>   does not build where it is written (section 3). The same goes for an answer that is itself
>   empty, like the product of a temperature and a length in section 11.

Section 11: "Each of these is `never`, so none of them builds wherever its value is needed"
becomes "Each of these is `never`, so none of them builds".

## 7. What it would take to build

Small. The operator path must check that each side's answer is not empty before matching on
it (the top-level `match` already does). The cost is in rule 1 as a whole (question 12): every
field of every definition is checked. Risk: tests that expect `bad: … * trip;` to build until
read (`book_units.rs` checks only the read) need no change. Tests that rely on an unread
empty name building (for example `n: 30; n: 31;` builds with a warning, per the
implementation log) change to "does not build".

---

# Q12. Is an empty value an error where it is used, even if nothing reads the result?

## 1. In one sentence

Is a statement that works something out from an empty value (`b: a + 1` with `a` empty) an
error where it is written, or does it just make another empty value, like `{ n: n - 1 }`?

## 2. Background, from zero

Every name stands for a set of values. `odd: Int8 & > 200;` narrows `odd` to the 8-bit numbers
above 200, and there are none, so `odd` is the empty set, `never`.

A set and a value are different. A set may be empty: "nothing fits" is an answer. A value
cannot be empty: there is nothing to hold, add to, or give to Rust. The book (section 3) puts
the line here: an empty set is an error only **where a value is needed**:

```
odd: Int8 & > 200;      // builds: odd is never
a:   odd;               // builds, while nothing reads a
b:   a + 1;             // does not build: a has no value to add 1 to
```

**Structs and fields.** `{ n: n - 1 }` is a struct with one field `n`. Inside braces a field's
name means what that field holds, so this says "`n` is one less than `n`". No number is, so
the field is `never`. Section 8 says such a struct "is `never`, and cannot be used where a
value is needed". So it builds until something uses it.

## 3. The problem

`b: a + 1` works out `a + 1`, which needs `a`'s value, and it is an error where written.
`{ n: n - 1 }` works out `n - 1`, which needs `n`'s value, and it is not. Both are "working out
something from an empty value". The book gives two answers.

Today's compiler:

```
> odd: Int8 & > 200;
> a: odd;
> b: a + 1;
  error E-NEVER: this has no value: its set is empty     <- error where written
> s: { n: n - 1 };                                        <- builds
> u: { k: Int32, m: odd + k };                            <- builds: the same `odd + …`, in braces
> u
  u: { k: Int32, m: never }
> n: 30; n: 31;                                           <- builds: an empty name, unread
```

So the same expression `odd + something` is an error at the top of a file and fine in braces.

## 4. What other languages do

- **Rust**: every expression is checked, run or not. `fn unused() -> u8 { 300 }` does not
  compile ("literal out of range") although nothing calls `unused`. `const X: i32 = X;` is a
  "cycle detected" error. Fits: the language checks while compiling, and Rust's users expect
  this.
- **Nix and Jsonnet** (lazy configuration languages): an error is raised only when forced.
  `let x = 1 + "a"; in 5` gives `5`. `rec { a = b; b = a; }.c` is fine, and only reading `a`
  says "infinite recursion encountered". Fits the book's current text, and Nix users know
  the cost: errors hide in unread attributes until someone reads them, often in another
  project.
- **CUE**: a conflict (`_|_`) anywhere in what is exported is an error, read or not. A conflict
  inside an unused definition is reported by `cue vet`. Fits well.
- **Haskell**: `x = 1 + "a"` is a type error whether used or not (types are checked eagerly),
  but `x = undefined` is fine until forced (values are lazy). Here a set *is* the type, so the
  Haskell analogue of an empty set is a type error, which Haskell reports eagerly.
- **TypeScript**: `let x: never = 5` is an error where written. A type alias that reduces to
  `never` is not an error until a value is assigned. Fits: types (sets) may be empty, values
  may not.

## 5. Options

**(a) Lazy everywhere: an empty value is only an error where something reads it.** `b: a + 1`
builds (b is just `never`), and so does `{ n: n - 1 }`. Consistent, but an unread mistake is
never reported, so a library can ship broken definitions. A `match` on an empty value needs a
special case (it fits every arm; see Q3). Section 3's example changes.

**(b) Eager for values worked out from an empty value, lazy for names that are empty
themselves.** That is the book today. `b: a + 1` fails but `a: odd` and `{ n: n - 1 }` do
not. The line between "worked out from" and "is" is not stated anywhere, and the compiler
draws it differently in braces. It would need a stated special case.

**(c) Eager everywhere (Alex's "an empty is an error in all cases").** Every name, field, list
member, value a `match` looks at, and value an operator works on must be known not to be
empty, checked where written, read or not. `odd: Int8 & > 200;` does not build. Neither does
`{ n: n - 1 }`, nor `n: 30; n: 31;`. Sets used only as patterns may be empty (`x is Int8 & >
200` is just `false`). An arm's body is checked only if the arm can be taken (so a known value,
which picks one arm, does not turn the other arms into errors).

What changes in the book under (c):
- Section 3's `odd` / `a` / `b` example becomes one line that does not build.
- Section 4: "`[one]: pair;` makes `one` `never`" becomes "does not build". "If the two
  differ, `limit` is `never`" likewise.
- Section 6: "A set that nothing needs may be empty" is removed. "Checks are made where values
  are needed" becomes "Checks are made on every value, whether or not it is reached".
- Section 8: "`{ n: n - 1 }` describes no value, so it is `never`, and cannot be used where a
  value is needed" becomes "… so it does not build".
- Section 11's `never` list: "none of them builds" (no "wherever its value is needed").
- The compiler: every field of every definition is checked, including structs nobody uses.

What it makes possible: a library author learns about a broken field when they write it, not
when a user reads it. What it makes impossible: keeping a deliberately empty name around.
Nothing in the book needs that: `T | never` is `T`, so an empty set as a placeholder is never
useful.

## 6. Recommendation

**Option (c).** It is the same answer as question 3, one rule for both, and it matches Alex's
comment ("same with Q12"). It also gives the reason why `{ n: n - 1 }` is wrong, which is
"there is no value", not "it is read". So it does not matter whether anyone reads it.

One point to decide with it: today `{ m: m }` (a field that is just itself) is built as
`never` ("nothing is worked out from itself"). Read as a fact about one value, `m` equals `m`
is true of everything, so `m` would be "anything". Under rule 3 of Part 0 (a name that mentions
itself holds only what is built in finitely many steps), `m` is built from nothing and is
`never`, as built. I recommend keeping the built answer, and with (c) it is an error where
written. That is what Rust (`const X: i32 = X;` is an error), Elm and Dhall do.

Book wording: the section 3 paragraph given under Q3, and in section 6, "Checks are made where
values are needed, not when they are reached" becomes:

> - **Every value is checked, not just the ones that are reached.** Wherever the program has
>   a value (a name, a field, a member, what a `match` looks at), it must be known not to be
>   empty, even if nothing reads it, and even if, as the program runs, that place is never
>   reached. Otherwise a value could be wrong without anyone noticing.

## 7. What it would take to build

Small to medium. The check exists, but runs only where values are read. It must run on every
field of every definition. The risk is speed: this is the same work as checking structs fully
for question 2, which made the units tests go from 0.2 s to 141 s before any caching. Checking
each definition once (see Q2, part 7) is what makes it affordable. Tests that build an empty
name on purpose (the log mentions `n: 30; n: 31` and `v: Str; v: 3` "now build") are turned
into "does not build" tests.

---

# Q2. When a field of a struct is empty, is the whole struct empty?

Status: decided provisionally ("a struct with an empty field is never"). Alex now asks: "we
should check fully and make it fast. I don't know what the consequences are." Another agent is
building the full check. This section explains what the rule means and every consequence it
has, and how it fits Alex's idea from Q3 that any empty value is an error.

## 1. In one sentence

If one field of a struct has no value, does the whole struct have no value (so not even its
other fields can be read), and what does that do to real programs?

## 2. Background, from zero

**Names are sets.** `n: Int32;` says `n` is some 32-bit whole number. `Int8 & > 200` (the 8-bit
numbers above 200) is empty, written `never`.

**A struct is a set of structs.** `Point: { x: Int32, y: Int32 }` is every struct with an
`x` and a `y` that are `Int32`s. Fields can be **given** (`x: Int32`, a set to pick from) or
**computed** from other fields:

```
Room: { w: Int32, h: Int32, area: w * h };
kitchen: Room & { w: 3, h: 4 };       // & narrows: the Rooms whose w is 3 and h is 4
kitchen.area                           // 12
```

**Conditions.** A statement whose left side is an expression is a condition every value of the
struct meets:

```
Span: { lo: Int32, hi: Int32, lo <= hi: true };
Span & { lo: 9, hi: 2 }                // nothing: the condition fails
```

**The rule under question: "A struct is a set of values, and each value of it holds one value
in every field."** Think of the struct as a table with one column per field. Each row is one
possible struct value. A row exists only if every column has a value in it. So if some column
can have no value for a given row, that row is not in the table. If every row is missing, the
table is empty.

Example: `small: { n: Int32, small: Int8 & n };`

| n | small = Int8 & n | row exists? |
| --- | --- | --- |
| 5 | 5 | yes |
| -100 | -100 | yes |
| 300 | nothing | **no** |

So `small` (the definition) holds exactly the rows whose `n` is an `Int8`. It is not empty.
But `small & { n: 300 }` picks the row for 300, which does not exist, so it is `never`, and
`(small & { n: 300 }).n` cannot be read either, even though `n` itself looks fine.

**The key consequence, stated plainly: a computed field is also a condition.** `small: Int8 & n`
does two things. It says what `small` is, and it says "`n` must be an `Int8`". These two
structs are the same set:

```
{ n: Int32, small: Int8 & n }
{ n: Int32, n is Int8: true, small: n }
```

Every consequence below follows from this.

## 3. The problem: all consequences, with examples

Today's compiler (rule built for top-level structs, with the nested-struct shortcut):

```
> small: { n: Int32, small: Int8 & n };
> (small & { n: 5 }).small
  5
> (small & { n: 300 })
  never
> (small & { n: 300 }).n
  error E-NEVER: this struct has no value: its field `small` is empty
```

**1. A field you never read can reject values.**

```
Room:  { w: Int32, h: Int32, area: w * h, aspect: w / h };
> (Room & { w: 3, h: 0 }).area
  error E-NEVER: this struct has no value: its field `aspect` is empty
```

Without `aspect`, `(Room & { w: 3, h: 0 }).area` is `0`. Adding a field that divides makes
every `Room` with `h: 0` disappear, even for code that only wants `area`. This is the
consequence most likely to surprise. It is also what Rust does: a Rust struct literal computes
every field, so `Room { w, h, area: w * h, aspect: w / h }` panics at `h == 0` whatever you
read later. Under the rule, the error comes when compiling instead.

**2. `clamp` (section 6).**

```
clamp: { n: Int32, value: Int8 & n };
```

This is `small` again. Its set is "`n` is an `Int8`". If `n` is known, the compiler decides.
If `n` arrives from Rust (any `i32`), some inputs leave no struct. Today:

```
> clamp: { n: Int32, value: Int8 & n };
> clamp.n
  error E-NEVER: this struct may have no value: its field `value` may be empty (narrow it with a `match`)
:rust   ->  `clamp`: E-NEVER: the output `value` may have no value
```

The `match` version builds and gives Rust a plain `Clamp::new(ClampInputs { n })` with no
`Result`.

**3. `trip + time` (section 11).** Adding a length to a time makes `dims` empty (a metre power
of 1 and 0 at once), so the whole quantity is empty. Before the rule, `(trip + time).amount`
gave `13.4`, a number with no meaning. Now:

```
> lt: trip + time;
> lt.amount
  error E-NEVER: this struct has no value: its field `dims` is empty (its field `m` is empty)
```

This is the rule doing its job.

**4. `Room & { w: "wide" }` and `[10, 20] & [10, 20, 30]`.** Both become empty as a whole, as
the book already said. `(Room & { w: "wide", h: 2 }).h` does not build.

**5. Conditions.** `(Span & { lo: 9, hi: 2 }).lo` does not build (it gave 9 before).

**6. Nested structs.** `outer: { inner: small & { n: 300 }, label: "x" }` holds an empty
struct in a field, so `outer` is empty and `outer.label` should not build. Today, because of
the shortcut kept for speed:

```
> outer.label
  "x"            <- should not build
> outer
  never          <- but the struct itself is shown as never
```

**7. Lists of structs.** A list is a struct (`first`, `rest`, `len`), so a list with an empty
member is empty. Today:

```
> lst: [small & { n: 5 }, small & { n: 300 }];
> lst.len
  2              <- should not build
> lst[0].n
  5              <- should not build
```

**8. Endless lists.** A list's `len` is `rest.len + 1`. For an endless list like
`powers: [1, ..[p * 2 for p in powers]]` there is no whole number one more than itself, so
`len` has no value. By this rule the whole list is empty. The compiler today avoids that with a
special rule (question 21). Under the recommended design there are no endless lists, so the
conflict disappears.

**9. Operator fields.** `add`, `mul` and the rest are fields too:
`Vec2: { add: { left: _, right: _, value: match [left, right] { … } } }`. Under the rule, `add`
must itself have a value. Its `left` and `right` are wide (`_`), and for pairs it does not
know it answers `NotMine`, which is a value, not empty. So it is fine. But if an arm of an
operator builds a struct with a condition that can fail (section 11's `mul` with its offset
condition), then for those pairs the operator's `value` is empty. That makes the `add`/`mul`
struct empty **for those pairs**, not the quantity it belongs to, because `left` and `right`
are the operator struct's own given fields. The quantity stays fine. Using `*` on such a pair
is an error at the `*` (Q3).

**10. Inputs from Rust.** A struct Rust runs has inputs (fields Rust gives). Rust's `i32` is
wider than `Int8`, so Rust can give a 300 that leaves no struct. Today the compiler handles
the two equivalent forms differently:

```
Span: { lo: Int32, hi: Int32, lo <= hi: true, width: hi - lo };
        -> builds; Span::new returns Result<Span, Mismatch> (tested at the door)
Room: { w: Int32, h: Int32, area: w * h, aspect: w / h };
        -> refused: "the output `aspect` may have no value"
```

But under this rule, a condition and a computed field that may be empty are the same thing
(the two `small` forms above). Treating them differently is a special case.

**11. Library helpers.** When the rule was built, two library structs (`join`'s `tail`,
`insert`'s `after`) turned out to have helper fields that were empty for some inputs. They had
only worked because nothing read those fields alone. Both were rewritten. Every field of every
library struct must now make sense for every value of the struct.

**12. Speed.** To know a struct is not empty, every field must be worked out or shown not to
be empty, recursively into nested structs and list members. Doing that for every value made
the units tests go from 0.2 s to 141 s, which is why nested structs got the shortcut.

**How it interacts with Alex's Q3 idea.** With "an empty value is an error where it is
written", consequences 3 to 7 are no longer silent `never`s. They are build errors at the
statement that makes them. Q2 then decides two things only:

- *How far the error spreads:* the whole struct, and whatever holds it. Without Q2, `outer`
  could be built with a broken `inner`, and the Q3 rule would only catch `inner` when read.
- *What a definition means:* `small` and `clamp` are not errors. They are sets with fewer
  members than their given fields suggest. The only place that "fewer members" can bite is
  where values come from outside the program, which is Rust. So the real open part of Q2 is
  consequence 10.

## 4. What other languages do

- **Rust.** Building a struct computes every field. A field that panics (division by zero)
  stops the whole construction, so a struct with a bad field never exists. This is the rule,
  checked at run time. Fits.
- **CUE.** Closest. `{ a: 1, b: 1 & 2 }` is `_|_`, the whole struct, and unifying with a
  struct that has a bottom field gives bottom. Values must be fully valid to be exported. Fits
  exactly.
- **TypeScript.** Since TypeScript 3.9, `{ kind: "a" } & { kind: "b" }` (a conflict on a
  literal field) reduces the **whole** object type to `never`. A conflict on other fields
  (`{ x: string } & { x: number }`) leaves an object with `x: never`. So TypeScript chose
  "whole struct" only for discriminant fields, a special case. It fits as a warning about
  half-measures.
- **Haskell.** Records are lazy: `(Room 3 0 (3*0) (div 3 0))` is fine until `aspect` is forced,
  so the other fields can be read. This is the opposite rule (option (b) of the original
  question). It does not fit a language that checks while compiling.
- **Python.** `dataclass` with `__post_init__` raising an exception: the object is never made.
  Same as Rust.
- **SQL.** A row that violates a `CHECK` constraint (on any column) is rejected as a whole.
  Same as the rule.

## 5. Options

The rule itself is decided. The options are about the parts still open: the nested shortcut,
speed, and Rust inputs.

**Checking nested structs:**
- (i) Keep the shortcut: inner structs are checked only on given fields. Fast, but wrong:
  `outer.label` gives "x" when `outer` is `never`.
- (ii) Full check, as slow as it is. Correct, but 141 s on the units tests is not usable.
- (iii) **Full check, made fast by checking each definition once.** "Two things with the same
  definition are the same thing" (section 1), so whether a field can be empty depends only on
  its statement and on what it reads. Work it out once per definition, with its inputs wide,
  and keep the answer:
  - If a field can never be empty for any value of its inputs (most fields: `area: w * h` on
    `Int32`s, an exact sum, a known constant), mark it **always has a value** and never look
    at it again for any value made from that definition.
  - Only fields that **may** be empty (`Int8 & n`, `w / h`, a condition) are checked per value,
    and only when something they read has changed. That is the same "what changed" analysis
    `settle` already uses (section 13).
  - Operator fields (`add`, `mul`, …) whose given fields are only `left` and `right` depend on
    nothing in the value. Check them once per definition.
  - Nested structs and list members: a member made from a definition whose fields are all
    "always has a value" needs no check beyond its given fields, which is exactly today's
    shortcut, now justified. Only members with a "may be empty" field are worked out.

**Rust inputs (consequence 10):**
- (A) **Refuse to build** whenever a struct Rust runs may be empty for some input, whether by
  a condition or a computed field. Consistent, but it breaks section 12's "an input whose set
  has a condition is tested when it is set", and every narrowed input set (`n: Int32 & > 0`
  from Rust) would need a `match`.
- (B) **Test at the door, for every reason:** `new` and `set_…` check that the struct has a
  value for the inputs given, for its given sets, conditions and computed fields alike, and
  return an error if not. Where the compiler can show the struct always has a value, there is
  no test and no `Result`. `clamp` without the `match` builds, and Rust gets
  `Clamp::new(…) -> Result<Clamp, Mismatch>`. With the `match`, Rust gets plain `Clamp`.
  Static safety is kept in Rust's types: Rust cannot ignore the `Result`.
- (C) Keep today's split: conditions are tested at the door, computed fields are refused. This
  is a special case, since the two `small` forms mean the same set but behave differently.

## 6. Recommendation

Keep the rule (Alex's provisional decision), with **(iii)** for checking and **(B)** for Rust
inputs.

Why (B): it is the only one of the three with no special case. It is what section 12 already
does for conditions, and Rust's types make the failure visible. It also gives the designer's
"use never at runtime to represent the case where a match failed" a precise and small meaning:
the only run-time "no value" is Rust handing over an input that does not fit, and Rust gets it
as an error, never the language. Section 6's lesson stays: to take *every* `Int32`, write the
`match`. What changes is that forgetting it gives a `Result` in Rust instead of a build error.

Exact book wording, section 3 (the struct bullet):

> - **A struct with an empty field is empty.** A struct is a set of values, and each value of
>   it holds one value in every field. So every statement in its braces, given or computed, is
>   something each of its values meets. `{ n: Int32, small: Int8 & n }` is the structs whose
>   `n` is an `Int8`, the same set as `{ n: Int32, n is Int8: true, small: n }`. Given 300
>   there is no such struct, so `small & { n: 300 }` does not build, and nor does reading its
>   `n`. A struct held in a field, or as a member of a list, is a value like any other: if it
>   is empty, so is what holds it.

Section 6, the `clamp` passage:

> Given an `n` that arrives while the program runs, `clamp` has no value when `n` is not an
> `Int8`. So when Rust gives `n`, `Clamp::new` tests it and may return an error (section 12).
> To take every `Int32`, narrow it with a `match`. An arm names a new value known to be in the
> arm's set: …

Section 12, the door paragraph given in Part 0, section 0.10.

## 7. What it would take to build

- The full check (iii): medium. A per-definition table "field → always has a value / may be
  empty, and what it reads", filled once when the definition is first used, then looked up.
  The existing shortcut becomes the fast path for "always has a value" members. The risk is
  getting "always has a value" wrong (it must be proved, not assumed): use the range prover
  the compiler already has, and treat anything it cannot prove as "may be empty".
- The door (B): small. `Mismatch` tests exist for conditions. Add tests for computed fields
  marked "may be empty", run in `new`/`set_…` after working those fields out. Run-time cost:
  only the "may be empty" fields are worked out at the door.
- Tests: those listed in consequences 6 and 7 flip to "does not build". The units test speed
  must be watched; the target is to stay within a small factor of 0.2 s.

---

# Q21. Is an endless list `Finite`, given that `never` lies inside every set?

## 1. In one sentence

How does the language tell an endless list from a list that ends, when the obvious test ("is
its `len` a whole number?") is fooled by the empty set?

## 2. Background, from zero

**Lists are structs.** The empty list is `{ len: 0 }`. A non-empty list is
`{ first, rest, len: rest.len + 1 }`. `[10, 20]` is `{ first: 10, rest: [20] }`, and its
`len` is 2.

**Endless lists.** A list may be defined from itself (section 8):

```
powers: [1, ..[p * 2 for p in powers]];   // 1, 2, 4, 8, …
powers[10]                                // 1024: only 11 members are worked out
```

It never reaches the empty list. Its `len` would have to be "one more than itself", and no
whole number is. So `len` has no value: `never`.

**`List` and `Finite`** are written in the library (section 10):

```
List:   { len: 0 } | { first: _, rest: List, len: rest.len + 1 };
Finite: List & { len: Nat };      // Nat: the whole numbers from 0 up
```

`Finite` is meant to be "the lists that end", needed by `sum`, `sorted` and a Rust `Vec`.

**The empty set lies inside every set.** "Is A inside B?" means "is every member of A a member
of B?". For the empty set that is true of every B, because it has no members to fail.

## 3. The problem

Is `powers` in `Finite`? Its `len` is `never`. "Is `never` inside `Nat`?" is true. So by the
letter, `powers` is `Finite`, which is exactly wrong.

What was built is a new rule: **"a field with no value fits no statement that asks something
of it (`len: Nat`), but agrees with a statement that gives nothing either (`len: rest.len +
1`)"**. It works:

```
> powers is List
  true
> powers is Finite
  false
> powers.len
  error E-NEVER: this list does not end, so its `len` is no whole number
```

But it is a special case: one kind of statement treats `never` differently from another. And it
contradicts question 2's rule ("a struct with an empty field is empty"), under which `powers`
(whose `len` is empty) is itself empty, and `powers[10]` could not be read.

Alex's Q3 idea makes it worse: if any empty value is an error where it is written, `powers`
does not build at all, because its `len` is empty.

## 4. What other languages do

- **Haskell**: `length [1..]` runs forever. Nothing in the type says a list ends. Fits poorly:
  it is the problem, not a solution.
- **Agda / Idris**: two different types. `List A` (data, always finite) and `Stream A` /
  `Colist A` (codata, may be endless). `length` exists only on `List`. Fits in spirit, but
  needs two kinds of definition.
- **Lean, Elm, Rust, Dhall**: lists are always finite. An endless sequence is a different thing:
  an iterator in Rust, a function from index to value in Lean (`Nat → α`). Fits: no special
  rule needed.
- **Rust iterators**: `(0..).len()` does not compile, because `RangeFrom` does not implement
  `ExactSizeIterator`. "Has a length" is a separate property, given only to things that end.
  Fits: the same idea as `Finite`, without needing `never`.
- **CUE**: values are finite (they must be exportable as JSON). No endless lists.

## 5. Options

**(a) Keep endless lists and the built rule.** It is a special case, it conflicts with Q2's
rule, and with Q3/Q12's rule `powers` does not build anyway.

**(b) Keep endless lists, and give `len` a value for them**, such as a tag `Endless` with
`Endless + 1` equal to `Endless`. Then `len: Nat` rejects it honestly. But `+` on numbers must
then know about the tag, the compiler must find that `len` solves "x = x + 1" as `Endless`,
and `{ n: n - 1 }` might then also find a solution. This is a lot of machinery for one
feature.

**(c) Keep endless lists as a separate kind of value that has no `len` at all** (the Agda /
Idris way: `List` with `len`, `Stream` without). This needs a second definition of lists and a
way to choose between them, and `[1, ..rest]` notation must decide which it makes.

**(d) No endless values (the total design).** A name that mentions itself holds only what is
built in finitely many steps, so every list ends and `len` is always a whole number. `powers`
written as above is `never` and does not build. Written with a bound, it does:

```
powers: [1, ..[powers[i] * 2 for i in 0..63]];   // 64 members, each read from the one before
```

`Finite` and `List` become the same set. The special rule is removed. `sum`, `sorted`, `for`,
`Vec`: every list qualifies.

What is lost: `naturals`, `powers`, `facts` with `1..`, and the `1..` range. None of the
case studies (sections 11, 14, 15) uses them. The "carry a value along" idiom of section 8
(`sums`) ends already and is unaffected.

## 6. Recommendation

**(d).** It fits Alex's comments ("we can't have an infinite value/looping"), removes a
special rule, and makes Q2 and Q3 consistent with lists. The words the book gives to lists that
end ("a whole number for a list that ends") lose their caveat.

Book wording, section 10:

> ```
> List: { len: 0 } | { first: _, rest: List, len: rest.len + 1 };
> ```
>
> `List` mentions itself, and holds what can be built from it in finitely many steps
> (section 8): `{ len: 0 }`, then every list of one member, then of two, and so on. So every
> list ends, and its `len` is a whole number. `Finite` is another name for `List`, kept for
> the places that want to say so.

Section 4: remove "A list that does not end never reaches the empty list, and its `len` is no
whole number (section 8)" and the `1..` row of the table.

## 7. What it would take to build

Mostly removal: the special rule, the endless-list paths in `book/lists.rs` (about 16 places)
and a few in `for`, `show` and `sets`, and `1..`. About 10 to 15 tests about endless lists
change to "does not build" or use a bound. Low risk, because no case study depends on endless
lists.

---

# Q41. Names and sets that mention themselves: three readings to confirm

## 1. In one sentence

What do `a: b; b: a;` and `X: Int32 | X` mean, and what should happen when the compiler is
asked whether an endless list fits a set?

## 2. Background, from zero

**Names are sets.** `x: y` says "`x` lies inside whatever set `y` is". Several statements about
a name all hold.

**A name may mention itself.** That is the only way to repeat in this language:

```
Ints: [] | [Int32, ..Ints];    // a list of Int32s: empty, or an Int32 followed by Ints
```

Such a statement is an **equation** in a set: "`Ints` equals `[]` or an `Int32` followed by a
member of `Ints`". An equation can have several solutions, so the language must say which one
it means.

- **Smallest solution:** start from nothing and add whatever the statement can build. Round
  one gives `[]`, round two every `[i]`, then every `[i, j]`, and so on. Only values built in
  finitely many steps are in.
- **Largest solution:** start from everything, and keep what never fails a check made one step
  at a time. An endless list of `Int32`s never fails a step, so it is in.

The book's section 8 picks the largest ("holds every value that can be checked against it,
one step at a time, without any step going wrong… This is how Haskell reads its types").

**Endless lists**, such as `naturals: [0, ..[n + 1 for n in naturals]]` (0, 1, 2, …), exist
under the largest reading.

## 3. The problem

Three cases, with today's compiler:

**`a: b; b: a;`**: neither statement gives anything except the other name. Smallest
solution: nothing (`never`). Largest: everything.

```
> a: b; b: a;
> a
  never
> c: a + 1;
  error E-NEVER: this has no value: its set is empty
```

Built as the smallest. Section 8's text says the largest.

**`X: Int32 | X;`**: smallest solution: `Int32`. Largest: everything.

```
> X: Int32 | X;
> "s" is X
  true
```

Built as the largest, so a text is an `X`, which is surely not what anyone writing this
means. And `Y: Y` and `Y2: Y2 & Int32` are built the other way (`5 is Y` is `false`, `"s" is
Y2` is `false`). Three statements of the same shape get two readings.

**Does an endless list the compiler cannot see through fit a set?** Built as `false`. But
`false` claims "not in the set", which can be wrong:

```
> bits: [0, ..[1 - n for n in bits]];     // 0, 1, 0, 1, …
> bits[3]
  1
> B: [] | [0 | 1, ..B];                  // lists of 0s and 1s
> bits is B
  false                                  <- wrong: every member of bits is 0 or 1
> I8: [] | [Int8, ..I8];
> bits is I8
  false                                  <- wrong too
```

Under the book's reading `bits` is in both sets. The compiler estimates the members an endless
list *may* have (here, any whole number), sees that this estimate is not inside `0 | 1`, and
answers `false`. An estimate that is too wide can only show "true", never "false".

## 4. What other languages do

- **Datalog**: smallest solution, always. `a(X) :- b(X). b(X) :- a(X).` leaves both empty, and
  every Datalog program ends. Fits very well: sets defined by rules, no functions.
- **Prolog**: depth-first search. `x(X) :- x(X).` loops forever when asked. Shows what goes
  wrong without a reading that ends.
- **CUE**: `a: b, b: a` is allowed and both are `_` (anything): a reference cycle adds no
  constraint (the largest solution). But `a: [a]` (a structure containing itself) is an
  error. So CUE takes the largest solution for plain cycles and forbids endless structure.
- **TypeScript**: `type A = B; type B = A;` is an error ("circularly references itself").
  `type X = number | X` is also an error. Recursive aliases must go through a structure
  (`type Ints = [] | [number, ...Ints]`). Fits as a design: a cycle with nothing in between is
  a mistake.
- **Rust**: `type A = B; type B = A;` is "cycle detected". `struct S(S);` is "recursive type has
  infinite size". Types are finite.
- **Haskell**: `type A = B; type B = A` is an error (cycle in type synonyms). `data` types are
  read with endless values included. The value `x = x` loops forever.
- **Agda / Lean**: inductive types are the smallest solution, and coinductive types (Agda) the
  largest. You choose with a keyword.

## 5. Options

**(a) Largest solution everywhere (the book's section 8 text).** `a: b; b: a;` and `X: Int32 |
X` hold everything, and `Pow2: 1 | Pow2 * 2` holds every number (the book itself says so and
warns against it). Endless lists exist, and asking whether one fits a set can only be answered
by proof from its definition, otherwise it does not build (never `false`). A cycle with
nothing in it silently means "anything", which under Q3's rule builds without complaint.

**(b) Smallest solution everywhere (the total design).** `a: b; b: a;` is `never`, so it does
not build (Q3's rule). `X: Int32 | X` is `Int32`. `Y2: Y2 & Int32` is `never`. `Pow2` means
the powers of two. There are no endless values, so the third case cannot arise. Every check
of a value against a set that mentions itself goes into a part of the value at each step, and
values are finite, so every such check ends.

**(c) Smallest for cycles with nothing in between, largest through a structure** (roughly what
is built for lists, and what CUE does). A rule that depends on how the cycle is written: a
special case.

**For the third case alone** (if endless lists stay): it must **not build** unless the compiler
can show the answer from the list's definition. Answering `false` is unsound (`bits`).

## 6. Recommendation

**(b).** It is the reading Datalog uses, the closest relative of this language, and it makes
all three cases plain:

- `a: b; b: a;` is `never`: does not build. Confirms what is built.
- `X: Int32 | X` is `Int32`. Change what is built.
- The endless-list case disappears with endless lists (Q21). If endless lists are kept anyway,
  change today's `false` to "does not build" whatever else is decided, because `false` is
  wrong for `bits`.

Book wording, section 8, replacing the two-readings list and "A set that mentions itself":

> **A name that mentions itself holds what can be built in finitely many steps.** Start from
> what its statement gives without mentioning the name, then build again from that, and so
> on. Every value reached this way is in the set, and nothing else is. `Ints: [] | [Int32,
> ..Ints]` gives `[]`, then every one-member list, then every two-member list, and so on, so it
> holds every list of `Int32`s. `X: Int32 | X` is just `Int32`. A statement with nowhere to
> start builds nothing: `a: b; b: a;`, `xs: [1, ..xs]` and `{ n: n - 1 }` are `never`, so they
> do not build.

## 7. What it would take to build

Small to medium. Checking a finite value against a set that mentions itself, by descending
into its parts, is what is built for finite values today. The changes are: the `X: Int32 | X`
path returns the smallest set instead of everything, the endless-list paths are removed (with
Q21), and `Pow2`-like sets (arithmetic on the set itself) are refused when asked about,
because the compiler cannot show the question ends. They are refused today already, with a
different message.

---

# Q9. A name that mentions itself: a set, or one value?

## 1. In one sentence

When a statement mentions its own name, as in `zs: [Int32, ..zs]`, is the name a set of many
values (every list that fits) or one particular value not yet known, and how is that decided?

## 2. Background, from zero

**Every name is a set.** `age: Int32;` says `age` is one of the `Int32`s. A name narrowed to one
member is **known** (`answer: 42;`). A name with many members is **not known yet**: when the
program runs, it is one of them. Section 6 says such a value "is not special. It is simply
wide".

**Section 8 gives a name that mentions itself two meanings**, "depending on whether the name is
a set of many values or one value":

- **A set** (`Ints: [] | [Int32, ..Ints]`) holds every value that passes a check made one step
  at a time. This includes endless lists.
- **A value** (`powers: [1, ..[p * 2 for p in powers]]`) is "the one value its statement
  describes", worked out a member at a time.

## 3. The problem

Whether a name is "one value" is what the compiler is trying to work out. It cannot be the
input to choosing the reading. For `zs: [Int32, ..zs]`:

- As a **set**: every endless list of `Int32`s.
- As **one value**: one endless list, each member some `Int32`, not known yet.

Today's compiler uses both readings in one program:

```
> zs: [Int32, ..zs]; z1: zs[1] + 1;      <- builds: zs is one list not known yet
> ones: [1, ..ones]; probe: ones is zs;
> probe
  true                                    <- zs is a set holding ones
> zs is List
  error E-NO-FIELD: nothing says this value has a field `len`
```

## 4. What other languages do

(Alex asked: "compare against other languages".)

- **Haskell** separates the two **by syntax**: types and values live in different namespaces.
  `data Ints = Nil | Cons Int Ints` is a type, and `zs = 1 : zs` is a value. A type includes
  endless values. A value defined by itself is the one value that results from unfolding it
  (`zs` is 1, 1, 1, …), and `x = x` runs forever. This works only because Haskell knows from
  the keyword which one you meant. This language has one namespace and one kind of thing, so it
  cannot copy this.
- **OCaml**: `let rec zs = 1 :: zs` makes one cyclic value. `let rec x = x + 1` is refused. Types
  are separate. Same limitation as Haskell.
- **Elm**: `ones = 1 :: ones` is refused: "The `ones` value is defined directly in terms of
  itself, causing an infinite loop." Recursive types (`type Ints = Nil | Cons Int Ints`) hold
  finite values only. One reading: finitely built.
- **Rust**: no self-defined values (`let` cannot mention itself, and `const X = X` is a cycle
  error). Recursive types hold finite values. One reading.
- **CUE** (one namespace, like this language): a field that mentions itself through other
  names (`a: b, b: a`) is "anything". A structure that contains itself (`a: [a]`) is an error.
  Values are finite. CUE does not need two readings, because there are no endless values.
- **Datalog** (one namespace of relations): every recursive definition is the smallest
  solution. No distinction is needed.
- **Agda / Lean**: the choice is made by keyword: `data` / `inductive` (finite, smallest) or
  `codata` / `coinductive` (may be endless, largest).
- **Python**: `xs = []; xs.append(xs)` makes a cyclic list by changing it after making it.
  There is no definition by equation. Not comparable.

**The pattern:** languages that have one namespace (CUE, Datalog), or are total (Elm, Rust,
Lean), use **one** reading: finitely built. The languages that have both readings (Haskell,
Agda) need syntax to tell them apart.

## 5. Options

**(a) Decide by syntax**, as Haskell does: for example, a capitalised name is a set, a
lowercase name a value. This is a naming convention turned into meaning. It is a special case,
and it contradicts "a type and a value are the same kind of thing".

**(b) Decide by whether the statement narrows to one value** (what section 8 says). This is
circular for `zs`, because whether it is one value is what is being worked out.

**(c) One reading: the largest solution.** "One value not known yet" and "a set" then mean the
same thing (section 6: a value not known yet *is* its set). `zs` is the set of every endless
`Int32` list, and as a value it is one of them. `powers` has exactly one member under this
reading, so "the one value it describes" falls out. Consistent, but it brings back all of
Q41's problems: `a: b; b: a;` and `X: Int32 | X` are "everything", and questions about endless
values may not end.

**(d) One reading: the smallest solution (finitely built).** As in (c), a value not known yet
and a set are the same thing, so there is nothing to decide. `zs: [Int32, ..zs]` has no finite
member, so it is `never` and does not build. `ones`, `powers`, `naturals` likewise. A value
that mentions itself and ends, such as `sums: [0, ..[sums[i] + xs[i] for i in 0..xs.len]]`, is
the one list built member by member, the same as before.

## 6. Recommendation

**(d).** The question exists only because the book gives self-mention two meanings. With one
reading there is nothing to choose, and the finitely-built reading is the one the languages
closest to this one use (CUE, Datalog, Elm). It also fits Alex's "no infinite values", and it is
the same decision as Q21 and Q41.

Book wording, section 8: replace the opening list ("What it means depends on whether the name
is a set of many values or one value: …") with the paragraph given under Q41, and add:

> A name narrowed to one value is a set of one, so the same rule covers it. `sums` below is
> the one list its statement builds, a member at a time, each from the ones before it. `zs:
> [Int32, ..zs]` builds no list in finitely many steps, so it is `never`, and does not build.

## 7. What it would take to build

Nothing beyond Q41 and Q21. The "one unknown endless list" path (`zs[1] + 1` building) is
removed with endless lists.

---

# Q13. The example of a value that fits two arms is itself empty

## 1. In one sentence

Section 5's example of a value that "could fit two arms" turns out to have no value at all,
so it needs a different example.

## 2. Background, from zero

```
Circle: { r: Float64, area: r * r * 3.0 };
Square: { side: Float64, area: side * side };
kind: match c { Circle => "circle", Square => "square" };
```

A `match` picks the arm whose set the value is known to be in, and a value must not be able to
fit two arms. Structs are open: a struct may have more fields than a set mentions. So a value
with an `r`, a `side` and an `area` could be both a `Circle` and a `Square`.

`&` combines: `Circle & Square & { r: 1.float, side: 1.float }` is a struct that is both.

## 3. The problem

That value's `area` must be `1.0 * 1.0 * 3.0 = 3.0` and also `1.0 * 1.0 = 1.0`. No number is
both, so the field is empty, and by question 2's rule the whole struct is empty. An empty value
is not "a value that fits two arms". It is no value. Today:

```
> both: Circle & Square & { r: 1.float, side: 1.float };
> both
  never
> kind: match both { Circle => "circle", Square => "square" };
  error E-NEVER: this struct has no value: its field `area` is empty
```

So the book's example fails for a different reason than the one it illustrates.

## 4. What other languages do

Not a language-design question. For reference, Rust and TypeScript illustrate overlapping
patterns with a value that is plainly in both (`match 5 { 0..=9 => …, 5..=20 => … }`).

## 5. Options

**(a)** Make the two areas agree: `{ r: 0.float, side: 0.float }` gives 0.0 for both. Checked:

```
> both: Circle & Square & { r: 0.float, side: 0.float };
> both.area
  0.float
> kind: match both { Circle => "circle", Square => "square" };
  error E-MATCH: the value fits two arms of this `match`
```

It works, but a circle of radius 0 is a contrived example.

**(b)** Use a value whose fields are not known, which is the real case where a `match` is
refused (the compiler cannot rule out a value that is both). Checked:

```
> cs2: { v: Circle & Square, kind: match v { Circle => "circle", Square => "square" } };
  error E-MATCH: the value fits two arms of this `match`
```

## 6. Recommendation

**(b)**. It shows the point (the compiler refuses because some value *could* be both) without
an arithmetic coincidence. Book wording, section 5:

> A match is refused when a value could fit two arms, as a value known only to be a
> `Circle & Square` would here. To make a choice that can never be both, give each alternative
> a field that differs.

## 7. What it would take to build

A one-line book edit, plus updating the test that checks this sentence, if there is one.
# Group B: names, scopes, and referring to a struct's own members

Questions covered: 37 (passing a field down under the same name), 19 (`Shape.number_type`
instead of `..Shape`), 4 (pieces of a definition and `..`), 5 (does `..` copy conditions, and
what a condition is), 38 (pattern names across included files), the note of 40 (`a is b` with
a field `b`), the helper-field point of 33, and a refinement of 20 (Rust's rule for bare names
in patterns, already decided).

Part 1 treats all of these as one design problem, as you asked, and ends with one proposed
design. Part 2 takes each question on its own, in the seven parts of the brief. Everything
marked "today" was run on a copy of the current compiler (`cargo graph repl`). The outputs are
pasted as they came out.

## Recommendations in short

- **Inside braces, keep "a name means the nearest field of that spelling".** Add one marker,
  `^name`, which means **the next one out**: the `name` that the nearest `name` hides. Add the
  Rust shorthand `{ viewer }`, which says the field `viewer` and the name `viewer` around the
  braces are the same value. This fixes Q37, `next`'s braces, the renames in `html.graph`, and
  removes most of the library's helper fields (Q33).
- **Fields that come from the other side of `&` are not seen unless the braces mention
  them.** To use one, say it in the braces: `number_type: _`. That adds no rule (it works
  today) and answers Q19 and the second half of Q4. A path such as `Shape.number_type` keeps
  meaning the set of every Shape's `number_type`.
- **Q4, first half:** another piece of a definition narrows (`B.x` is `never`), as built.
- **Q5:** a condition is a statement whose left side is a pattern that narrows the names it
  mentions. `..` copies all statements, conditions included. In a copied statement, the
  copied struct's own field names mean the new struct's fields, and every other name keeps
  the meaning it had where it was written. Also rewrite the units case study so its offset
  check is in the arm's pattern; that removes the problem in section 14 (shown working below).
- **Q38:** make a file a scope of its own: an included file's names are looked for in that
  file, in the files it includes and in the library, and never in the file that includes it.
  The library already works this way.
- **Q40 / Q20:** keep Rust's rule. Let `^name` in a pattern mean "the set `name` already is",
  so `a is ^b` tests against the field `b`. Refuse a pattern name that hides another name and
  is never used, and point to `^b` in the message.
- **"self":** do not add it. Everything it would do is done by `name: _` and by `fields`.
- **Your "define first, then add the derived values" idea** is examined in full (option F2 in
  Part 1). It fixes Q37 with no marker at all. But it changes almost every struct in the book,
  and it brings a hazard where names can be captured. My recommendation keeps its useful part:
  the pieces of one definition see each other's fields.

---

# Part 1. The whole problem, from zero

## 1.1 The parts of the language this is about

**Statements.** A program is statements `name: pattern;`. The right side writes a set, and
the statement says the name lies in it. `a: 3;` says `a` is exactly 3. `Adult: Int & >= 18;`
says `Adult` is any whole number from 18 up. A name that is narrowed to one value is "known".
There is no order: statements can refer to each other in any order.

**Structs.** `{ x: 3, y: 4 }` is every struct whose `x` is 3 and whose `y` is 4 (it may have
other fields too). Inside braces, the statements are fields. A field may be **computed** from
the other fields:

```
room:      { w: 3, h: 4, area: w * h };
room_area: room.area;          // 12
```

`w` and `h` are **given**. `area` is computed. The book's way of reading this is: *think of
one value of the struct at a time; in it, each field holds one value; a field's name in the
braces means what that field holds in the same value.*

**`&` (combining).** `A & B` is what is in both sets. For structs it has the fields of both
sides. This is also how you give a struct its inputs, where other languages would pass arguments:

```
Room:    { w: Int32, h: Int32, area: w * h };
kitchen: Room & { w: 3, h: 4 };
size:    kitchen.area;         // 12
```

In this report, writing `X & { … }` to supply fields is called **giving** fields to `X`. It is
the language's only way to use a struct like a routine with inputs.

**`..` (copying).** `{ ..origin, y: 5 }` copies every field statement of `origin` into these
braces. A field written in the same braces replaces the copied one. Copying checks nothing:
the result need not be what the original was.

**Pieces.** Several statements about one name are one definition written in pieces:

```
Rectangle: Shape & { ..Shape, width: number_type, height: number_type };
Rectangle: { area: width * height };
```

**Conditions.** The left of `:` may be an expression: `Span: { lo: Int32, hi: Int32, lo <= hi:
true };` says every `Span` has `lo <= hi`.

**Patterns in `match` and `for`.** `match v { 0 => "zero", n => "other" }` picks the arm whose
set `v` is known to be in. A bare name in an arm follows Rust's rule (decided in Q20): a name
defined at the top level of the program (`Str`, `None`, a `tag`, a statement of the file)
means its set, so the arm is a test. Any other bare name makes a new name, which fits
anything.

**`include`.** `include "file";` adds a file's statements to the program. `include "file" as
geo;` makes them one struct called `geo`.

## 1.2 Where a name is looked for today

A **scope** is a place where names are made: a file, a pair of braces, a `match` arm, a
`for`. A name is looked for in the scope it is written in, then in the one around it, and so
on outwards. The first name of that spelling wins. So:

- **R1. The nearest field wins, even the one being written.** In `{ n: n - 1 }`, both `n`s
  are the same field. Nothing is one less than itself, so this is `never` (the empty set).
- **R2. The braces of `X & { … }` are their own scope.** They see the fields written in them,
  and the scopes around them. They do not see the fields of `X`.
- **R3. Pieces of a definition share one scope.** In the `Rectangle` pieces above, the second
  piece sees `width` from the first. (As built: the shared scope holds the fields written in
  any piece, and those copied in with `..`. It does not hold fields that come only from the
  `&` side.)
- **R4. A path to a named set means that set's field, as a set.** `Room.area` is the set of
  every room's area. It is not "this value's area".
- **R5. In patterns, Rust's rule** (above).
- **R6. `include` without `as` pastes the file's text in.** Its statements and the program's
  are statements of one scope.

## 1.3 Four things a name inside braces might be meant to refer to

1. **(a) A field of this struct**: `area: w * h`. This is what R1 gives.
2. **(b) A name in the scope outside the braces that has the same spelling as a field
   here**: "pass my `viewer` on, as your `viewer`". R1 makes this impossible to write
   directly.
3. **(c) A field of this value that comes from somewhere else**: from the other side of `&`,
   or from a named set such as `Shape`. R2 hides these.
4. **(d) The value as a whole**: what Rust's `self` and Python's `self` are. The book has no
   name for it ("There are no methods and no self").

## 1.4 Every place the current rules bite

### B1. Passing a component down (Q37)

Section 15 passes a component `show_user` down a page. `comment_list` has a field
`show_user` and gives it to `comment`, whose field is also called `show_user`. In
`comment & { show_user: show_user }`, R1 makes the right-hand `show_user` the field being
written. So the book renames it first:

```
comment_list: { show_user: UserProfile, items: [[Str, Str] for _ in Finite], viewer: show_user,
    each: [(comment & { show_user: viewer, author: a, words: w }).html for [a, w] in items],
    … };
```

The same thing, small, today:

```
> box: { v: Int32, r: v + 1 };
> outer: { v: Int32, out: (box & { v: v }).r };
> (outer & { v: 4 }).out
error E-NEVER: this struct has no value: its field `out` is empty
> outer2: { v: Int32, w: v, out: (box & { v: w }).r };
> (outer2 & { v: 4 }).out
5
```

### B2. `next` (section 12)

`next` says what kept fields will be at the next settle. Its braces have a field `count`, so
`count` inside them is `next.count`:

```
> counter: { count: Int64, next: { count: count + 1 } };
> (counter & { count: 3 }).next.count
error E-NEVER: this struct has no value: its field `count` is empty
> c2: { count: Int64, total: count + 1, next: { count: total } };
> (c2 & { count: 3 }).next.count
4
```

The book's `counter` has a field `total` only for this reason. Section 12 says so.

### B3. `html.graph`

The HTML library had to rename fields three times for the same reason:

- `el`'s inputs are called `element` and `props` rather than `kind` and `attrs`, because
  `Open & { kind: kind, attrs: attrs }` would be each field mentioning itself.
- `graph_number` takes `key` and `number` rather than `name` and `n`, because of
  `{ name: name, … }`.
- `graph_rows` takes `walked` rather than `steps`.

### B4. The library's helper fields (Q33)

The library written in the language has fields that exist only to give an outer value a
second name:

```
join:       { parts: …, by: Str, sep: by, … (join & { parts: tail, by: sep }).text … };
split_from: { cs: _, bs: _, at: Nat, start: Nat,
              whole: cs, sep: bs, cut: at + bs.len, on: at + 1, begin: start, … };
replace:    { text: Str, this: Str, with: Str, original: text, old: this, new: with, … };
same:       { a: _, b: _, left: a, right: b, … };
```

That is eleven fields. A program can read all of them, and they appear in `fields`.

### B5. Fields from the other side of `&` (Q19, Q4)

```
> S: { k: Int32, a: k };
> R2: S & { b: k };
error E-NAME: nothing called `k` is here
> R: S & { b: Int32 };
> R: { c: k };
error E-NAME: nothing called `k` is here
```

You suggested writing `Shape.number_type` here instead of copying with `..Shape`. By R4 a
path means the whole set, so it is not tied to this value:

```
> R4: S & { b: S.k };
> r5: R4 & { k: 3 };
> r5.b
r5.b                       // not known: b is some Int32, not this value's k
```

Mentioning the field in the braces already works today:

```
> R3: S & { k: _, b: k };
> r3: R3 & { k: 3 };
> r3.b
3
```

### B6. Copying statements (Q5)

```
> Span: { lo: Int32, hi: Int32, lo <= hi: true };
> t: { ..Span, lo: 9, hi: 2 };
error E-UNSUPPORTED: copying a struct that has conditions is on hold (OPEN_QUESTIONS 5)
```

The case study in section 11 hits this. A product of two quantities carries the condition
"both offsets are 0", and `+` copies its left side with `..a`:

```
> speed: trip / time;
> speed.amount
50
> (speed + speed).amount
error E-UNSUPPORTED: copying a struct that has conditions is on hold (OPEN_QUESTIONS 5)
```

### B7. The value as a whole

- Operator fields take the value twice (`left`, `right`). The book says this is "on
  purpose: a struct has no name for itself".
- A struct that wants to write its own `repr` from its own fields needs a way to say "my
  fields". Today `fields` is not a name inside braces:

  ```
  > P: { x: 1, n: fields.len };
  error E-NAME: nothing called `fields` is here
  ```
- Fields of numbers (`abs`, …) cannot be written in the language, because a number is not a
  struct and there is no braces to write them in (Q33).

### B8. Pattern names (Q38, Q40)

A library file uses `n` as a throw-away name in a walk. The program that includes it
happens to define `n: 5`:

```
// lib3.graph
keep: { xs: [Int for _ in Finite], out: [n for n in xs] };

// main3.graph
include "…/lib3.graph";
n: 5;

> (keep & { xs: [1, 5, 7] }).out
[5]                          // the walk became "keep the members equal to 5"
```

Without the program's `n: 5`, the same line gives `[1, 5, 7]`. A `match` in the library with
`n => "other"` as its catch-all stops building as soon as the program defines `n`:

```
error E-MATCH: the arms of this `match` do not cover everything the value could be
```

Inside one struct, the same rule makes a test against a field always true:

```
> F: { a: Int8, b: Int32, w: a is b };
> (F & { a: 1, b: 2 }).w
true
> F2: { a: Int8, b: Int32, w: a is == b };
> (F2 & { a: 1, b: 2 }).w
false
```

### B9. `include` is pasted text

The name clash is not only about patterns. A library and the program that both say
`limit` make one definition with two pieces:

```
// lib4.graph
limit: 10;
ok: { v: Int, fine: v < limit };

// main4.graph
include "…/lib4.graph";
limit: 20;

> limit
never
> (ok & { v: 15 }).fine
error E-NEVER: this struct has no value: its field `fine` is empty
```

The library that comes with the language does not have this problem. The compiler keeps its
names apart (a library pattern name `more` is not captured by a program's `more: [7]`; I
checked). Included files have it because they are pasted in.

## 1.5 What other languages do

The same two questions come up everywhere. (1) In a record or struct written out, do the
fields see each other? (2) In a pattern, is a bare name a new name or a test?

| Language | Fields see siblings? | Reaching the outer name of the same spelling | The value as a whole | Bare name in a pattern |
| --- | --- | --- | --- | --- |
| Rust | No. `S { a: x }` never sees `a`. | Field shorthand `S { viewer }` | `self` in methods, not in literals | New, unless a constant or variant in scope |
| Python | Dict and class bodies: no / partly | Not needed | `self` (an explicit parameter) | Always new; a test needs a dotted name `Color.RED` |
| JavaScript | No | Shorthand `{ viewer }` | `this` | (no patterns; `with (obj)` lets an object's fields capture names, and is banned in strict mode) |
| Haskell | No | Pun `R { viewer }` (extension), `R{..}` takes every field from local names | none | Lower case is new, upper case is a constructor |
| OCaml | No | Pun `{ viewer }`; `{ r with x = 1 }` is like `..` | none | Lower case new, upper case constructor |
| Nix | `{ }` no; `rec { }` yes | `inherit viewer;` is `viewer = viewer;` from outside | none | (no patterns) |
| Jsonnet | Only through `self.x` | Bare names are always outer locals | `self` (the final object, after `+`), `super` (the left of `+`), `$` (the outermost object) | (no patterns) |
| CUE | Yes, like here (a reference finds the nearest field, the one being written included) | An alias or `let` (renaming, as the book does) | none | (no patterns) |
| Dhall | No (records are plain data) | `x@1` means the `x` that the nearest `x` hides | none | (no patterns) |
| Elixir | (maps are data) | | | Always new; `^x` "pins" to the existing `x` |
| Scala | | | `this` | Lower case new; upper case or `` `x` `` tests |
| C | | | | (`#include` pastes text, so every name is shared and clashes) |

Short examples of the ones that matter most:

```rust
// Rust: field init shorthand. The right side is the local, never a sibling field.
let viewer = profile;
let c = Comment { viewer, author, words };      // = Comment { viewer: viewer, … }
```

```nix
# Nix: plain braces do not see their own names; `rec` makes them see each other.
let viewer = profile; in
{ inherit viewer; author = a; }                  # viewer = viewer (the outer one)
rec { w = 3; h = 4; area = w * h; }              # works only because of `rec`
```

```jsonnet
// Jsonnet: own fields only through `self`, which means the final combined object.
local Room = { w: 3, h: 4, area: self.w * self.h };
Room + { w: 10 }        // area is 40: `self` is the object after `+`
```

```cue
// CUE: the closest model to this language. Fields see siblings, like here.
#Room: { w: int, h: int, area: w * h }
// To pass an outer value of the same name, CUE users write an alias:
X=viewer: _
child: #Comment & { viewer: X }
```

```dhall
-- Dhall: a shadowed name is reached by counting.
\(x : Natural) -> \(x : Natural) -> x@1     -- the outer x
```

```elixir
# Elixir: a bare name in a pattern always makes a new name; ^ means "the existing one".
x = 5
case v do
  ^x -> "five"          # a test against x
  y  -> "other"         # a new name
end
```

```python
# Python's match: a bare name always captures; a test needs a dotted name.
match v:
    case Color.RED: ...   # a test
    case n: ...           # always a new name, never a test
```

How these fit this language:

- **Rust, Haskell, OCaml, JavaScript** have struct literals that are only data: fields never
  see each other, and computed values live in methods. Their shorthand `{ viewer }` fits
  directly, and Rust programmers expect it.
- **Nix and Jsonnet** show the other choice: braces do not see their own fields unless you
  ask (`rec`, `self.`). This language is built on the opposite default (computed fields are
  the core idea), so copying them means changing almost every struct.
- **CUE** has the same default as this language, and has the same problem. Its answer is
  renaming, which is where the book is now.
- **Dhall's `x@1` and Elixir's `^x`** are precedents for a small marker that means "not the
  nearest one, the one it hides".
- **Jsonnet's `self`** shows what reaching fields from the other side of `+` (their `&`)
  costs: late binding, so a field added to the base object can change what a name means in
  the derived one. JavaScript's `with` shows the same hazard at its worst.

## 1.6 The core choice: what do braces see by default?

Everything in B1 to B5 comes down to one choice. There are three coherent answers.

### F1. Braces see their own fields (as now). Add a marker for the next one out.

The rule stays: the nearest name of that spelling wins. Add:

- `^name`: **the `name` that the nearest `name` hides.** Look outwards as usual, skip the
  first `name` found, and take the second. (`^^name` skips two. You will almost never need
  it.)
- `{ name }` in braces: short for saying the field `name` and the name `name` around the
  braces are one value. In braces that give fields, that is `name: ^name`.

Why "the one the nearest hides", and not "step out of the innermost braces"? Look at
`counter`:

```
counter: { count: Int64, …,
    next: { count: (wrap & { n: ^count + clicks.len * step, into: Int64 }).value } };
```

`^count` is written inside `wrap`'s braces, which are inside `next`'s braces. "Step out of the
innermost braces" would land in `next`'s braces, whose `count` is the field being defined:
the same mistake again. "The one the nearest hides" skips `next.count` (the nearest) and finds
`counter.count`. This is what you mean whenever you reach for `^`. Dhall's `x@1` is defined
the same way.

Consequences:

- Every example in the book keeps its meaning. Nothing that builds today changes.
- Q37: `comment & { show_user, author: a, words: w }`. No `viewer`.
- `next`: `next: { count: (wrap & { n: ^count + clicks.len * step, into: Int64 }).value }`.
  No `total`.
- `html.graph`: `el` can name its inputs `kind` and `attrs` and write
  `Open & { kind, attrs }`.
- The library loses its helper fields (rewritten in 1.11).
- Q19 and fields from `&`: not changed by F1 itself. Answered by `name: _` (section 1.7).
- A mistake like `{ show_user: show_user }` is still possible. The compiler can say so: a
  field whose statement is only its own name narrows nothing, so it can be refused with "for
  the `show_user` outside these braces, write `{ show_user }` or `show_user: ^show_user`".
- Cost: a parser change and a small change to name lookup.
- Special cases: none. `^` is defined by the same lookup as every other name.

### F2. Braces do not see their own fields by default (your "define first, then a second pass").

Here plain braces are data. Their right-hand sides are looked up outside them, as in Rust,
Nix and Haskell. Derived values go in a second part that sees the fields. One spelling of
your idea, using `where` (already a reserved word):

```
Room: { w: Int32, h: Int32 } where { area: w * h };
```

- Plain braces `{ … }`: each field's right side is looked up **outside** the braces.
- `where { … }` after a struct: its statements see every field of the value they are
  attached to, including those that come from the other side of `&`.

What it fixes, with no marker at all:

```
comment_list: { show_user: UserProfile, items: [[Str, Str] for _ in Finite] } where {
    each: [(comment & { show_user: show_user, author: a, words: w }).html for [a, w] in items],
    html: …,
};
counter: { clicks: [Int32 for _ in Finite], step: Int32, count: Int64 } where {
    next: { count: (wrap & { n: count + clicks.len * step, into: Int64 }).value },
    big:  next.count > 5,
};
Rectangle: Shape & { width: Int32, height: Int32 } where {   // sees number_type from Shape
    width: number_type, height: number_type,
    area: width * height, perimeter: width * 2 + height * 2,
};
```

In `comment & { show_user: show_user }` the giving braces are data, so `show_user` is looked
up outside them, in `comment_list`'s `where`, which sees `comment_list`'s fields. Q37, `next`,
`html.graph`, the helper fields and Q19 are all fixed.

What it costs:

- **Almost every struct in the book changes.** Every struct with a computed field, a
  condition, or a bound that mentions a sibling (`Window: { from: Int32 & <= to, to: Int32 }`)
  must move those statements into `where`. In the book that is `room`, `Room`, `T`, `Span`,
  `Window`, `Shape`, `Rectangle`, `mirror`, `Circle`, `Square`, `measure`, `sign`, `describe`,
  `half`, `quarter`, `area_of`, `clamp`, `warmer`, `Inc`, `Dbl`, `run`, `trip`, `scale`,
  `counter`, `fact`, every operator field (`add: { left: _, right: _ } where { value: … }`),
  all of section 11, the sensor's `channel` and `monitor`, and all of section 15. It is most
  of the language's examples.
- **The central teaching moves.** "Think of one value; a field's name means what that field
  holds" now applies only inside `where`.
- **A second kind of braces.** Plain braces and `where` braces look names up differently.
  This is not an exception (each kind has one rule), but it is two rules where there was one.
- **Capture inside `where`.** If `where` sees the fields from `&` (which is what fixes Q19),
  then adding a field to `Shape` can change the meaning of a name in `Rectangle`'s `where`.
  For example, `Rectangle`'s `where` uses a top-level `limit`; later someone adds a field
  `limit` to `Shape`; `Rectangle` now silently uses that field instead. This is Jsonnet's
  `self` hazard. A warning when a name could mean both would catch it.
- **The given/computed split becomes something you write.** The book currently says the
  difference is not in the syntax (in `{ a: Int32, b: a }`, `b` is given but narrowed to
  `a`). Under F2, a field mentioned only in `where` is computed. That is arguably clearer,
  and it matches how Rust sees a struct (section 12 already sorts fields into inputs and
  outputs).

Where your idea works: it removes the need for any marker, and it reads like Rust to Rust
programmers. Where it does not: the language's whole style is computed fields beside given
ones, so the default it changes is the one used most. Giving with same-named fields (Q37) is
much rarer than computed fields. Paying for the rare case on every struct is a bad trade.

A smaller version of your idea already exists: **pieces**. "Define the shape, then add
derived values in another piece that sees the fields" is

```
Rectangle: Shape & { number_type: _, width: number_type, height: number_type };
Rectangle: { area: width * height, perimeter: width * 2 + height * 2 };
```

and it works under F1 and R3, with no new syntax.

### F3. Stretch "one value at a time": braces see every field the value has.

In `Shape & { width: number_type }`, the value described has `number_type`, because it is a
`Shape`. So let the braces see it. That fixes Q19 and Q4 with no marker. But:

- **It does nothing for Q37.** It makes it worse. In `comment & { show_user: show_user }`
  the braces would see all of `comment`'s fields, and `show_user` is still the field itself.
- **Every giving becomes open to capture.** Today `(join & { parts: tail, by: "," })` with
  your own `tail` works. Under F3, `join` has a helper field `tail`, so `tail` would mean
  `join`'s own `tail`, silently. Every use of a library struct would depend on the names of
  its internal fields. This is JavaScript's `with`, which strict mode removed for this
  reason.
- Turning the capture into an error ("`tail` is both a field of `join` and a name outside")
  makes it safe. But then a library cannot add a field without breaking programs that use
  the same spelling anywhere they give fields to it.

F3 is rejected.

### Comparison

| | F1 (`^`, `{ x }`) | F2 (`where`) | F3 (see all) |
| --- | --- | --- | --- |
| Q37 passing down | `{ show_user }` | works as written | worse |
| `next` | `^count` | works as written | no change |
| helper fields (Q33) | gone | gone | no change |
| Q19 / Q4 (fields from `&`) | `number_type: _` | works | works |
| Book examples that change | only the workarounds | most structs | none, but meanings shift |
| Names captured silently | no | inside `where`, from `&` | in every giving |
| New syntax | `^`, `{ x }` | `where`, a second kind of braces | none |
| Build cost | small | large | medium |

## 1.7 Fields from the other side of `&`: say them

Under F1, the braces of `S & { … }` see what they write. To use a field that `S` brings, write
it in the braces with the set of everything, `_`:

```
Rectangle: Shape & {
    number_type: _,                         // the number_type of this value
    width:       number_type,
    height:      number_type,
    area:        width * height,
    perimeter:   width * 2 + height * 2,
};
```

`number_type: _` says nothing new: the value already has `number_type` from `Shape`, and `_`
narrows nothing. What it does is make `number_type` one of the names of these braces, so
`width: number_type` means this value's `number_type`. This is how CUE programs do it. It
needs no new rule, and it works today (B5, `R3`).

Why not `Shape.number_type` (your Q19 spelling)? A path to a named set means that set's
field, as a set (R4). That is how `Room.area` reads in section 3, and outside these braces
there is nothing else it could mean. To make it mean "this value's field" only inside
`Shape & { … }` braces, the same text would mean two things depending on where it is. That is
the kind of special case you asked me to avoid. Part 2, Q19 has the details.

Why not let the braces see `Shape`'s fields by themselves? That is F3, and its capture
problem (1.6).

## 1.8 The value as a whole ("self")

**What a `self` would mean, as a set.** Let `self` be the value the nearest braces describe.
Then `{ b: self.k }` is "every struct whose `b` equals its own `k`". As a set, that is exactly
`{ k: _, b: k }`. So `self.k` is the same as `k: _` plus `k`, and adds nothing new for fields.
Alone, `self` would be the whole value. A field holding it (`{ me: self }`) would hold a struct
that contains itself, without end.

**Where it would be used:**

- **Operators.** The book's `left` is not really a name for "self". `a + b` asks `a.add`
  and `b.add`, and gives both of them `{ left: a, right: b }`. When `b.add` answers, `left`
  is the other value. A `self` would need a flag saying which side it is on. The book's design
  is simpler; keep it.
- **Writing `repr` from my own fields.** Every struct has a `fields` field. Saying it in the
  braces makes it a name there: `{ fields: _, names: [k for [k, _] in fields] }`. The library's
  `Struct` already does this (`Struct: { fields: Finite, keys: … }`). The book should say that
  mentioning a reserved field this way (narrowing it, never giving it a value) is allowed.
- **Fields of numbers** (`abs`): a number has no braces, so a `self` would not help. It stays
  provided (Q33).

Recommendation: **no `self`.** Reflection is `fields`, and a struct reaches its own fields
by name. If a real example ever needs the whole value, `self` can be added later with the
meaning above. Nothing in this design blocks it.

## 1.9 Files: give each file its own scope

Today `include` pastes text (R6). That is C's `#include`, with C's problem: every name of
every file is in one pile (B8, B9). Rust, Python and Haskell all solve it the same way: **a
file is a module, and its names are looked up where they are written.**

Proposed rule: *a file is a scope that sits inside the language's and the library's scopes,
wherever it is included. Its names are looked for in itself, in the files it includes, and in
the library, never in the file that includes it.* This is lexical scoping (names are looked
for where they are written) applied to files. The library already works this way.

- `include "file";` makes the file's names usable in the including file, as if written
  there (Rust's `use file::*`, Python's `from file import *`). If the including file says
  something about the same name, that is a **new** name, which hides the included one in the
  including file only (Rust's rule for glob imports). In B9, `limit` is 20 in the program and
  10 in the library, and `(ok & { v: 15 }).fine` is `false`.
- `include "file" as geo;` is unchanged for the including file (`geo.area`). The included
  file no longer sees the including file's names.
- Consequence: **a program can no longer add a piece to an included definition.** For
  example, it cannot give a library struct a new operator by writing `Quantity: { mul: … }`.
  That statement would make a new `Quantity`. Rust has the same limit: you cannot add fields
  to another crate's struct. No example in the repository does this today (the sensor keeps
  its own copy of the units library). To extend, make a new name: `MyQuantity: Quantity &
  { … }`.
- Rust side: two Rust items cannot share a name. When a program hides an included name, the
  included file's items need a Rust module of their own. This is the main risk (1.12).

## 1.10 Patterns: keep Rust's rule and fill its two holes

Rust's rule (Q20) stays. A bare name in a `match` arm or between `for` and `in` is a test when
it names something at the top level, and otherwise a new name. Two holes are left:

1. **A library's pattern names are captured by the including program (Q38).** The file
   scopes of 1.9 fix this completely. The library's `n` is looked up in the library file, and
   the program's `n: 5` is not there.
2. **There is no way to test against a field or an outer pattern name (Q40), and no way to
   test membership in a set a field holds.** `a is == b` compares with `eq`. But if a field
   `number_type` holds a set, `x is number_type` makes a new name, and today there is no way
   to say "x is in the set this field holds".

   Fix: **`^name` in a pattern means the set `name` already is, and never makes a name.**
   This is the same `^` as in braces. In a pattern, the nearest `name` is the new name the
   pattern would make. `^` skips it and takes the one around it. So `a is ^b` tests against
   the field `b`, and `x is ^number_type` tests membership in the set the field holds.
   (Elixir uses `^` for the same purpose.)

Plus one check that costs nothing to the language: **a new pattern name that hides another
name of the same spelling, and is never used, is refused**, with the message "`b` here makes
a new name, which fits anything; to test against the `b` around it, write `^b`". That catches
Q40's `w: a is b` and a misspelt catch-all. Rust does something similar: it warns about
unused names and arms that can never be reached.

The remaining hazard is inside one file: adding a top-level `n: 5` to your own program turns
`n =>` arms in the same file into tests. Rust has this too, and keeps it rare with naming
conventions (`MAX` for constants, `n` for bindings) and warnings. A lint could warn when a
bare pattern name becomes a test against a top-level name that is one known value and not a
tag (`n: 5`, `limit: 80.float`), and suggest `^n` to say it is meant. I list this as optional.
The stronger fix, Haskell's "capitals are tests, lower case is new", would turn spelling into
a rule. That is against the book's "a type and a value are the same kind of thing", so I do
not recommend it.

## 1.11 The recommended design, as book text

Replace "Where a name is looked for" in section 3 with:

> A **scope** is a place where names are made: a file, the braces of a struct, a `match`
> arm, and a `for`. A name is looked for in the scope it is written in, then in the one
> around that, and so on outwards, and the first name of that spelling is the one meant.
> A file's scope sits inside the library's, wherever the file is included: its names are
> looked for in itself and in the files it includes, never in the file that includes it.
>
> - Inside braces, a name finds the nearest field of that spelling, the one being written
>   included: in `{ n: n - 1 }` the two `n`s are the same field.
> - `^name` is the second name of that spelling outwards: the one the nearest hides.
>   `{ n: ^n - 1 }` is one less than the `n` outside the braces. In a pattern, `^name` is the
>   set `name` already is, and makes no name.
> - `{ name }` says the field `name` and the name `name` around the braces are one value:
>   `comment & { show_user }` gives `comment` the `show_user` of the struct it is written in,
>   and `{ x }: point` names `point.x` as `x`.
> - The names of a definition's braces are the fields written in any of its pieces and those
>   `..` copies in. A field that only the other side of `&` brings is not one of them. To use
>   it, say it: `number_type: _` narrows nothing and makes the name usable.
> - To name one field of another struct, use a path: `Room.area` is the set of every room's
>   area.

In "Copying", add:

> `..` copies every statement of the braces, conditions included. In a copied statement,
> the names of the copied struct's fields mean the fields of the new struct; any other name
> means what it meant where it was written.

In "Saying it in pieces", add (Q4):

> A piece narrows what the other pieces say, as `&` does. A field written in one piece does
> not replace a field another piece copied with `..`: `B: { ..A }; B: { x: 2 };` with `A`'s
> `x` being 1 makes `B.x` `never`.

In section 4's paragraph on Rust's rule, replace the last two sentences with:

> To test a piece and name it too, write the set after `&`: `s & Str`. To test against a name
> that is not top-level, such as a field or a name an outer pattern made, write `^limit`. A
> new name that hides another name and is never used is refused, since it would fit
> anything.

In section 9, keep `left` and `right` as they are. In section 10, add that reserved fields
may be mentioned to be used (`fields: _`), never given a value.

### Every affected example, rewritten

Section 12, `counter` (no `total`):

```
counter: {
    clicks: [Int32 for _ in Finite],
    step:   Int32,
    count:  Int64,
    next:   { count: (wrap & { n: ^count + clicks.len * step, into: Int64 }).value },
    big:    next.count > 5,
};
```

and the sentence "The sum has a name of its own, `total`, because…" becomes "Inside the braces
of `next`, `count` means `next.count`; `^count` is the kept `count` it hides."

Section 15, `comment_list` (no `viewer`):

```
comment_list: { show_user: UserProfile, items: [[Str, Str] for _ in Finite],
    each: [(comment & { show_user, author: a, words: w }).html for [a, w] in items],
    html: (format & { text: "<ul class=\"comments\">{}</ul>",
                      with: [(join & { parts: each, by: "" }).text] }).value };
```

and the paragraph "`comment_list` passes the component on under another name…" becomes
"`{ show_user }` gives `comment` the `show_user` of `comment_list` (section 3)."

Section 15 and `html.graph`, `el` (its fields can have their natural names):

```
el: {
    kind: Str, attrs: [Attr for _ in Finite], children: [[_ for _ in Finite] for _ in Finite],
    opening: Open & { kind, attrs },
    closing: Close & { kind },
    nodes: [n for part in [[opening], [m for child in children, m in child], [closing]], n in part],
};
```

(the book's uses become `el & { kind: "li", attrs: [], children: [a, b] }`). `graph_number`
becomes `{ name: Str, n: Int, attr: { name, value: (format & { text: "{}", with: [n] }).value } }`.
`graph_rows` takes `steps` again, given as `graph_rows & { steps }`. The `el_`, `gv_` prefixes
on pattern names go away, because of the file scopes.

Section 3, `Rectangle` (the `..Shape` form still works; this is the form for "use, don't
copy"):

```
Rectangle: Shape & {
    number_type: _,
    width:       number_type,
    height:      number_type,
    area:        width * height,
    perimeter:   width * 2 + height * 2,
};
```

Section 11, `mul` and `div`: the offset condition moves into the arm's pattern (Q5):

```
mul: { left: _, right: _, value: match [left, right] {
    [a & Quantity & { unit: { offset: 0 } }, b & Quantity & { unit: { offset: 0 } }] => Quantity & {
        unit:   { dims: …, scale: a.unit.scale * b.unit.scale, offset: 0, short_name: … },
        amount: a.amount * b.amount,
    },
    [a & Quantity, n & Numeric]  => Quantity & { ..a, amount: a.amount * n },
    [n & Numeric,  a & Quantity] => a * n,
    _                            => NotMine,
} },
```

The library (`library.graph`), with no helper fields:

```
join: { parts: [Str for _ in Finite], by: Str, text: match parts {
    []             => "",
    [only]         => only,
    [p, q, ..more] => (format & { text: "{}{}{}",
                         with: [p, by, (join & { parts: [q, ..more], by }).text] }).value,
} };

split_from: { cs: _, bs: _, at: Nat, start: Nat,
    piece: (join & { parts: cs[start..at], by: "" }).text,
    last:  (join & { parts: cs[start..], by: "" }).text,
    parts: match at + bs.len > cs.len {
        true  => [last],
        false => match cs[at..at + bs.len] == bs {
            true  => [piece, ..(split_from & { cs, bs, at: ^at + bs.len, start: ^at + bs.len }).parts],
            false => (split_from & { cs, bs, at: ^at + 1, start }).parts,
        },
    },
};

replace: { text: Str, this: Str, with: Str,
    text_after: (join & { parts: (split & { text, by: this }).parts, by: with }).text };

same: { a: _, b: _, value: match [a, b] {
    …
    [_ & List, _ & List] => … (same & { a: ^a.first, b: ^b.first }).value
                             and (same & { a: ^a.rest, b: ^b.rest }).value …
} };
```

(`^a.first` is `(^a).first`: `^` belongs to the name.) Eleven helper fields go.

Q40's example: `{ a: Int8, b: Int32, w: a is ^b }`.

## 1.12 What it takes to build

- **`^name` and `{ name }`.** In the parser: `^` followed by a name (the program is read
  from Rust tokens, and `^` is a Rust token), kept as a count of how many to skip; `{ x }` as
  a field item with no `:`. In lookup (`eval.rs`, `lookup`): skip the first N names found.
  In `matching.rs` (`is_top_level_name`): a `^` name is always a test. Also in what is left
  (section 13): when a residual is written out, a name that is hidden must be written with
  `^` or renamed. Roughly 150 to 300 lines with tests. Low risk.
- **`name: _` to use a field from `&`.** Already works. Book text only.
- **Diagnostics.** `x: x` alone in braces: a hint pointing to `{ x }`. A pattern name that
  hides another and is unused: an error. Small.
- **Copying conditions (Q5).** `..` must carry each copied statement with the scope it was
  written in, sorting its names into "a field of the copied struct" (looked up in the new
  braces) and "anything else" (kept). The compiler already does this for computed fields,
  so this extends it to statements with no field name. Medium. The units rewrite is
  independent, and works today (Q5 below).
- **File scopes (Q38).** `include.rs` currently splices statements into one program. It must
  keep a top-level scope per file (`by_name` per file, a file id on each statement, a lookup
  frame per file, as the library already has). The Rust side needs a module per included
  file, or name mangling, when the including program hides an included name. Medium: several
  hundred lines. The main risk is the Rust items and go-to-definition.
- **Rewrites.** `library.graph` (helper fields), `html.graph` (renames and prefixes), the
  reactive page, the book's `counter`, the units case study. Each is small; the library
  tests check them.

---

# Part 2. The questions one by one

## Q37. Passing a field down under the same name

### 1. In one sentence

Decide how a struct gives a value it holds to another struct whose field has the same
name, when inside the braces that name means the field being written.

### 2. Background, from zero

A struct is written in braces: `{ w: 3, h: 4, area: w * h }`. Inside braces, a name means a
field of the struct, if there is one with that spelling; otherwise the name is looked for
outside. A field can mention itself: `{ n: n - 1 }` says `n` is one less than itself, which
nothing is, so the struct is empty (`never`).

You use a struct by **giving** it fields with `&`: `Room & { w: 3, h: 4 }` is the room whose
`w` is 3 and `h` is 4. Its `area` is then 12. The braces after `&` are a struct of their own,
so the rule above holds in them.

The case study in section 15 passes a component down a web page. `comment_list` holds a
component `show_user` and gives it to each `comment`, which also names its field `show_user`.

### 3. The problem

```
comment_list: { show_user: UserProfile, items: …,
    each: [(comment & { show_user: show_user, author: a, words: w }).html for [a, w] in items] };
```

In `{ show_user: show_user, … }`, the right-hand `show_user` is the nearest field of that
spelling, which is the one being written. So this says "`comment`'s `show_user` is itself",
which says nothing. It does not pass anything. The book works around it by giving the value a
second name, `viewer: show_user`, outside the braces. The same small case, run today:

```
> box: { v: Int32, r: v + 1 };
> outer: { v: Int32, out: (box & { v: v }).r };
> (outer & { v: 4 }).out
error E-NEVER: this struct has no value: its field `out` is empty
> outer2: { v: Int32, w: v, out: (box & { v: w }).r };
> (outer2 & { v: 4 }).out
5
```

The same thing forces `total` in section 12's `counter` (`next: { count: count + 1 }` is
`never`: `count` there is `next.count`), three renames in `html.graph`, and eleven helper
fields in the library (`join`'s `sep`, `split_from`'s `whole`, `sep`, `cut`, `on`, `begin`,
and others).

You said this shows "a big pattern where we need some way to refer to other members of the
struct more explicitly", and asked whether we should "first define, then in a second pass,
add the derived values". Both are examined below.

### 4. What other languages do

- **Rust**: struct literal fields never see each other, so `Comment { viewer: viewer }` means
  the local `viewer`. Its shorthand `Comment { viewer }` means the same. Computed values live
  in `impl` methods, which use `self.`.
- **JavaScript, OCaml, Haskell** (with an extension): the same shorthand, `{ viewer }`.
  Haskell's `R{..}` builds a record from every local name that has a field's name.
- **Nix**: `{ }` does not see its own names; `rec { }` does. `inherit viewer;` is `viewer =
  viewer;` with the right side from outside. Nix needs both because it has both kinds of
  braces.
- **Jsonnet**: fields see each other only as `self.x`; a bare name is always outside.
- **CUE** (closest to this language: open structs, `&`, fields see each other): it has
  exactly this problem, and its answer is an alias, which is renaming.
- **Dhall**: `x@1` means "the `x` that the nearest `x` hides".

What fits: the shorthand fits directly, and Rust programmers will expect it. Nix and Jsonnet
flip the default, which here would change nearly every struct (option B). Dhall's `x@1` is
the model for a general marker.

### 5. Options

**A. A marker for "the next one out", plus the shorthand.** `^name` is the `name` that the
nearest `name` hides. `{ name }` says the field `name` and the name `name` around the braces
are one value (in giving braces, `name: ^name`).

```
each: [(comment & { show_user, author: a, words: w }).html for [a, w] in items]
next: { count: (wrap & { n: ^count + clicks.len * step, into: Int64 }).value }
```

- No example changes meaning. The workarounds (`viewer`, `total`, helper fields, renames)
  can be removed.
- Why "the one the nearest hides" and not "step out of one pair of braces": in `counter`,
  `^count` sits inside `wrap`'s braces inside `next`'s braces. Stepping out of one pair of
  braces lands on `next.count`, the same mistake again. Skipping the nearest `count` lands on
  `counter.count`.
- No special case: `^` uses the ordinary lookup and takes the second match.
- `{ show_user: show_user }` stays possible as a mistake. The compiler can refuse a field
  whose statement is only its own name, and suggest the shorthand.

**B. Your two-pass idea: plain braces are data, derived values come in a second part.**
`Room: { w: Int32, h: Int32 } where { area: w * h };`. Plain braces look names up outside
them, so `comment & { show_user: show_user }` passes the value with no marker. `where` sees
the struct's fields.

- Fixes Q37, `next`, the renames and the helpers with no new marker. With `where` seeing
  fields that come from `&`, it also fixes Q19.
- Every struct with a computed field, a condition, or a bound that mentions a sibling must
  be rewritten: most of the book (Part 1, F2, lists them).
- The book's central teaching, "a field's name means what that field holds", then holds
  only inside `where`.
- If `where` sees fields from `&`, a field added to a base struct can silently capture a
  name used in a derived struct's `where`.
- It works, and it reads like Rust. But it makes the common case (computed fields) heavier
  to help the rare case (passing a same-named value down).

**C. A field never sees itself.** Then `{ show_user: show_user }` would mean the outer one.
But `{ n: n - 1 }` would change meaning, and so would a list field that reads itself by
position (`html.graph`'s `rows: [… rows[r] + 1 …]`, a field that must see itself). And it is
an exception to "the nearest name wins". Rejected.

**D. Keep renaming.** The cost stays: visible helper fields, unnatural names, and a trap
that every newcomer will fall into.

### 6. Recommendation

**A.** It is the smallest change, keeps every example's meaning, and uses the same lookup
rule as everything else. The shorthand is what Rust users will try first. Your two-pass idea
is already available in a small form: a second piece of a definition sees the first piece's
fields, so "define the shape, then add derived values" can be written as two pieces today.

Book text (section 3, "Where a name is looked for"):

> `^name` is the second name of that spelling outwards: the one the nearest hides.
> `{ n: ^n - 1 }` is one less than the `n` outside the braces. `{ name }` says the field
> `name` and the name `name` around the braces are one value: `comment & { show_user }` gives
> `comment` the `show_user` of the struct it is written in.

On the related point in Q37 (a field holding a component still waiting for a field has no
Rust form, so it is not an output): this is not a scoping question. It belongs with the Rust
side (section 12). Section 12 should say "every computed field that has a Rust form is an
output".

### 7. What it would take to build

The parser reads `^` and counts it; it reads `{ x }` as a field with no `:`. Lookup skips the
first N matches. Writing residuals (section 13) must print `^` or rename where a name is
hidden. One new diagnostic for `x: x`. Then the workarounds can be removed from
`library.graph`, `html.graph`, the reactive page and the book. About 150 to 300 lines plus
tests. Low risk.

---

## Q19. `Shape.number_type` instead of `..Shape`

### 1. In one sentence

Decide how the braces of `Shape & { … }` refer to a field of the value that only `Shape`
brings, such as `number_type`.

### 2. Background, from zero

`A & B` is what is in both sets. For structs, the result has the fields of both sides:

```
S:  { k: Int32, a: k };
R:  S & { b: Int32 };        // every S that also has an Int32 b
```

Inside braces, a name means a field written in those braces, or else a name outside them.
The braces `{ b: … }` on the right of `&` are their own scope: they do not see `S`'s `k`.
Section 3 says: "The two sides of `&` do not see each other's fields."

`..S` inside braces copies `S`'s field statements in, so then `k` is a field of those
braces. A path, `S.k`, names the field `k` of the set `S`: the set of every `k` an `S` could
have.

Section 3's example: `Shape` is anything whose `area` and `perimeter` are the same kind of
number, kept in a field `number_type` that holds a set (`Rational`, `Float32` or `Float64`).
`Rectangle` wants `width` and `height` of that same kind.

```
Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };
Rectangle: Shape & {
    ..Shape,
    width:  number_type,
    height: number_type,
    area: width * height, perimeter: width * 2 + height * 2,
};
```

### 3. The problem

You preferred `width: Shape.number_type`. But by the path rule, `Shape.number_type` is "any
number kind", chosen separately at each place it is written. `width` and `height` would not
be tied to each other, or to this rectangle's `number_type`. Fields that hold sets are not
built yet (Q1), so here is the same thing with a plain field:

```
> S: { k: Int32, a: k };
> R4: S & { b: S.k };
> r5: R4 & { k: 3 };
> r5.b
r5.b                     // not known: b is some Int32, not this value's k
> R2: S & { b: k };
error E-NAME: nothing called `k` is here
```

And the form that works today, mentioning the field in the braces:

```
> R3: S & { k: _, b: k };
> r3: R3 & { k: 3 };
> r3.b
3
```

You noted this is "the same question as all the other scoping issues … referring to itself
somehow or values in other sets". It is one of the four kinds of reference: a field of this
value that comes from elsewhere. Part 1 treats all four together.

### 4. What other languages do

- **CUE** (open structs and `&`, like this language): in `#Rect: #Shape & { … }`, the braces
  see only their own fields and the names outside. To use `#Shape`'s field, you write the
  field again in the braces, and unification merges the two. This is the `k: _` form above.
- **Jsonnet**: `Shape + { width: self.number_type }`. `self` is the final combined object, so
  it sees the left side's fields. The cost: a field added to the base changes what `self.x`
  reaches, and bare names never mean fields.
- **Rust**: no struct inheritance. A trait's associated type is reached as `Self::NumberType`
  inside the `impl`, and `Shape::NumberType` alone is ambiguous until a type is chosen. That
  is the path-versus-this-value split.
- **Python**: in a subclass, `self.number_type` is late-bound; `Shape.number_type` is the
  class attribute, the same for all. Python keeps the two separate, as the book does.

### 5. Options

**A. Say the field in the braces: `number_type: _`.** No new rule; works today.

```
Rectangle: Shape & { number_type: _, width: number_type, height: number_type,
                     area: width * height, perimeter: width * 2 + height * 2 };
```

- `_` narrows nothing. The line only makes `number_type` a name of these braces.
- Explicit: a reader sees, in the braces, every name they use.
- `..Shape` keeps working for "copy, then replace".

**B. Paths mean "this value's field" inside `S & { … }` braces.** `Shape.number_type` inside
`Shape & { … }` is this value's field; elsewhere it is the whole set.

- The same text means two things depending on where it is written: a special case.
- Open points: `(Shape & Named) & { … }`, `Shape` reached through another name, `Shape`
  combined twice.
- Outside such braces it cannot change, or `Room.area` (section 3) breaks.

**C. Braces see every field of the value** (the other side of `&` included).

- Fixes this with no marker. But in every giving (`join & { parts: tail }`), the braces would
  see the given struct's internal fields, and your own `tail` would silently mean `join`'s
  helper. This is JavaScript's `with` problem.

**D. A `self` name**: `width: self.number_type`. As a set, `{ width: self.number_type }` is
the same as `{ number_type: _, width: number_type }`. It adds a word for what A already says.

### 6. Recommendation

**A.** Keep `Shape.number_type` meaning the set of every Shape's `number_type`. Write
`number_type: _` to use this value's. Book text (section 3):

> The names of a definition's braces are the fields written in any of its pieces and those
> `..` copies in. A field that only the other side of `&` brings is not one of them. To use
> it, say it: `number_type: _` narrows nothing and makes the name usable. A path names a
> field of a named set: `Shape.number_type` is any kind a Shape may have, not this value's.

Section 3's `Rectangle` can show both forms: `..Shape` when copying, `number_type: _` when
only using.

### 7. What it would take to build

Nothing in the compiler; it already works. Book text and the `Rectangle` example. (Fields
that hold sets are a separate, unbuilt question, Q1.)

---

## Q4. Pieces of a definition, and `..` copying

### 1. In one sentence

Decide whether a piece of a definition replaces a field another piece copied with `..`, and
whether a piece sees fields that only come through `&`.

### 2. Background, from zero

Several statements about one name, in one scope, are **pieces** of one definition. They all
hold, so together they are `&`:

```
a: Int32;
a: 3;          // a is Int32 & 3, so 3
```

For structs, the book says the pieces also share a scope: a name in one piece's braces can be
a field written in another piece.

`..name` inside braces copies the field statements of `name` there. A field written in the
same braces replaces the copied one: `{ ..origin, y: 5 }` has `y` 5 even if `origin`'s `y`
is 0. "Anything said about the field elsewhere, in another piece … or on the other side of
`&`, narrows it as usual."

### 3. The problem

```
A: { x: 1 };
B: { ..A };
B: { x: 2 };
```

If the pieces are "one braces", the second piece replaces `x` and `B.x` is 2. If they are
`&`, `B.x` is `1 & 2`, which is `never`. Today:

```
> B.x
error E-NEVER: this struct has no value: its field `x` is empty
```

Second part:

```
R: Shape & { w: Int32 };
R: { a: number_type };     // number_type only comes in through `Shape &`
```

Today, with `S: { k: Int32, a: k }`:

```
> R: S & { b: Int32 };
> R: { c: k };
error E-NAME: nothing called `k` is here
```

### 4. What other languages do

- **Rust**: several `impl` blocks for one type share `Self` and its fields. Nothing in one
  block overrides another; two definitions of the same method are an error.
- **CUE**: a field declared twice is unified (narrowed); there is no replacement anywhere.
  That is `&`.
- **Nix**: `//` replaces fields (like `..`), but only between the two sides written there.
- **Jsonnet**: `+` replaces fields of the left object. Replacement is a property of the
  operator, not of where a field is written.

### 5. Options

**First part.**

- **(a) `never`.** Pieces are `&`. `..` replaces only within the braces where it is written,
  which a reader can see at a glance. As built.
- **(b) 2.** Pieces are one braces for replacement too. Then what one piece means depends
  on the others, and pieces are no longer simply `&`. A statement in another piece (perhaps
  far away) silently overrides a copied field.

**Second part.**

- **(i) A piece sees the fields written in any piece, and those copied with `..`; not those
  that only `&` brings.** As built. To use one, a piece says it: `R: { number_type: _, a:
  number_type }`. The line is clear: one definition's own words are shared; another
  definition, combined with `&`, is not.
- **(ii) A piece sees every field the value has, `&` sides included.** This is your
  "define first, then a second pass adds the derived values" in its purest form, and it is
  what F3 in Part 1 does to pieces. A field added to `Shape` then silently changes what a
  name means in `R`'s pieces. Less dangerous than doing it in every giving (pieces are
  definitions you write yourself, in one place), but the same hazard.
- **(iii) Pieces share nothing.** Each piece says every field it uses. Uniform with `&`, but
  splitting a definition (as section 3 and section 9 do) gets wordier.

Why pieces may share a scope while the sides of `&` do not: pieces are statements about the
same name in the same scope, so they are one definition, written by one author in one place.
`X & { … }` combines two different definitions, usually one of them someone else's. Sharing
names across the first is safe. Across the second, it lets names be captured.

### 6. Recommendation

(a) and (i): as built. Book text (section 3, "Saying it in pieces"):

> A piece narrows what the other pieces say, as `&` does: in `B: { ..A }; B: { x: 2 };` the
> second piece does not replace the copied `x`, it narrows it. A name in any piece may be a
> field written in any piece or copied into one with `..`. A field that only `&` brings is
> used by saying it: `number_type: _`.

### 7. What it would take to build

Nothing: both readings are built. Book text only.

---

## Q5. Does `..` copy conditions? And what is a condition?

### 1. In one sentence

Decide what `lo <= hi: true` means in the language's own terms, and whether `..` copies it.

### 2. Background, from zero

`name: pattern` narrows: it says the thing on the left lies in the set on the right. `a: 3`
narrows `a` to 3. It does not "bind" in the sense of storing 3 into `a`. If `a` is narrowed
twice (`a: Int8; a: 3`), both hold.

The left of `:` is a **pattern** too (section 4, "Taking apart"). A pattern on the left is
shaped like the value it takes apart, and each name in it is narrowed in the scope around:

```
pair:          [10, 20];
[one, two]:    pair;        // narrows one to 10 and two to 20
limit:         10;
[limit, x]:    pair;        // also narrows limit: it must be 10, the first member of pair
```

A pattern may also be an expression worked out from names (the table in section 2 lists
`a + 1`, `w * h` as patterns). Put such an expression on the left and you get a
**condition**:

```
Span: { lo: Int32, hi: Int32, lo <= hi: true };
```

`lo <= hi: true` says: the value worked out by `lo <= hi` lies in the set `true`. Like
`[limit, x]: pair`, it narrows the names it mentions, here `lo` and `hi`, and jointly: only
pairs where `lo <= hi` are left. `Span & { lo: 9, hi: 2 }` is `never`.

`..name` copies the statements in `name`'s braces. A field written in the same braces
replaces the copied field of that name.

### 3. The problem

You asked: "why can we name conditions like this … the thing on the left of `:` is a name
binding, why are we binding a condition to a name." The answer: nothing is named. The left is
a pattern, and a pattern narrows the names in it. A plain name is the simplest pattern, and
a condition is a pattern whose names are all already there. `lo <= hi: true` is the same kind
of statement as `[limit, x]: pair`.

The open part is copying. A condition has no field name on its left, so "a field written in
the same braces replaces the copied one" never applies to it. Is it copied?

```
Span: { lo: Int32, hi: Int32, lo <= hi: true };
t:    { ..Span, lo: 9, hi: 2 };       // an ordinary struct, or never?
```

Today it is refused:

```
error E-UNSUPPORTED: copying a struct that has conditions is on hold (OPEN_QUESTIONS 5)
```

This blocks the units case study. A product of quantities is built with a condition about the
arm's names `a` and `b` (`a.unit.offset == 0 and b.unit.offset == 0: true`). Adding it to
something copies it with `..a`:

```
> speed: trip / time;
> (speed + speed).amount
error E-UNSUPPORTED: copying a struct that has conditions is on hold (OPEN_QUESTIONS 5)
```

There is also a question of what the names in a copied statement mean. In `area: w * h`,
copied into new braces, `w` and `h` must mean the new struct's fields (that is how `{
..kitchen, w: 5 }` gets area 20). But the units condition mentions `a` and `b`, which are not
fields at all. They are names an arm made where the struct was written.

Your suggestion, "pattern match on the resulting struct and state things about it", is the
other way to write this: put the condition on the values where they are taken apart. I tried
it on a copy of the units library, moving the condition into `mul`'s and `div`'s arms:

```
[a & Quantity & { unit: { offset: 0 } }, b & Quantity & { unit: { offset: 0 } }] => Quantity & {
    unit: { … }, amount: a.amount * b.amount,
},
```

```
> speed: trip / time;
> speed.amount
50
> (speed + speed).amount
100
> (speed + speed).unit.short_name
"km/h"
> (DegreesC & { amount: 20 }) * trip
never
```

Everything the book promises still holds (the temperature product is `never`), and the
limitation in section 14 is gone.

### 4. What other languages do

- **CUE**: constraints are fields or bounds on fields (`lo: <= hi`). There is no separate
  condition statement. Embedding a definition copies all its constraints.
- **Rust**: a struct has no invariant in its type. An invariant is kept by a constructor
  that checks (`fn new(lo, hi) -> Option<Span>`), and struct update syntax (`Span { lo: 9,
  ..s }`) bypasses it. So Rust's equivalent of `..` does not copy the check.
- **Python dataclasses**: `__post_init__` checks; `dataclasses.replace` re-runs it. Python's
  equivalent of `..` does copy the check.
- **Dependent and refinement types (Lean, Liquid Haskell)**: `{ s : Span // s.lo ≤ s.hi }`, a
  set with a condition on the whole value. This is the "state things about the resulting
  struct" reading.
- **Jsonnet**: `assert` inside an object is inherited by `+` and checked against the final
  object. So Jsonnet copies conditions, and they see the new fields.

### 5. Options

**On what a condition is:**

- **(i) Keep `expr: pattern` and explain it as a pattern on the left** (this section's
  background). No change to the language. The book should say it in those words: "The left
  of `:` is a pattern; a condition is a pattern whose names are already there, and it narrows
  them jointly."
- **(ii) Remove it; write conditions as bounds on fields.** `Span: { lo: Int32 & <= hi, hi:
  Int32 }` (the book already allows this). Most conditions can be put this way, and
  conditions on inputs can go into arm patterns, as in the units rewrite. But some joint
  conditions do not fall on one field naturally (`a * b > 0`), and `for` uses the same form
  (`[x for x in xs, x % 2: 0]`). Removing it costs more than it saves.
- **(iii) Make every condition a named field**: `ordered: (lo <= hi) & true`. Then it is an
  ordinary `name: pattern` statement, and `..` treats it like a field (copied, and
  replaceable by name). It shows up in `fields` and in Rust, and every condition needs a
  name.

**On copying:**

- **(a) `..` copies every statement, conditions included.** In a copied statement, the
  copied struct's own field names mean the new struct's fields, and any other name keeps the
  meaning it had where it was written. `t` above is `never`. The units product's condition
  mentions the arm's `a` and `b`, which keep their meaning, so it stays true in the copy.
  This is Jsonnet's rule.
- **(b) `..` copies fields only.** Conditions are dropped. `t` is a plain struct with `lo` 9
  and `hi` 2. "`..` checks nothing" holds completely, but a default copied from a struct
  with an invariant loses the invariant without anyone noticing.
- **(c) Copy them, and let a condition be replaced**: only possible with (iii), by name.

### 6. Recommendation

(i) and (a). And rewrite the units case study so the offset check is in the arms of `mul`
and `div`. That is clearer (the condition is about the inputs, so it belongs where the inputs
are taken apart), and it removes section 14's limitation even before copying conditions is
built.

Book text, section 3 "Conditions":

> The left of `:` is a pattern (section 4). A condition is a pattern made only of names that
> are already there, and it narrows them together: `lo <= hi: true` leaves only the values
> where `lo` is at most `hi`. Nothing is named.

Section 3, "Copying":

> `..` copies every statement of the braces, conditions included. In a copied statement, the
> names of the copied struct's fields mean the fields of the new struct; any other name
> means what it meant where it was written. `{ ..Span, lo: 9, hi: 2 }` is `never`.

The sentence "`..` checks nothing" should become "`..` does not check that the copy is what
the original was": a replaced field is not checked against the old one, but the copied
statements all hold.

### 7. What it would take to build

The units rewrite: two arms in `units.graph` and the book, and the sentence in section 14
removed; it works today (output above). Copying conditions: `..` must carry each statement
with the scope it was written in, sorting its names into "a field of the copied struct" and
"anything else". The compiler already does this for computed fields, so this extends it to
statements with no field name on the left. Medium; the risk is in residuals (section 13),
which must write a copied condition out with names that still mean the right thing.

---

## Q38. Rust's rule for pattern names across included files

### 1. In one sentence

Decide how to stop a program's top-level names from changing the meaning of patterns inside
a file it includes.

### 2. Background, from zero

In a `match` arm or a `for`, a pattern decides which values fit and may name pieces. The
decided rule (Rust's rule, Q20): a bare name in a pattern that is defined at the top level of
the program (`Str`, `None`, a `tag`, a statement of the file) means that set, so the pattern
is a test. Any other bare name makes a new name that fits anything.

```
tag Odd;
w: match v { Odd => "odd", n => "something else" };   // Odd is a test, n is new
```

`include "file";` adds a file's statements to the program. Today this is done by pasting the
file's text into the program.

### 3. The problem

A library uses `n` as a throw-away name. The program that includes it defines `n: 5`. Now `n`
is a top-level name, so the library's pattern is a test. Run today:

```
// lib3.graph
keep: { xs: [Int for _ in Finite], out: [n for n in xs] };
// main3.graph
include "…/lib3.graph";
n: 5;

> (keep & { xs: [1, 5, 7] }).out
[5]            // without the program's n: 5, the answer is [1, 5, 7]
```

A library `match` with `n => …` as its catch-all stops building:

```
error E-MATCH: the arms of this `match` do not cover everything the value could be
```

Patterns are only one case. Since `include` pastes text, any name the two files share becomes
one definition in two pieces:

```
// lib4.graph: limit: 10;  ok: { v: Int, fine: v < limit };
// main4.graph: include it, then limit: 20;
> limit
never
```

`html.graph` works around it now by prefixing every pattern name (`el_n`, `gv_i`, …).

You asked: "what does Rust or Python do in this situation? Is it a unique issue for us?"

### 4. What other languages do

It is not unique. The pattern ambiguity is old, and every language with patterns picks a way
to tell a test from a new name. What is unusual here is the textual `include`.

- **Rust**: a bare name in a pattern is a test if it names a constant, unit struct or enum
  variant **in scope**. But scope is the module. A library's names live in its own module,
  so a program's `const N: i32 = 5;` cannot reach into the library. Inside one module the
  hazard is real, and Rust keeps it rare with naming conventions (`N` for constants, `n` for
  bindings), warnings for constants with lower-case names, and warnings for arms that can
  never be reached.
- **Python**: each file is a module with its own names. In `match`, a bare name always makes
  a new name, and a test against a constant must be dotted (`case Color.RED:`). Python also
  refuses a bare-name case that is not the last one ("makes remaining patterns
  unreachable").
- **Haskell, OCaml, Elm, Scala**: spelling decides. A capital letter is a constructor (a
  test), lower case is a new name. Scala tests a lower-case name only when written in
  backticks.
- **Elixir**: always a new name; `^x` tests against the existing `x`.
- **C**: `#include` pastes text, and C has exactly the B9 problem (clashing names across
  headers, solved by prefixes, the same as `html.graph`'s workaround).

So the issue arises because `include` is C's `#include`, not because of Rust's rule. Rust's
rule depends on modules to stay safe. This language took the rule but not the modules.

### 5. Options

- **(a) Test only against top-level names of the same file and its includes.** Fixes
  patterns but not B9 (`limit` still clashes). It also makes patterns follow a different
  scope from every other name.
- **(b) Each file is a scope of its own** (modules). A file's names are looked for in itself,
  in the files it includes, and in the library, never in the file that includes it. `include
  "f";` makes `f`'s names usable in the including file, and a statement there about the same
  name makes a new name that hides the included one there. Fixes patterns and B9. It is
  lexical scoping (names are looked for where they are written) applied to files. The library
  already works this way: a library pattern name `more` is not captured by a program's
  `more: [7]` (checked). Cost: a program can no longer add pieces to an included definition
  (no example does), and the Rust side needs a module per file when names are hidden.
- **(c) Keep it; library writers use prefixes.** Every library carries the cost, and a
  clash is silent.
- **(d) Spelling decides** (capitals are tests). Makes spelling part of meaning, against
  "a type and a value are the same kind of thing"; and a library's `Leaf` could still clash
  with a program's `Leaf` under pasting.
- **(e) Bare names always new; tests need a marker** (`^Str`, `^None`). Python's and Elixir's
  choice. Reverses Q20, and makes the common case (testing a type or tag) noisier.

### 6. Recommendation

**(b).** Book text (section 3, and section 12's `include`):

> A file's scope sits inside the library's, wherever the file is included: its names are
> looked for in itself and in the files it includes, never in the file that includes it.
> `include "file";` makes the file's names usable here; a statement here about one of them
> makes a new name, which hides the included one here.

Together with the `^` marker and the "unused hiding name" check (Q40 below), it closes the
gaps in Rust's rule the way Rust itself closes them. The `el_`, `gv_` prefixes in `html.graph`
can then go.

### 7. What it would take to build

`include.rs` splices the included statements into one list today. It must keep one top-level
scope per file: a file id on each statement, a name table per file, and a lookup frame per
file, as `Frame::Library` already is. `include … as geo` must stop seeing the including
file's names. The Rust items: when an including program hides an included name, the two
need different Rust paths (a Rust `mod` per included file, or mangled names), and
go-to-definition must follow. Several hundred lines. Medium risk, mostly on the Rust side.

---

## Q40 note and Q20 refinement: testing against a name that is not top-level

### 1. In one sentence

Decide how a pattern tests against a field or a name an outer pattern made, given that
Rust's rule makes such a bare name new.

### 2. Background, from zero

`x is P` gives `true` when `x` is known to be in the pattern `P`'s set. It is short for
`match x { P => true, _ => false }`. Under Rust's rule (decided in Q20), a bare name in a
pattern is a test only if it names something at the top level. Any other bare name, such as
a field of the struct around it, makes a new name that fits anything.

### 3. The problem

```
> F: { a: Int8, b: Int32, w: a is b };
> (F & { a: 1, b: 2 }).w
true
```

`b` is a field, not a top-level name, so `a is b` makes a new `b`, which everything fits.
The book's way is `a is == b`, which compares with `eq`:

```
> F2: { a: Int8, b: Int32, w: a is == b };
> (F2 & { a: 1, b: 2 }).w
false
```

But `== b` compares; it is not "is in the set `b` is". When a field holds a set (section 3's
`number_type`), there is no way to write "`x` is in the set this field holds" as a pattern:
`x is number_type` makes a new name, and `x == number_type` compares `x` with a set.

### 4. What other languages do

- **Rust**: same behaviour (`matches!(a, b)` with a local `b` binds a new `b`). Rust warns:
  the new `b` is unused, and the `_` arm can never be reached.
- **Elixir**: `^b` means "the existing `b`" in any pattern.
- **Scala**: `` `b` `` (in backticks) means the existing `b`.
- **Python**: a test against a variable must be dotted (`case self.b:`), or use a guard.

### 5. Options

- **(a) `^name` in a pattern means the set `name` already is, and makes no name.** It is the
  same marker as in braces (Q37): the nearest `b` is the new one the pattern would make, and
  `^` takes the one it would hide. `w: a is ^b`. Also covers sets held by fields: `x is
  ^number_type`.
- **(b) Refuse a new pattern name that hides another name and is never used.** The message
  points to `^b` and `== b`. Catches `w: a is b` and a misspelt catch-all. This is a check,
  not a rule of the language.
- **(c) Let every name in scope count as existing in patterns** (fields too). Then any
  `match` inside a struct changes meaning when the struct gains a field of the same
  spelling. Rust avoids this on purpose. Rejected.
- **(d) Only `== b`, as now.** Leaves the set-held-by-a-field case with no spelling.

### 6. Recommendation

(a) and (b). Keep Rust's rule for top-level names. Book text (section 4):

> To test against a name that is not top-level, such as a field or a name an outer pattern
> made, write `^b`: in a pattern, `^name` is the set `name` already is, and makes no name. A
> new name that hides another name and is never used is refused, since it would fit
> anything.

Optional, as a lint: warn when a bare pattern name becomes a test against a top-level name
that is one known value and not a tag (`n: 5`), and suggest `^n` to say it is meant. That
catches the remaining hazard inside one file.

### 7. What it would take to build

The `^` parsing is shared with Q37. In `matching.rs`, a `^` name is always a test, looked up
with the first match skipped. The unused-hiding check needs the uses of each pattern name,
which the compiler already collects for its "unused" warnings. Small.

---

## Q33 (helper fields) and "a struct has no name for itself"

### 1. In one sentence

Decide whether a struct written in the language needs private fields, or a name for itself,
to avoid the helper fields the library has today.

### 2. Background, from zero

The library's text tools (`join`, `split`, `replace`, `same`) are written in the language as
structs you give fields to: `(join & { parts: ["a", "b"], by: "," }).text` is `"a,b"`. Some of
them repeat on a shorter input by giving their own struct new fields
(`join & { parts: tail, by: … }`). Inside those braces, `by` means the field being written, so
`by: by` passes nothing.

### 3. The problem

To pass `by` on, `join` first copies it into another field, `sep: by`, and writes `by: sep`.
`split_from` has five such fields, `replace` three, `same` two. They are visible: a program
can read `(join & { … }).sep`, and they show in `fields`. Q33 asked whether to add private
fields.

The "no name for itself" theme: operator fields take the value as `left`, and a `repr` that
walks "my fields" seems to need a `self`.

### 4. What other languages do

- **Rust**: `self` in methods. Private fields by module. Helpers are local `let`s inside a
  function, invisible from outside.
- **Python**: `self`; helpers are locals; `_name` by convention for private.
- **Jsonnet**: `self`; `local` for helpers; `field:: value` hides a field from output.
- **CUE**: `let` for helpers; `_name` fields are hidden (not exported).
- **Haskell**: `where` for helpers.

### 5. Options

- **(a) `^name` and `{ name }` (Q37).** All eleven helper fields existed only to give an outer
  value a second name, so they disappear (rewritten in Part 1, 1.11). No private fields
  needed for these.
- **(b) Private fields** (`_sep`, or a keyword). Hides helpers but keeps them. A second idea
  (visibility) for a problem (a) removes.
- **(c) Local names, `where` or `let`** inside braces that are not fields. Also hides them.
  Same remark.
- **(d) A `self`.** As a set, `{ b: self.k }` is the same as `{ k: _, b: k }`, so `self.` adds
  nothing for fields. For operators, `self` would not replace `left` (both sides are asked,
  so a side would also need to know which side it is). For "walk my fields", every struct
  has `fields`; mentioning it (`fields: _`) makes it a name in the braces, as the library's
  `Struct` already does. For numbers' fields such as `abs`, a number has no braces, so `self`
  would not help.

### 6. Recommendation

(a), and no `self`. Book text (section 10, after the reserved names):

> A struct may mention a reserved field to use it, never to give it a value: in
> `{ fields: _, names: [k for [k, _] in fields] }`, `fields` is the struct's own.

If helper fields that are not just second names come up later (a real intermediate value a
library wants to hide), (b) or (c) can be decided then, on that example.

### 7. What it would take to build

Shared with Q37 for `^` and `{ x }`. Then `library.graph` loses its helpers (Part 1, 1.11),
checked by the existing library tests. Allowing `fields: _` in a program's struct: a small
change to the reserved-name check (narrowing allowed, giving a value refused).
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
| 6 | Take the designer's direction (a hand-written struct is a list only when it says so), but name the two shapes of a list, `Empty` and `Cons`, because `List & { first, rest }` alone is "length 0 or 2" in an open-struct language. `[a, ..r]` is short for `Cons & { first: a, rest: r }`. |
| 18 | `rest` is *looked at* through the same store (no copy); a value is *kept* by another store only when it is put in a field said to be of another set. The hand-written list trait is acceptable as "what the compiler would generate from `List`", and should become generated. Write the member as `_`: `extern List = graph_std::VecList<_>;`. |
| 39 | Rust's orphan rule: the code that says how `graph_html::Node` keeps a `Node` must live in `graph_html`, which owns the type. So `graph_html` compiles `html.graph` itself and implements the store there; a program that uses it takes its look and parts types from `<graph_html::Node as Store>`, and a generated constant check proves both crates mean the same definition. (Verified with a three-crate Rust test.) |
| 29 | A field called `add` is an ordinary field; drop the rule that it is never an input. A bound that the Rust type guarantees (a pool of 4) is assumed, checked once by a constant assertion; anything else is tested when the value is given. |
| 42 | `[].sum` is `0` (exact), written in the library; float lists get `Float64 \| 0`, and `xs.sum + 0.0` is the idiom when a `Float64` is needed. Quick Rust versions of `split`, `join` and the rest are stores of those sets, named with `extern`, the same mechanism as `VecList` answering `len`. |
| 31 | One Rust list type at the edge: a Rust function's list result is the store of the set its signature states, `graph_std::VecList`. |
| 25 | The built choices stand (listed in that section). The one choice left open, when a condition over several inputs is tested, is decided: at `settle`. |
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

## Question 6. A list written out by hand: does it have `len`?

### 1. In one sentence

Is `{ first: 10, rest: { first: 20, rest: { len: 0 } } }` a list, with `len` 2, or is it
just a struct with two fields, and what must you write to make it a list?

### 2. Background, from zero

**Structs are open.** `{ x: 3 }` is not "a struct with exactly one field `x`". It is the set
of every struct whose `x` is 3, whatever else it has. A field can be read only when the value
is known to have it.

**A list is a struct.** The library says:

```
List: { len: 0 } | { first: _, rest: List, len: rest.len + 1 };
```

So a list is either `{ len: 0 }` (empty) or a struct with a `first` member, a `rest` that is a
list, and a `len` worked out as one more than the rest's. `[10, 20]` is short for a list of
this shape.

**`&` with a choice.** `(A | B) & x` is `(A & x) | (B & x)`: it keeps every alternative that
is not ruled out.

**`match`** picks the arm whose set the value is *known* to be in. The list patterns
`[]` and `[a, ..r]` in a `match` look at the list's shape.

### 3. The problem

The book (section 10) says `written_out` is "the same as `[10, 20]`". But nothing written in
it says `len` at the two outer levels. Today:

```
w: { first: 10, rest: { first: 20, rest: { len: 0 } } };
w.len                         → error E-NO-FIELD: nothing says this struct has a field `len`
w == [10, 20]                 → error: this struct is not known to have the field `eq`
match w { [] => 0, [a, ..r] => a }
                              → error E-MATCH: no arm of this `match` fits the value
```

The designer's comment: "it can maybe have a len if you say its only a list if you `& List`
on it which has the computed len … without list on it, you're not really saying it's a list."

That direction is right, but `& List` alone does not work in an open-struct language, and
this is the key point of this question. Look at a small choice first (run today):

```
C: { k: 0 } | { v: Int, k: v + 1 };
x: C & { v: 3 };
x.type        → { k: 0, v: 3 } | { k: 4, v: 3 }
```

The first alternative `{ k: 0 }` says nothing about `v`, so it happily accepts `v: 3`. Open
structs cannot say "and no `v`". The same happens to lists:

```
List & { first: 10, rest: [20] }
  = ({ len: 0 } & { first: 10, rest: [20] })                    // a struct with len 0!
  | ({ first: _, rest: List, len: rest.len + 1 } & { first: 10, rest: [20] })   // len 2
```

so by the language's own rules, its `len` is `0 | 2`, not 2. Today the compiler gets even
less: it keeps only the first alternative.

```
l: List & { first: 10, rest: [20] };
l.type   → { first: 10, len: 0, repr: "[]", rest: [20], reversed: [], sorted: [] }
l.len    → 0
List & { first: 10, rest: [20], len: 2 }   → never ("`.len` reads a value whose set is empty")
List & { first: 10 }                       → the compiler overflows its stack
```

So: without `List`, a written-out struct is not a list (fine, and matches the designer).
With `List`, it is "the empty list with a `first` stuck on, or a list of two", which is not
what anyone means. (The last three lines are also compiler bugs, whatever is decided.)

The same applies to `eq` and `cmp`: lists have them (section 9), structs do not.

### 4. What other languages do

- **Haskell, OCaml, Lean, Agda**: a list is `[] | x : xs` (`Nil | Cons x xs`). These are
  *constructors*: tags that say which shape. A record `{ head = 10, tail = … }` is not a
  list. A list is made only with the constructors. Closed and nominal: works because
  "which alternative" is a tag, not inferred from fields.
- **TypeScript**: structural. `type L = { len: 0 } | { first: unknown; rest: L }` and a
  literal `{ first: 10, rest: … }` is assignable to the second alternative. TypeScript tells
  alternatives apart only with a *discriminant field* that every alternative has
  (`kind: "cons"`), the same advice as the book's section 6 ("give each alternative a field
  that differs").
- **CUE** (closest to this language: open structs, `&` is unification): with plain structs
  CUE gives exactly the `0 | 2` ambiguity above. CUE's answer is *closed definitions*:
  `#Empty: { len: 0 }` rejects any extra field, so `#Empty & { first: 10 }` fails and only the
  other alternative is left.
- **Python**: an object is a sequence when its class defines `__len__` and `__getitem__`.
  A dict `{"first": 10, "rest": …}` is not a list. Nominal, like `& List`.
- **Jsonnet, Nix, Dhall**: lists are built in; no record is ever a list.

### 5. Options

**(a) Any struct with `first` and `rest` is a `List` and gets its fields.** A rule the
language cannot state (nothing says the struct is a `List`), so it is magic. Rejected by the
designer's principles.

**(b) `List & { … }` makes it a list (the designer's suggestion, as written).** Consequence:
`len` is `0 | 2` by the rules. To make this work, the core definition has to change so that
`{ len: 0 }` cannot meet a struct with a `first`. In an open-struct language that cannot be
said. Making it work would need a special rule ("the empty alternative is closed"), which
is the kind of exception the designer avoids.

**(c) Name the two shapes, and make a list with the shape you mean (recommended).**

```
Empty: { len: 0 };
Cons:  { first: _, rest: List, len: rest.len + 1 };
List:  Empty | Cons;
```

`[]` is short for `Empty`, `[a, ..r]` for `Cons & { first: a, rest: r }`, and a list written
out by hand says which shape at each level:

```
written_out: Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } };   // [10, 20]
```

Its `len` is 2, with no choice left, because `Cons`'s `len` is `rest.len + 1` and the inner
`rest` is `Empty`. This is the designer's idea ("say it is a list, and `len` comes with it"),
with the alternative named so that nothing is ambiguous. It is the same as Haskell's
constructors, written as sets.

Consequences:
- Brackets keep working and mean exactly what they say, so all book examples with brackets
  are unchanged.
- `Cons & { first: 10, rest: { first: 20, rest: { len: 0 } } }` (inner levels not named) is
  again ambiguous at the inner level: `rest: List & {…}` is `Empty & {…} | Cons & {…}`. That is
  correct set meaning; the book should say "name each level, or use brackets".
- `match w { [] => …, [a, ..r] => … }` on a plain struct still fails, as the designer wants:
  without `Cons`/`Empty` it is not a list.
- The library's `List` gains two names, `Empty` and `Cons`, which a program may use (they are
  useful anyway: `xs: Cons` is "a list known not to be empty", which `min` and `max` need).
- No special case: the meaning is ordinary `&` and `|`.

**(d) Give the empty list a field that rules out `first`**, e.g.
`{ len: 0, first: End, rest: End }` with `tag End`. Then `{ len: 0, … } & { first: 10 }` is
`never` (10 is not `End`), and `List & { first: 10, rest: [20] }` has `len` 2. But now an
empty list *has* a `first`, which is `End`; `[].first` builds and gives `End`, against
section 10 ("`min` and `max`, like `first`, need one known not to be empty"). Rejected.

### 6. Recommendation

(c). It follows the designer's comment ("without List on it, you're not really saying it's a
list") and fixes the one thing that comment misses: in an open-struct language, saying "it is
a `List`" does not say *which* of the two shapes, and `len` follows from the shape.

Wording for section 10, "Lists":

> ```
> Empty:  { len: 0 };
> Cons:   { first: _, rest: List, len: rest.len + 1 };
> List:   Empty | Cons;
> Finite: List & { len: Nat };
> ```
>
> `[]` is short for `Empty`, and `[a, ..r]` for `Cons & { first: a, rest: r }`. A struct you
> write out with `first` and `rest` is a list when you say which shape it is, at each level:
>
> ```
> written_out: Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } };   // [10, 20]
> ```
>
> Saying only `List & { first: 10, … }` is not enough: structs are open, so `{ len: 0 }` does
> not rule out a `first`, and the result could be either shape. A struct with `first` and
> `rest` and nothing else is not a list, has no `len`, and fits no list pattern.

### 7. What it would take to build

Small to medium. Add `Empty` and `Cons` to `library.graph` and make bracket lowering produce
them (it already produces the right values; the change is the names). Fix the three compiler
bugs found above (`List & {…}` keeping only the first alternative; `List & {…, len: 2}` being
`never`; the stack overflow on `List & { first: 10 }`), which matter regardless. The places
where the compiler finds `List` by name (`lib_by_name["List"]` in `library.rs`, `lower.rs`,
the codegen's `s.name == "List"`) are untouched by this, but see question 18.

---

## Question 18. Stores: three points

The designer: "idk what this means." This section explains stores from the start.

### 1. In one sentence

Three details of how Rust types hold list values: which Rust type holds the `rest` of a list
kept in a fixed pool; whether a Rust trait written by hand for lists is allowed when the book
says nothing about lists is built into the compiler; and how `extern List = …` says the type
of the members.

### 2. Background, from zero

**Meaning versus keeping.** In the language, a list is the struct of question 6: `first`,
`rest`, `len`. That is what a list *means*. When the program runs, the members must sit
somewhere in memory. Keeping a ten-member list as ten nested Rust structs, each pointing to
the next, would be slow. So the library keeps lists in a Rust `Vec`, members side by side.

**A store** is the Rust type that keeps the values of a set, plus the Rust code that answers
what the language asks of them. For a list, the language asks: which shape is it (empty or
not), what is `first`, what is `rest`, and it may make a list from a `first` and a `rest`.
The `Vec` store answers `rest` by pointing one place further into the same `Vec`, so nothing
is copied.

**`extern`** attaches a store to a named set:

```
Readings: [Reading for _ in Finite] & { len: <= 64 };     // lists of at most 64 readings
extern Readings = firmware::PoolVec<Reading, 64>;          // kept in a fixed pool, no heap
log: { latest: Readings, … };
```

`log.latest` is kept in the pool, because it is said to be a `Readings`. A list said only to
be a `List` keeps the default `Vec` store.

**A Rust trait** is a set of methods a Rust type promises to have. The store library
(`graph-std`) has a trait `Store` for every store, and `ListStore`/`ListView` for list
stores: `split` (which shape, and `first` and `rest`), plus quick `len`, `get` (`xs[i]`),
`skip`, `slice`.

**Generic types.** `VecList<T>` is a `Vec` store whose members are kept by the store `T`:
`VecList<i32>` for a list of `Int32`s. `PoolVec<Reading, 64>` names its member type
`Reading` and its size 64.

### 3. The problem

**Point 1: which store keeps `rest`?** Take `xs: Readings`, kept in the pool. Its `rest` is,
by `List`'s definition, said to be a `List` (`rest: List`), not a `Readings`. The book says
"a field is kept by the store of the set it is said to be in", which suggests `xs.rest` is
kept by the `Vec` store: reading `xs.rest` would copy 63 readings out of the pool into a new
`Vec`, on a machine that has no heap. But the same section says `rest` is "a view of the same
members, one position on, so nothing is copied". The two sentences disagree. The store
library does the second: `rest` is a view into the same pool, and a copy is made only when a
value is put into a field of another set.

**Point 2: "Nothing about lists is built into the compiler."** The book says the compiler
reads `List`'s definition and nothing else. But the `ListView` trait is written by hand in
Rust, and the compiler finds `List` by its name in several places (`lib_by_name["List"]`,
`s.name == "List"` in the code generator). A set of your own that mentions itself, like

```
tag Leaf;
Tree: Leaf | { left: Tree, right: Tree };
```

has no such trait, so you cannot write a store for `Tree` the way `VecList` is written for
`List`.

**Point 3: the member type.** `extern List = graph_std::VecList;` names no member type, but
`VecList` needs one (`VecList<i32>`). Today the compiler adds the member's store as the first
type argument when none is written (`with_member` in `lower.rs`). The book does not say so,
and `extern Readings = firmware::PoolVec<Reading, 64>;` writes it out.

### 4. What other languages do

- **Rust slices**: `&v[1..]` is a view into the same `Vec`, no copy; `v[1..].to_vec()` copies.
  Looking and keeping are separate operations, exactly the distinction proposed for point 1.
- **Haskell**: the list type is one definition, and its "store" (cons cells) is fixed. For
  other representations (`Data.Vector`, `Data.Sequence`), the `Foldable` class is written by
  hand per type, and GHC can *derive* `Foldable` and `Functor` for any data type from its
  definition: hand-written for one type, generated for the rest. That is the path proposed
  for point 2.
- **Rust `#[derive(…)]`**: generates a trait impl from a type's definition. `serde`'s derive
  generates the `Serialize` impl from the struct's fields; a hand-written impl is allowed and
  must mean the same thing.
- **Rust generics**: `Vec` alone is not a type; `Vec<_>` asks the compiler to infer the
  member. Point 3 can use the same mark.
- **C++ allocators**: `std::vector<T, PoolAllocator<T, 64>>` keeps the meaning (`vector`)
  separate from how memory is got (the allocator), close to "definition is meaning, store is
  keeping".

### 5. Options

**Point 1.**
- (a) `rest` is kept by the `List` store, as the sentence says. Every `xs.rest` on a pooled
  list copies into the heap. Breaks the "no heap" purpose of pools.
- (b) Separate *looking* from *keeping* (what is built). Reading `xs.rest`, `xs[i]`,
  `xs[2..5]` is looking: it goes through the store that keeps `xs`, with no copy. A value is
  *kept* when it is put in a field of a struct value that is held: an input, a kept field, an
  output, a member of a kept list. Only then does "the store of the set it is said to be in"
  apply, and only then can a copy happen. Note that the `rest` of a `Readings` is in fact in
  `Readings` (at most 63 readings is at most 64), so putting it in a `Readings` field does not
  even copy.

**Point 2.**
- (a) Accept the hand-written trait as it is.
- (b) Accept it as the generated trait for `List`, written out by hand for now, and say so:
  the trait is exactly what the definition lets you look at (which alternative; `first` and
  `rest`; `rest` looks like the list itself), plus quick answers for fields the definition
  derives (`len`, `xs[i]`). Then generate the same kind of trait from any definition that
  mentions itself: for `Tree`, a `TreeView` with `split() -> Leaf | (left view, right view)`.
  The structs and choices of a program already get their `Look` and `Parts` types generated
  from their definitions (`XLook`, `XParts` in the generated code); a set that mentions itself
  is the one case not done yet.
- (c) Write traits by hand for every library set that mentions itself, and forbid stores of
  your own for sets that mention themselves. Simple, but `Tree` can never have a fast store.

**Point 3.**
- (a) Keep the silent rule "the compiler adds the member's store as the first type argument".
  A hidden rule; fails for stores whose member is not the first argument.
- (b) Write `_` for it: `extern List = graph_std::VecList<_>;`. `_` already means "anything"
  in the language; here it means "the store of whatever the member is". The rule becomes: each
  `_` in the Rust path is filled, in order, with the store of the definition's open fields
  (for `List`, the one open field is `first: _`). A path written in full
  (`PoolVec<Reading, 64>`) is used as written, and Rust checks it against the set's member
  store when the generated `const` check (`is_store::<…>`) is compiled.

### 6. Recommendation

Point 1: (b). Wording for section 10, "Stores", replacing the bullet "A field is kept by the
store of the set it is said to be in":

> - **Looking does not copy; keeping may.** Reading a list's `rest`, a position or a part
>   looks through the store that keeps the list, and copies nothing: the `rest` of a list in a
>   pool is the same members, one on. A value is *kept* when it is held between settles or
>   given to Rust: as an input, a kept field, an output or a member of a kept list. It is then
>   kept by the store of the set it is said to be in, and is copied when that is another store.

Point 2: (b) now, generated traits later. Wording: "The store library's list trait is the one
the definition of `List` gives: which of the two shapes, `first`, and `rest` seen the same way,
with quick answers for `len` and positions. A set of your own that mentions itself, such as
`Tree`, gets the same kind of trait made from its definition." (The second sentence goes in
section 16 as not built until it is.)

Point 3: (b). Wording: "`extern List = graph_std::VecList<_>;` — the `_` is the store of the
members, whatever they are."

### 7. What it would take to build

Point 1: nothing new (built); change the book. Point 3: small (parse `_` in the Rust path,
replace `with_member`). Point 2: medium to large: a trait generator for definitions that
mention themselves, and replacing the lookups of `List` by name with lookups of "the store of
this definition". Risk: the generated trait for `List` must match the hand-written one
exactly, or the library's stores break; the existing store checker (it tests a store against
the definition on many values) covers that.

---

## Question 39. A store from another crate (decided: Rust's rules)

The designer decided: "it's in rust so use rust rules", meaning Rust's orphan rule. This
section works out what that means, exactly, for `extern Node = graph_html::Node;`.

### 1. In one sentence

Which Rust crate may contain the code that lets `graph_html::Node` keep a program's `Node`
values, and what must the compiler and `graph_html` do so that it can?

### 2. Background, from zero

**Crates.** A Rust program is made of crates (libraries and the program itself).
`graph_html` is a crate in this workspace that writes HTML. It defines a Rust type:

```rust
pub enum Node { Open(Open), Text(Text), Close(Close) }
```

It also ships `html.graph`, the same shapes written in the language:

```
Attr:  { name: Str, value: Str };
Open:  { node: "open", kind: Str, attrs: [Attr for _ in Finite] };
Text:  { node: "text", words: Str };
Close: { node: "close", kind: Str };
Node:  Open | Text | Close;
```

A program `include`s `html.graph` and would like its `Node` values to be kept directly by
`graph_html::Node`, so that the HTML renderer can take them without conversion:
`extern Node = graph_html::Node;`.

**What a store needs.** For a type to be a store of a set, it must implement the library's
`Store` trait, with two associated types made from the *definition*: `Look` (how a value is
looked at: which alternative, and a look at it) and `Parts` (what it takes to make one).
These are generated per program today: `NodeLook`, `NodeParts` in the program's crate.

```rust
impl graph_std::Store for graph_html::Node {
    type Parts = NodeParts;            // generated in the program's crate
    …
}
```

**The orphan rule.** Rust allows `impl Trait for Type` only in the crate that defines
`Trait` or the crate that defines `Type`. This stops two crates from both writing an impl for
the same pair, which would conflict. `Store` is defined in `graph_std`, `Node` in
`graph_html`, and the impl would be in the user's program: neither is local, so it is refused
(error E0117). I checked this with three small crates; the user crate gives exactly:

```
error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
```

And `graph_html` cannot write the impl either, today, because it would need the user's
generated `NodeParts`, which it cannot see.

### 3. The problem

Today the reactive-page example converts by hand: the program produces its own generated
`Node`, and Rust code copies it field by field into a `graph_html::Node` (20 lines in
`crates/graph/examples/reactive_page.rs`). Section 16 lists "a store from another crate" as
not built because of the orphan rule. The question is what "use Rust rules" means as a design
rule of the language.

### 4. What other languages do

- **Rust's own answers to the orphan rule**:
  1. *Implement it in the owning crate.* `serde` support is usually a feature of the crate
     that owns the type (`chrono` has a `serde` feature with the impls inside `chrono`).
  2. *Newtype.* `struct MyNode(graph_html::Node);` is local, so you may implement anything for
     it. Costs a wrapper and conversions.
  3. *Make the trait name something local.* `impl ForeignTrait<LocalType> for ForeignType` is
     allowed (RFC 2451): a local type parameter makes the impl yours.
  4. *serde's "remote derive"*: `#[serde(remote = "Duration")] struct DurationDef { … }`, a
     local mirror of a foreign type's fields, from which serde generates conversions.
- **Haskell**: "orphan instances" are allowed but warned about, for the same reason; the
  advice is to put the instance with the class or the type.
- **Swift**: retroactive conformance (`extension Foreign: ForeignProtocol`) is allowed but
  warned about since Swift 6, for the same reason.
- **Protocol Buffers**: generated types are generated once, in the package that owns the
  `.proto` file; other packages import them, never regenerate them. Two packages generating
  the same message give two incompatible types. This is option A below.

### 5. Options

Rust's rule, said for this language: **the code that says how a Rust type keeps a set must
live in the crate that owns the Rust type, or in the crate that owns the set.** Each option
below satisfies it differently.

**Option A: the owner of the type owns the definition (recommended).**
- `graph_html` runs the compiler on its own `html.graph`, with
  `extern Node = crate::Node;`, so `NodeLook`, `NodeParts` and `impl Store for Node` are all
  generated inside `graph_html`. That impl is legal: `Node` is local there.
- A program that includes `html.graph` and writes `extern Node = graph_html::Node;` does not
  generate its own `NodeLook`/`NodeParts`. It uses `graph_html`'s, by naming them through the
  impl: `<graph_html::Node as graph_std::Store>::Parts`. Rust allows enum variants through a
  type alias, so the generated code writes
  `type NodeParts = <graph_html::Node as graph_std::Store>::Parts;` and then
  `NodeParts::Text(…)` as usual. (Checked: this compiles.)
- The two crates must mean the same `Node`. Section 1 says two things with the same
  definition are the same thing, so this is a check, not a choice: `graph_html`'s generated
  code includes a fingerprint of the definition
  (`impl graph_std::Defined for Node { const DEFINITION: u128 = 0x…; }`), and the program's
  generated code asserts `const _: () = assert!(<graph_html::Node as Defined>::DEFINITION ==
  0x…);`. If the program's `Node` differs (the user edited the included file, or a different
  version), Rust refuses to compile with a message pointing at the `extern` line. (Checked:
  this compiles, and fails when the numbers differ.)
- The same holds for the sets inside `Node` (`Open`, `Attr`): they come with it.
- Programs that want `Node` but not `graph_html`'s Rust type keep their own generated
  `Node` (no `extern` line), as today.
- Cost: `graph_html` becomes a crate that uses `graph!` itself. The hand-written
  `graph_html::Node` is replaced by (or checked against) the generated one.

**Option B: a newtype in the program.** `extern Node = crate::HtmlNode;` with
`pub struct HtmlNode(pub graph_html::Node);`. Legal, but the user writes the whole `Store`
impl by hand (look, make, copy) for a type whose fields the compiler cannot see, and still
converts at the renderer. No gain over today's conversion.

**Option C: the trait names the set.** Change `Store` to `Store<Set>`, where `Set` is a marker
type the compiler generates for each definition (`pub struct NodeSet;`). Then the program may
write `impl graph_std::Store<NodeSet> for graph_html::Node` in its own crate, since `NodeSet`
is local. (Checked: this compiles, where the plain `Store` impl gives E0117.)
- This matches the language well: a store is "a store *of a set*", and the set is the
  program's.
- But someone still has to write the body (how to look inside `graph_html::Node` and how to
  make one). The compiler cannot see `graph_html::Node`'s fields from the program (a Rust
  macro sees only the tokens it is given), so it cannot derive it; the user writes it by hand.
- Two programs with the same definition get two marker types, so two "same" sets are two Rust
  types, against section 1. Option A has one.

**Option D: keep a conversion written in Rust** (today). Works, costs a copy and hand-written
code, and `extern` does not do what section 12 says.

### 6. Recommendation

Option A. It is Rust's rule taken literally: the crate that owns `graph_html::Node` writes
the impl, because it owns the type; the program reuses what that crate generated, because
Rust does not let it write the impl itself. It also gives the language's own rule for free:
the same definition is the same set, and the fingerprint check makes the compiler hold to it
across crates. Option C is a good second tool for the narrower case of a *user's own*
hand-written store for a foreign type, and can be added later without changing anything in A.

Wording for section 12, "Fixing the Rust form with `extern`":

> Rust's rule on implementing traits holds here too: the code that makes a Rust type a store
> of a set lives in the crate that owns the Rust type. So a crate that offers a Rust type as
> a store for its definitions compiles those definitions itself, with `extern Node =
> crate::Node;`. A program that includes the same definitions and writes
> `extern Node = graph_html::Node;` uses what that crate made, and makes nothing of its own
> for `Node`. The two must be the same definition (section 1): the compiler checks that they
> are, and the program does not build if they differ.

### 7. What it would take to build

Medium. (1) A definition fingerprint (a hash of the definition after including, with library
names resolved), emitted as an associated constant. (2) In the code generator, when an
`extern` path is outside the crate and the set has a definition, use
`<Path as Store>::Look/Parts` instead of generating them, and emit the fingerprint assertion.
(3) Make `graph_html` use `graph!` on `html.graph` with `extern Node = crate::Node;` etc.
Risk: the fingerprint must be stable across compiler versions of the same definition, or
updates break; tie it to the definition's printed form, which already exists (what is left is
written out as source, section 13). Another risk: `graph_html::Open` uses
`graph_runtime::Vector` for its attributes, not `graph_std::VecList` (question 31); this must
be unified first.

---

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

## Question 25. The Rust side: names and shapes (designer: "idk you decide")

The built choices stand. For the record, what Rust sees:

| Point | Decision (built unless marked) |
| --- | --- |
| Rust name of a definition | UpperCamel: `scale` is `Scale`, `ScaleInputs`; a struct used inside a choice gets only its store, so `Inc` in `enum Step { Inc(Inc), Dbl(Dbl) }` is the store, not a runner. |
| A computed field that is always the same value (`c: a - b` with `b: a`) | No output. Its value is a constant in what is left. |
| A computed struct with some known fields (`pace.speed`) | One output per varying field, named by its path (`speed_amount`). |
| A given struct | One input of the store's type when the struct's set has a store of its own (a named definition, or an `extern`); otherwise one input per varying field. This fits question 28's rule: the store of the set it is said to be in. |
| A condition over several inputs (`lo <= hi`) | **Decided here: tested at `settle`**, which returns a `Result` and leaves the outputs as they were if a condition fails. A condition on one input is still tested in its setter. Testing at each setter would make "set `lo`, then set `hi`" fail half-way through a valid change. (Like a database transaction checking constraints at commit.) |
| Text | `String` for inputs; `Cow<'static, str>` inside generated stores, so known texts cost nothing. Under question 28, this is the store of `Str` (`graph_std::Str`). |
| Names with no Rust form (`ratio: 1 / 3`, `tag Odd`) | Nothing on the Rust side, with a note. Under question 28 this is the same rule as any value whose set has no store. |

Book wording for section 12, conditions: "An input whose set has a condition on it alone is
tested when it is set. A condition between several fields is tested at `settle`, which returns
a `Result`." Building it: small.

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

## Question 7. What `fields` lists, and a way to mark fields (metadata)

### 1. In one sentence

`fields` lists every field of a struct (decided); what is still needed is a way, written in the
language itself, to tell "data" fields (like `x`, `amount`) apart from "behaviour" fields (like
`add`, `eq`, `repr`), so that `by_fields` and other library code can compare or write only the
data.

### 2. Background, from zero

**Structs.** A struct is a set of values that have certain named fields:

```
point: { x: 3, y: 4 };
px:    point.x;              // 3
```

A struct is *open*: `{ x: 3, y: 4 }` means "every value whose `x` is 3 and whose `y` is 4,
whatever else it has".

**Given and computed fields.** A field may be written from other fields:

```
room: { w: 3, h: 4, area: w * h };    // room.area is 12
```

`w` and `h` are given, `area` is computed. Once the program runs, a value of `room` holds 3
and 4; `area` takes no room and is worked out when read. But as a *value*, `room` is the same
as `{ w: 3, h: 4, area: 12 }`: a set does not remember how it was written.

**Operators are fields.** The language has no functions. `a + b` reads a field called `add`
on each side. The field holds a struct with two fields to give, `left` and `right`, and one to
read, `value`:

```
Vec2: { x: Rational, y: Rational };
Vec2: { add: { left: _, right: _, value: match [left, right] {
    [a & Vec2, b & Vec2] => Vec2 & { x: a.x + b.x, y: a.y + b.y },
    _                    => NotMine,
} } };

p: Vec2 & { x: 1, y: 2 };
q: p + p;                     // { x: 2, y: 4 }
```

`a + b` is short for "combine `a.add` with `{ left: a, right: b }` and read `value`" (and the
same on `b`'s side; `NotMine` is a tag meaning "I do not know this pair"). `==` reads `eq` the
same way, and `<`, `>` read `cmp`. So `p` has three fields: `x`, `y` and `add`. The `add`
field is not one value: its `left` and `right` are "anything", so it is a set of infinitely
many structs, one per pair of sides.

**`fields`.** Every struct has a field `fields`, provided by the compiler, that lists its
fields as `[name, value]` pairs. Names that are numbers come first, then the rest in order.

```
p: { x: 1, y: 2 };
p.fields                      // [["x", 1], ["y", 2]]
```

**`by_fields`.** Section 9 says a struct has no `eq` or `cmp` until it gives them, and the
library offers `by_fields`, a struct with an `eq` and a `cmp` that "compare field by field",
to be copied in with `..`:

```
Point: { ..by_fields, x: Int32, y: Int32 };
```

`..by_fields` copies `by_fields`'s field statements into `Point`, so every `Point` has `eq`
and `cmp` and `==`, `<` work on it.

**Metadata.** Information *about* a field rather than the field's value: "this field is an
operator", "leave this field out when comparing", "call this field `name` in JSON".

### 3. The problem

The designer has decided that `fields` lists **all** fields. That is the only answer that fits
the language: a value is a set, and `{ w: 3, h: 4, area: w * h }` is the same value as
`{ w: 3, h: 4, area: 12 }`, so "given" and "computed" are not properties a value has. A
`fields` that listed only given fields would give two different answers for one value.

But then `p.fields` for the `Vec2` above lists `add`, and today it does:

```
V: { x: Rational, add: { left: _, right: _, value: NotMine } };
p: V & { x: 1 };
pf: p.fields;
   type: [["add", { left: _, right: _, value: NotMine }], ["x", 1]]
   show: Err(E-NOT-KNOWN: field `left`: this is not known when compiling ...)
```

So `by_fields`, comparing "field by field", would compare `p.add` with `q.add`. Those are
structs with no `eq`, so `p == q` would not build. Worse: `by_fields` copies its own `eq` and
`cmp` into `Point`, so `Point`'s field list contains `eq` and `cmp`, and comparing field by
field would compare the `eq` fields with `eq`: it reaches itself.

The same need comes up three more times:

- A library default for `repr` (question 27) that writes "all my fields" would write `add`,
  `eq`, and its own `repr` text, which is the thing being worked out.
- The REPL's writer of a value (question 14) fails on every `Quantity` because it tries to
  write `add`.
- Question 33's helper fields (`sep`, `tail` in `join`) show up in `fields`.

Recognising behaviour fields by their shape does not work. "A field whose value has `left`,
`right` and `value` is an operator" also matches an ordinary binary tree:

```
Node: { left: Tree, right: Tree, value: Int32 };
Tree: Leaf | Node;
Holder: { root: Tree, ..by_fields };     // root's value is shaped like an operator
```

A shape rule would leave `root` out of the comparison, and two different trees would be
"equal". So the mark has to be said, not guessed.

### 4. What other languages do

**Rust.** Methods are not fields, so `#[derive(PartialEq, Debug)]` sees only data. Metadata is
written as attributes, a second small language read by macros:

```rust
#[derive(Serialize, PartialEq)]
struct User { id: u32, #[serde(skip)] cache: Vec<u8>, #[serde(rename = "n")] name: String }
```

Fit: attributes are not values; they live outside the language's meaning. This language has
behaviour *in* fields, so the problem Rust never meets (a derive seeing an operator) is ours.

**Python dataclasses.**

```python
@dataclass
class User:
    id: int
    cache: bytes = field(compare=False, repr=False, metadata={"unit": "ms"})
dataclasses.fields(User)[1].metadata["unit"]   # "ms"
```

Methods live on the class, not the instance, so `fields()` lists data only; `field(...)`
attaches per-field flags and a free `metadata` mapping. Fit: good idea (metadata as plain
data, read by library code), but it is stored on the class, which this language does not have.

**Java annotations.** `@JsonIgnore private byte[] cache;`, read by reflection
(`field.getAnnotation(JsonIgnore.class)`). Same shape as Rust attributes, read at run time.

**Go struct tags.**

```go
type User struct {
    ID    int    `json:"id"`
    Cache []byte `json:"-"`
}
reflect.TypeOf(User{}).Field(1).Tag.Get("json")   // "-"
```

A text glued to a field and parsed by whoever reads it. Fit: plain data, no new value kind, but
a text is untyped and is not part of the value.

**CUE attributes.** CUE is the closest relative (values and types are one lattice, structs
are open):

```cue
User: { id: int @go(ID) @json(id), cache: bytes @json(-) }
```

CUE deliberately keeps attributes **outside** the value: they do not take part in unification
and are read only by tools. Fit: it is a second channel beside the value, which is exactly the
kind of thing this language avoids.

**Haskell.** `deriving Eq` on a record compares all fields, and a record that holds a function
cannot derive `Eq` at all (functions have no `Eq`): the compile fails. Haskell's way out is to
keep behaviour in type-class instances, not in records. This is the language's situation
exactly: behaviour is in fields, so something must separate it.

**JavaScript.** `JSON.stringify` skips function-valued properties (shape-based), and
`Object.defineProperty(o, "x", { enumerable: false })` hides one property from `Object.keys`
(metadata on the property).

### 5. Options

**Option A: no metadata; `by_fields` compares every field.** Consequences: `by_fields` cannot
be used on any struct that has an operator field, including itself (its own `eq` is a field).
So `by_fields` cannot be built at all. Rejected.

**Option B: recognise behaviour by shape.** Leave out fields whose value is a struct with
`left` and `right`. Consequences: the tree example above compares wrongly, silently. Needs a
rule about shapes that no other part of the language has. Rejected.

**Option C: metadata inside the field's value (the designer's suggestion, "eq has
{ type: operator }").** The library defines a tag and a struct that every behaviour field
copies:

```
tag Operator;
Behaviour: { role: Operator };                  // "is a behaviour field"
operator:  { role: Operator, left: _, right: _ };
```

and operator fields are written `add: { ..operator, value: match [left, right] { … } }`
instead of `add: { left: _, right: _, value: … }`. (`type` cannot be the field's name: it is
the provided field that holds the set a value is known to be in, so the mark is called `role`.)
Then "the data fields of `s`" is one line of the language:

```
data: { of: {}, value: [[k, v] for [k, v] in of.fields, v is Behaviour: false] };
```

(`{}` is every struct; the condition after the comma keeps a pair only when it holds; `v is
Behaviour` is true when `v` is known to be a struct whose `role` is the tag `Operator`, and
false for a number, a text or a tree node.) And `by_fields` is:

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

Two lists of `[name, value]` pairs compare member by member, so this is "field by field", in
the order of `fields`.

I ran this today (the `eq` half; the compiler builds it as it stands):

```
tag Operator;  Behaviour: { role: Operator };  operator: { role: Operator, left: _, right: _ };
data: { of: {}, value: [[k, v] for [k, v] in of.fields, v is Behaviour: false] };
by_fields: { eq: { ..operator, value: match [left, right] {
    [a & {}, b & {}] => (data & { of: a }).value == (data & { of: b }).value, _ => NotMine } } };
Vec2: { x: Rational, y: Rational, ..by_fields };
Vec2: { add: { ..operator, value: … } };
p: Vec2 & { x: 1, y: 2 };  q: Vec2 & { x: 1, y: 2 };  r: Vec2 & { x: 1, y: 3 };

[k for [k, _] in (data & { of: p }).value]   // ["x", "y"]   (add and eq left out)
p == q                                       // true
p == r                                       // false
(p + p).x                                    // 2            (add still works)
```

Consequences:
- Only fields whose value is a struct can carry the mark. Every behaviour field already is a
  struct (`add`, `eq`, `cmp`, …), and question 14/27 below proposes making `repr` and
  `display` structs too, so all behaviour is covered. A data field holding a number cannot
  be marked ("leave `cache` out of `==`"); for that the struct writes its own `eq`.
- Every operator in the book gains `..operator` (sections 9, 11 and the case studies; about
  ten places). It is one token longer than `left: _, right: _` and says what the field is.
- Forgetting `..operator` is not silent: `by_fields` then compares the `add` field, which has
  no `eq`, and the program does not build. The error can say "mark operator fields with
  `..operator`".
- The compiler learns nothing new: `+` still reads `add`; the mark is read only by library
  code written in the language. No special case.
- `cmp` from `by_fields` compares in `fields` order: numbers first, then names in text order.
  Computed fields are data and are compared too. A `Room` with `area`, `h`, `w` is ordered by
  `area` first. For `eq` this changes nothing (a computed field follows from the given ones);
  for `cmp` it is an order the writer may not expect, but there is no "declaration order" in
  a language whose statements have no order, so any order is a choice. The book should say it.

**Option D: metadata as a sibling field.** The struct carries one more field that describes
the others, like Go tags or Python's `field(metadata=…)`:

```
User: { id: Int32, cache: [UInt8 for _ in Finite],
        about: { cache: { compare: false, repr: false }, about: Meta } };
```

Consequences: works for any field, including number fields. Pieces of a definition merge their
`about`s naturally (structs are open). But: it is far from the field it describes (renaming a
field leaves a stale entry; a condition `about.keys` within `keys` could check it); `about`
itself is a field that every walker must know to skip (it marks itself with `Meta`); and every
struct that copies `..by_fields` must also add to `about`. More machinery than C for the case
that matters now.

**Option E: new syntax, attributes (`@skip cache: …`).** A second language beside the
values, like CUE's. Needs the compiler to keep it and a way to read it (`fields` would have to
return it). Against "one idea". Rejected.

### 6. Recommendation

**Option C.** The mark lives in the value of the behaviour field, as the designer suggested;
it is an ordinary field holding an ordinary tag, so it is "properties all the way down" and no
rule is added. It fixes `by_fields`, the REPL writer (question 14) and derives (question 27)
with the same one-line `data` definition. Option D can be added later, by the library alone,
if programs need to leave data fields out of comparisons or rename them.

Book text (section 10, after the `fields` bullet):

> `fields` lists every field the struct is known to have, given and computed, operator fields
> included. A field that is behaviour rather than data says so: its value copies the library's
> `operator` (or `viewer`, for `repr` and `display`), which gives it the field `role:
> Operator`. The library's `Behaviour` is every such value, and its `data` gives the pairs of
> `fields` whose value is not a `Behaviour`. `by_fields` compares `data`, member by member, in
> the order of `fields`: a struct that copies it in is equal to another when their data fields
> are, and is ordered by its data fields with numbers first and then names in text order.

And section 9's operator example becomes `add: { ..operator, value: match [left, right] { … } }`.

### 7. What it would take to build

- Library (`library.graph`): `tag Operator`, `Behaviour`, `operator`, `data`, `by_fields`
  (about 20 lines); change `same` to compare `data` instead of `fields`; mark the library's own
  operator fields (`number_operators` etc.).
- Compiler: `fields` of a struct with computed fields is not built today ("not built yet:
  `fields` and `keys` of a struct with computed fields (OPEN_QUESTIONS 7)"); that has to be
  built, with each pair's value left lazy, so that filtering by `role` does not work out the
  `value` of an operator. Medium: a few hundred lines with tests.
- Book: about ten operator definitions gain `..operator`; section 10's text.
- Risk: walking `fields` must not force field values (an operator's `value` with `left: _`
  cannot be worked out). The prototype above shows the compiler already keeps them lazy for
  given fields.

---

## Question 14. How is a value written out (the REPL and the compiler's writer)?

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
