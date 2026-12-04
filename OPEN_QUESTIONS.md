# Open questions

Places where the book (`book/src`, once `Language.md`) does not say clearly what a program means, found while
building it. Nothing that depends on an answer has been built; each question says what is on
hold. The most important come first. Section numbers are those of the book when it was one file, `Language.md`;
[`book/src/section-numbers.md`](book/src/section-numbers.md) gives the page each is now on.

Each question stands on its own: it gives a small program, says what is unclear about it, and
lists the possible answers.

---

## 1. Does a list or struct written with set names hold sets, or members of them? (decided 2026-11-28: (a))

**Decided (a)** (coordinator, under the designer's "take every recommended path": question
127's recommendation takes (a)). A set name written as a member or a field's set means some
member of that set, which since question 95 is the set itself until something narrows it; to
hold a set as one value that is not narrowed further, write `==`: `[== Rational, == Float32,
== Float64]`, `into: == Int32`, `longest_in: { set: == k }`. Built (branch `parse-graph`): the evaluator keeps
`== S` for a set `S` as one value (`V::Held`), a read of it is the set, a union's `any_of` holds
its alternatives so, and the prelude gathers the syntax forms as `syntax: { Op: == SyntaxOp, …
}` (DESIGN_TYPES §6). Still waiting: `in` of a list of held sets read as a kind of number
(`NumberKind`, the `Rectangle`/`FloatRect` example).


The book uses the same notation for two different things.

- Section 4: `[Str, Int32]` is "a text followed by a number". So a set name written as a member
  of a list means *some member of that set*: the list holds a text and a number.
- Section 3: `number_kinds: [Rational, Float32, Float64]; NumberKind: in number_kinds;` is
  "one of the three sets". Here the same notation is meant to make a list that holds *the three
  sets themselves*, so that a field `number_type: NumberKind` holds a set, not a number.
- Section 10: `(wrap & { n: …, into: Int32 }).value`. Here `into: Int32` is meant to hold the
  set `Int32` (which size to wrap into). But section 3 says `number_type: Float64` "would say it
  holds a float", so by that rule `into: Int32` says `into` is some 32-bit number.

Read by the section 4 rule, `number_kinds` is a list of three numbers, so `NumberKind` is just
`Numeric` (any number), and the `Rectangle` / `FloatRect` example of section 3 does not work.
Read by the section 3 intent, `[Str, Int32]` would be a list of two sets, not "a text followed
by a number".

Possible answers:
- (a) Always members. To hold a set itself, write `==`: `[== Rational, == Float32, == Float64]`
  and `into: == Int32`. (Section 3 already uses `number_type: == Float64` to choose one.)
- (b) A new way to write "this set, as a value", used in both places.
- (c) Something else you prefer.

**On hold:** fields that hold sets (`number_type`), `NumberKind`, the `Rectangle`/`FloatRect`
example, and the `into` of `wrap` and `saturate`.

---

## 2. When a field of a struct is empty, is the whole struct empty?

**Decided by you (2026-11-20), provisionally: a struct is a set of values, so a struct with any
empty field, given or computed, is empty (`never`)** — "unless it results in a bunch of
consequences we hate". Section 3's `small` passage and section 6's `clamp` passage were
reworded. The consequences found when building it are listed in the implementation log for
you to judge. The text below is kept as the record of the question.

"Empty" means the set with nothing in it, `never` (section 3). The book's examples point both
ways.

The whole struct is empty:
- `Room & { w: "wide" }` "is `never`" (section 3): only the field `w` is empty, but the book
  calls the whole struct empty.
- `[10, 20] & [10, 20, 30]` "leaves nothing" (section 4): only the computed `len` disagrees.
- `trip + time` is `never` (section 11): only the field `dims` is empty.

Only the field is empty:
- `{ n: Int32, small: Int8 & n }` given 300: "`small` is `never`" and "nothing is wrong with
  the definition itself" (section 3). If the whole struct were empty, reading `n` (300) would
  fail too.
- `clamp: { n: Int32, value: Int8 & n }` (section 6): only "wherever `value` is needed" does
  it not build.

So: may a program read `(trip + time).amount`? Or `(Room & { w: "wide" }).h`?

Possible answers:
- (a) A struct is empty when any of its fields is empty. Then `{ n: 300, small: Int8 & n }.n`
  does not build either, against section 3.
- (b) Only the field is empty. Then `Room & { w: "wide" }` is a struct whose `w` is empty, and
  the first two members of `[10, 20] & [10, 20, 30]` can still be read.
- (c) A struct is empty when a field that is *given* (written with a value or a set, like `w`)
  or a condition is empty, but not when a *computed* field is.
- (d) Something else.

**On hold:** reading the other fields of a struct one of whose fields is empty. What is built:
an empty field gives an error where its value is needed.

---

## 3. What does `match` do with an empty value, and so what do operators give?

Section 9 writes `a * b` as a `match` on `(a.mul & { left: a, right: b }).value`. Section 3
says a value must not be empty wherever it is needed, and a `match` needs the value it matches.
In section 11, `(DegreesC & { amount: 20 }) * trip` is meant to be `never` (20 °C times a length
has no meaning) and to fail only where its value is needed. But the left side's `mul` answers
with an empty set there (its condition fails), and matching that empty set is itself a place
where a value is needed. So by the letter of the book the program fails where the `*` is
written, even if nothing reads the product.

Also, an empty set lies inside every set, so it fits both arms of that `match` (`_ & NotMine`
and `x`), which section 5 forbids.

Possible answers:
- (a) A `match` on an empty set is itself empty, and the error comes only where its result is
  needed. This makes the expansion in section 9 work as written.
- (b) A `match` needs its value, as written: then `(DegreesC & { amount: 20 }) * trip` fails
  where it is written.

**On hold:** whether the "does not build" examples of section 11 fail where they are written or
only where they are read. The tests only check that they do not build when read.

---

## 4. Pieces of a definition, and `..` copying

Section 3 says a field written in the same braces as `..x` replaces the copied one, and that
what is said "in another piece of the definition … narrows it as usual". Example:

```
A: { x: 1 };
B: { ..A };
B: { x: 2 };
```

Is `B.x` 2 (the second piece replaces the copied `x`) or `never` (it narrows `x: 1` with
`x: 2`)? The sentence in section 3 points to `never`; please confirm.

And in

```
R: Shape & { w: Int32 };
R: { a: number_type };
```

does the second piece see `number_type`, which only comes in through the `Shape &` side? The
book says the pieces of a definition share a scope, and also that the two sides of `&` do not
see each other's fields.

**On hold:** nothing. The build reads the first example as `never` (the sentence in section 3),
and lets a piece see only the fields written or copied (`..`) into the pieces of that name.

---

## 5. Does `..` copy conditions?

Section 3 says `..name` "copies every field". A condition such as `lo <= hi: true` is a
statement in the braces, but not a field.

```
Span: { lo: Int32, hi: Int32, lo <= hi: true };
t:    { ..Span, lo: 9, hi: 2 };
```

Is `t` an ordinary struct with `lo` 9 and `hi` 2, or `never` because the copied condition fails?

**On hold:** copying conditions.

---

## 6. A list written out by hand: does it have `len`?

Section 10: `written_out: { first: 10, rest: { first: 20, rest: { len: 0 } } }; // the same as
[10, 20]`. But a struct has only the fields said about it, and nothing here says `len` for the
outer two levels (section 4: "`len` is computed, so it is never written out"). A field can be
read only when the value is known to have it. So is `written_out.len` 2, or does it not build?
The same goes for `eq` and `cmp`, which lists have and structs do not.

Possible answers:
- (a) Any struct with `first` and `rest` is a `List` and has its fields. (A rule the language
  cannot state: nothing says the struct is a `List`.)
- (b) Brackets mean `List & { … }`, and a struct written out by hand is a list only when
  combined with `List`: `List & { first: 10, … }`.

**On hold:** the "same as `[10, 20]`" claim for structs written out by hand.

---

## 7. What does `fields` list?

Section 10: `fields` lists "the fields the struct is known to have". With
`Point: { ..by_fields, x: Int32, y: Int32 }`, a `Point` also has the fields `eq` and `cmp`
copied from `by_fields`, and a `Quantity` (section 11) has `add`, `sub`, `mul`, `div`, `cmp` and
its computed `dims`. Does `p.fields` list those too? If so, `by_fields`, which compares "field
by field", would compare the `eq` and `cmp` fields themselves.

Possible answers: (a) all fields, computed and operator fields included; (b) given fields only;
(c) all but the operator fields.

**On hold:** `by_fields`, and `fields`/`keys` of structs that have computed fields.

---

## 8. What is a field name as a value?

Section 7: "`.x` on its own is a field name as a value." Field names may also be numbers, and
maps get their names from texts (`{ [name, None] for name in names }`, with `names` a list of
texts). Is `.x` the same value as the text `"x"`?

**On hold:** nothing yet. The build treats a field name as its text, which the map examples
need.

---

## 9. A name that mentions itself: a set or a value?

Section 8 says a statement that mentions its own name means different things "depending on
whether the name is a set of many values or one value". But whether it is one value is what is
being worked out. Example: `zs: [Int32, ..zs];` Is `zs` a set (every endless list of `Int32`s)
or one list that is not known?

**On hold:** statements that are used both ways.

---

## 10. When are two sets equal?

`number_type: == Float64` (section 3) compares two sets. Section 3 also says "`Int8 | Int16` is
the same set as `Int16`", so sets are equal when they hold the same members. That cannot always
be decided: `Int & > 2` and `Int & >= 3` are the same set, and two struct definitions may hold
the same values without being written alike.

Possible answers: (a) sets are equal when the compiler can show they hold the same members, and
a comparison it cannot decide does not build; (b) equal only when written the same way after
simple tidying.

**On hold:** comparing sets other than named sets with each other.

---

## 11. Smaller points

- **`%` with negative numbers.** Section 2 does not say whether `-7 % 2` is `-1` (as in Rust)
  or `1`. The build follows Rust for now.
- **`counter` in section 12.** `total: count + clicks.len * step` is an `Int` (exact sums have
  no size), and an `Int` has no Rust form, yet `total` is an output. Should the example wrap it
  (`wrap & { n: …, into: Int64 }`), or may an output be an `Int` whose size the compiler can
  show?
- **`clicks` in section 12** is "what happened since the last settle". Is a list input reset to
  empty after each settle, or must Rust set it each time?
- **Sources (section 12)**, "fields with no fields known that are read with `get`": what set
  does a value read from a source lie in? Nothing in the program says.
- **A pool of memory shared by several stores (section 10)** can run out even when each value
  fits its own set. The book marks this as not settled; nothing about it is built.

---

## 12. Is an empty value an error where it is used, even if nothing reads the result?

Section 3:

```
odd: Int8 & > 200;      // builds: odd is never
a:   odd;               // builds, while nothing reads a
b:   a + 1;             // does not build: a has no value to add 1 to
```

Nothing reads `b`, yet `b: a + 1` "does not build", because working out `a + 1` needs the value
of `a`. But section 8 says `{ n: n - 1 }` "is never" (and so builds until something reads it),
although working out `n - 1` needs the value of `n` in the same way. Which is it: is working
out from an empty value an error where it is written (as for `b`), or does it just make another
empty value (as for `n`)?

**On hold:** nothing; the tests follow each sentence as written, so they may disagree with each
other once this is decided.

---

## 13. The example of a value that fits two arms is itself empty (moot since question 90: the first arm wins)

Section 5: "A match is refused when a value could fit two arms, as
`Circle & Square & { r: 1.float, side: 1.float }` would here." But that value's `area` must be
both `r * r * 3.0` (3.0) and `side * side` (1.0), so it is `never`: there is no value, so it
fits no arm. Should the example use a value whose two areas agree (for example
`{ r: 1.float, side: 3.0.float … }` with a square root, which exact numbers do not have), or a
different pair of interfaces? The rule itself is clear; only the example is in question.

---

## 14. How is a value written out by `show`?

Section 10 gives one example (`{ a: [1, 2], b: "x" }`). Not said:
- a float: a plain `3.0` is an exact number in the language, so how is the float 3.0 written?
  (`3.0.float`? `3.0`?)
- an exact third: `1 / 3`?
- a text containing `"`: there is no way to write it in the language;
- a tag, and a value made by `here`;
- whether computed fields and operator fields (`add`, `mul`, …) are written: section 9's
  `q: p + p; // { x: 2, y: 4 }` suggests they are left out;
- the order of fields: as written, or the order of `fields` (numbers first, then alphabetical);
- a set (`Int & >= 18`): does `show` work on a set that is not one value?
- operator fields: as built, `show` writes every field, so showing any `Quantity` or `Vec2`
  reaches its `add` field, which is not one value, and fails. Options: leave operator fields
  out; leave out every field that is not one value; or write them as they are.

---

## 15. Do sets and known structs have `eq`?

Section 9: "Numbers, text, Bools, lists, tags and sets have `eq` already. … A struct has neither
until it gives them." Section 1: a known value is a set of one. So is a known struct, like
`point: { x: 3, y: 4 }`, a set (and so has `eq`), or a struct (and so does not)? This decides
whether `point == point` builds, and whether section 11's `trip == metres` (both known) "does
not build at all".

---

## 16. Order of `not`, `and`, `or`

Section 2 lists "then `not`, `and` and `or`" and says operators of the same rank group from the
left. If the three share one rank, `a or b and c` is `(a or b) and c`, unlike most languages.
The parser reads them as three ranks, `not` tightest, then `and`, then `or`. Please confirm.

---

## 17. Smaller library details the book does not fix

- `len` of a text: characters or bytes? (`"°C".len`)
- `round` of a half (`2.5.round`): away from zero, or to even?
- ~~`[].sum`: 0, or does it need a list not known to be empty?~~ 0 (question 42, 2026-12-01).
- the order of Bools and of texts for `cmp`; lists of different lengths (`[1, 2] < [1, 2, 0]`);
- "alphabetical" order in `fields` with capital letters (section 11's `Dims` has `A` and `K`);
- ~~may a `Float32` be compared with a `Float64`?~~ Yes, exactly (question 53, 2026-11-27).
- `%` of exact numbers that are not whole (`1.5 % 1`): section 2 says `%` is "the remainder of
  two whole numbers".

---

## 18. Stores (section 10): three points

A "store" is the Rust type that keeps the values of a set (section 10).

- **Which store keeps `rest`?** With `Readings: [Reading; <= 64];`
  kept in a fixed pool, the `rest` of a `Readings` value is said to be a `List`, not a
  `Readings`. The book says "a field is kept by the store of the set it is said to be in", so
  `rest` would be kept by the default `Vec` store and reading it would copy the members out of
  the pool, while the same section says `rest` is "a view of the same members … so nothing is
  copied". The store library built reading `rest` as a view into the same store, and copying
  only when a value is put in a field of another set. Is that what you mean?
- **"Nothing about lists is built into the compiler."** The store library has a Rust trait
  written by hand for list stores (which shape, `first`, `rest`, `len`, `xs[i]`). A set of your
  own that mentions itself, such as `Tree`, has no such trait, so a store of your own for it
  cannot be written the same way. The general version would be a trait generated from any
  definition that mentions itself; it is not designed. Is the hand-written list trait
  acceptable for now?
- **`extern List = graph_std::VecList;`** names no member type, while
  `extern Readings = firmware::PoolVec<Reading, 64>;` does. The build assumes the compiler adds
  the member's store as the first type argument when none is written.


---

## 19. `Shape.number_type` instead of `..Shape` (raised by you, 2026-11-20)

You said the preferred spelling for section 3's `Rectangle` is a path to `Shape`'s field rather
than copying with `..Shape`:

```
Rectangle: Shape & {
    width:     Shape.number_type,
    height:    Shape.number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};
```

Under the book as written, `Shape` is a name defined outside every struct, so `Shape.number_type`
means its whole set: any of `Rational`, `Float32`, `Float64`, separately at each place. Then
`width` and `height` are not tied to one kind of number, nor to the `number_type` of the value
(which comes from the `Shape &` side). With `..Shape`, the copied `number_type` is a field of
this value, so all of them use the one set it holds.

For the path spelling to work, the rule would become: inside `S & { … }`, a path `S.f` means
the field `f` of this same value, seen as an `S`. Points to settle with it:
- outside such braces, does `Shape.number_type` still mean the whole set?
- what if the same name is combined with `&` twice, or reached through another name?
- does it replace "the two sides of `&` do not see each other's fields"?

**On hold:** nothing is built for the path reading; `..Shape` works as section 3 says.

---

## 20. Does a bare name in a pattern make a new name? (raised by you, 2026-11-20)

**Superseded 2026-11-23 by question 75** (patterns are unification: one rule for every
name of every pattern). The text below is the history.

You said a bare name in a pattern does not make a new name. The book currently says it does:
section 4, "A bare name fits anything", and in a `match` arm or a `for` "its names are always
new"; section 5, an arm that is only a name is the default; membership is tested with
`_ & Circle`.

Rust's rule, for comparison: a bare identifier in a pattern is first looked up; if it names a
constant, unit struct or enum variant in scope (`None`, `MAX`), the pattern compares with it;
otherwise it makes a new binding. A misspelt constant silently becomes a catch-all.

Options:
1. **Rust's rule.** A name that already means something is matched as that set (`Circle =>`,
   `Odd =>`); any other name is new. Defining a name elsewhere (even in an outer scope) then
   changes a binding into a test, and it clashes with section 3's "a name made in a scope hides
   any name of the same spelling outside it".
2. **As written.** Names in patterns are always new; tests are `_ & Circle`, `== Odd`.
3. **Bare names never make names.** A name in a pattern always means what it already means, and
   making a name needs its own notation, also in `[head, ..tail]: longer`.

**Decided by you (2026-11-20): Rust's rule.** Built as: in a `match` arm or between `for` and
`in`, a bare name that refers to a name defined at the top level of the program (a statement
of the file, a `tag`, or a library name such as `Int32` or `None`) is that name's set, and the
arm fits when the value is known to be in it. Any other bare name (one made by an outer
pattern, a field of a struct around it, or a name defined nowhere) makes a new name, as in
Rust, where only items such as constants and enum variants are compared and local names are
shadowed. The left side of a plain statement is unchanged. The book's sections 4, 5, 9 and 10 have
been reworded to match (in the working copy).

---

## 21. Is an endless list `Finite`, given that `never` lies inside every set?

Section 10: `List: { len: 0 } | { first: _, rest: List, len: rest.len + 1 }` and
`Finite: List & { len: Nat }`. The `len` of an endless list such as `powers` would be one more
than itself, so it is `never` (the empty set). But the empty set lies inside every set,
including `Nat`, so by the letter of "is the value's `len` inside `Nat`?" an endless list is
`Finite`, which the book says it is not.

What was built (a new rule, please confirm or replace): a field with no value fits no statement
that asks something of it (`len: Nat`), but agrees with a statement that gives nothing either
(`len: rest.len + 1`). So `powers` is a `List` but not `Finite`, as the book says. Under answer
(a) of question 2 ("a struct with an empty field is empty"), `powers` would itself be empty.

---

## 22. Reserved field names, and the book's own `{ abs: _ }`

*(2026-11-22: `type` is no longer reserved; see "Decided 2026-11-22: types as data". The
point about `{ abs: _ }` stays open.)*

Section 10: "no struct of yours may have a field called `type`, `min`, `fields` or any other of
them". The same section writes "`3` is not in `{ abs: _ }`". The build refuses a reserved name
only when the field is narrowed to something (so `{ abs: _ }` is allowed). Options: keep that;
or change the example.

---

## 23. `for` details

- **Walking a set with a name.** "`[Int32 for _ in List]` is as long as any list."
  What is `x` in `[x * 2 for x in List]`? Built: only `_`, or a name standing for anything.
  (Question 48 makes `[Int32; _]` the way to write such a set; the walk keeps its meaning.)
- ~~**A condition written `name: set`.**~~ Gone with every condition after the `in` parts:
  members are chosen by patterns only (question 74, decided 2026-11-23). `x: > 1` is written
  `for x & > 1 in xs`.
- **Rust's rule for pattern names meets `for`.** Under question 20's decision, a program with a
  top-level `x` turns the `x` in `[x * x for x in 1..10]` into a test against that `x`, not a new
  name. This is the cost of Rust's rule that was accepted; it is noted here because it is easy
  to trip over (one of the target tests did).

---

## 24. `format` with a precision on an exact number

`(format & { text: "{:.2}", with: [1 / 3] }).value`: Rust has no exact numbers. Built: the
number is turned into a float first, giving `0.33`. Options: write the exact decimal rounded to
the precision (same answer here, but different for large numbers), or refuse.

*Follows from question 53 (NUMBERS_PROPOSAL 6.3):* no set of numbers rounds, so the
recommendation is the exact decimal, rounded half to even. Not built yet: `format` still goes
through the nearest `f64`.

---

## 25. The Rust side (section 12): names and shapes the book does not fix

- **The Rust name of a definition.** "Every name the program defines becomes a Rust item of
  the same name", but section 12's own example writes `Scale::new(…)` for `scale`. And in
  section 6, `Inc: { kind: "inc", x: Int32, result: x + 1 }` has a computed field, so it would
  become a type that runs it, while `Step: Inc | Dbl` needs `Inc` as the store inside
  `enum Step { Inc(Inc), Dbl(Dbl) }`: two Rust items with one name. Built: names in UpperCamel
  (`scale` -> `Scale`), and a struct used inside a choice gets only the store.
- **A computed field that is known.** In `T: { a: Int32, b: a, c: a - b }`, `c` is always 0.
  Built: no output for it. Options: an output that never changes; a Rust constant.
- **A computed struct with some fields known.** `pace.speed` has a known unit and an amount that
  varies. Built: one output per varying field, named by its path (`speed_amount`). Option: a
  generated Rust struct for the result.
- **A given struct: one input or its fields?** Section 11 says `distance` and `taken` "cross as
  two f64s", and section 12 that "a value that arrives from Rust is of the Rust type of an
  input". Built: one input of the store's type when the struct's set has a store of its own
  (a named definition, or an `extern`), otherwise its varying fields, one input each.
- **When is a condition across several inputs tested?** For
  `{ lo: Int32, hi: Int32, lo <= hi: true }`: at each `set_lo`/`set_hi` (then setting one before
  the other can fail on the way), or at `settle`?
- **Text in a store.** Section 12's table says `Str` becomes `String`; section 10 says the
  library's store for `Str` is a `String` kept its own way. Built: `String`.
- **Names with no default Rust form**, such as `ratio: 1 / 3` (an exact fraction) or
  `tag Odd;`: built as nothing on the Rust side (with a note). Options: a Rust form for exact
  numbers (a pair of integers), and a unit struct for a tag.

---

## 26. Comparing a value that could be anything with a bound

A pattern such as `< 0` reads the value's `cmp` field (section 9). A value as wide as `_`,
arriving while the program runs, is not known to have `cmp`, so strictly `match v { < 0 => … }`
should not build. The build keeps one exception inside membership tests (for example checking
that something is in `Rational & > 0`): it tests at run time "is it a number, and does it
compare so". Without that, section 11's `scale: Rational & > 0` could not be checked against a
value of unknown kind. Options: (a) keep that; (b) refuse it, and require a `match` on the kind
first. This is the kind of exception the design tries to avoid, so it is flagged.


---

## 27. How does the REPL write `trip / time` as `50 km/h`?

**Decided by you (2026-11-20):** the REPL does not print with `show`; it shows what the value
is (what is left, written in the language). The book's REPL example now asks for
`(trip / time).amount` and `(trip / time).unit.short_name` instead. Then, also by you: follow Rust,
with two fields, `repr` (like Rust's `Debug`: the value as written in the language) and
`display` (like Rust's `Display`: text for people). Written into section 10: numbers, texts and
Bools have both; lists have `repr` when their members do; tags have `repr`; a struct has
neither until it gives them, like the operator fields; `format`'s `{}` reads `display` and
`{:?}` reads `repr`. Still open: a library default a struct can take in (like Rust's
`#[derive(Debug)]`), which walks the struct's own fields through the name a definition gives
its value (`Point: p: { … }`, question 72).

Section 13's REPL example answers `trip / time` with `50 km/h`. Nothing in the language says a
quantity is written that way: `show` (section 10) writes a value as you would write it in the
language, so a quantity would come out as its whole struct (`{ amount: 50, dims: { … }, unit:
{ … } }`). Options: (a) the example is shorthand for the struct; (b) a value can say how it is
shown (for example a `show` field a struct gives, like the operator fields of section 9 — but
`show` is a reserved library name); (c) the REPL writes values differently from `show`.

Your idea (2026-11-20, marked "maybe"): `show` becomes a field a struct may give, like the
operator fields of section 9, with no default for structs; a library default that walks the
fields could be combined in with `&`. Then a quantity gives
`show: (format & { text: "{} {}", with: [amount, unit.short_name] }).value` and is written
`50 km/h` with no special rule. Points to settle: a default that walks "this struct's fields"
needs a way to name the struct itself, which the language does not have (the reason operator
fields take `left`), so it would be shaped like an operator (`show: { of: _, text: … }`, with
`v.show` meaning `(v.show & { of: v }).text`) or need a new way to say "my fields"; `show` would
stop being a reserved name; the default should list only given fields (question 7). Nothing is
built for this; `show` stays as section 10 says.

---

## 28. Outputs whose size is not stated, and lists from Rust

- **An output that is an `Int`.** Section 8's `fact` (`n: Nat`, `value: Int & …`) cannot run
  from Rust as written: `Nat` and `Int` have no Rust form, and even with `n: UInt8` the value is
  an `Int` with no size. It runs only when narrowed to a sized set with a `match`. Same question
  as the `counter` point in 11: may an output be an `Int` whose size the compiler can prove, or
  must every such value be brought into a sized set by the program?
- **The length of a list or text from Rust.** Nothing says how long it may be. Built: below
  2^63, as for a Rust `Vec`, so `xs.len` and `xs.sum` have a Rust form. Option: the program says
  a bound (`len: <= …`).

---

## 29. Two Rust-side points

- **A field named like an operator.** A struct field called `add` or `mul` is read as an
  operator field (section 9). May a struct also have an ordinary given field of that name
  (`{ add: Int32 }`)? Built: no, such a field is never an input.
- **A value from Rust and the bound of its set.** A value given for
  `Small: [Int32; <= 4]` kept in a 4-place pool is in its set by the
  store's limit ("a store's limits are part of its set"). May the program assume the bound, or
  must the value be tested when it is given?


Your follow-up (2026-11-20, undecided): a struct would get `repr`/`display` only by "deriving"
them, combining with `&` a library-provided derive written in the language itself (with a
comprehension over the fields), which you could also write yourself. You framed it as "at
declaration vs at combine". Notes: both are the same mechanism here (`Point: {…} & derive_repr;`
at declaration, `(p & derive_repr).repr` at combine); the real choice is whether combining is
allowed for structs you did not write (Rust forbids that, its "orphan rule"), since two
different derives meeting give `never`. Either way a derive walks the struct's own fields,
through the name a definition gives its value (question 72): `described: d: { repr: … walks d
… }`, copied in with `..described`, or the proposed `shape` (types as data, second part). Nothing about
derives is built; whether combining is allowed for structs you did not write is still open.

---

## 30. `display` of an exact number, and small `repr`/`display` points

- `(1 / 3).display`: built as the language writes it, `1 / 3`. Should `display` (text for
  people) give a decimal instead (`0.333…`, to what precision?), or refuse?
- A float's `display` is Rust's (`2.5`, the shortest decimal that reads back, written in the
  prelude); its `repr` is the language's (`2.5f64`). (Settled with question 53.)
- A struct that gives `repr` is written with its own text inside a list's `repr`. A `repr` or
  `display` field that is empty or not a text is refused where the text is needed.

---

## 31. Smaller points found while moving the old tests

- **`same` on two definitions whose fields are not known.** `f` and `g` both
  `{ x: Rational, value: x + 1 }`: section 1 says two things with the same definition are the
  same thing; section 10 says `same` compares field by field, and the fields are not known.
  Is `(same & { a: f, b: g }).value` true, or does it not build?
- **Numbers with exponents** (`2.5e-3`) are not in the book, and nothing says what an exact
  number too large for a float becomes when it meets one.
- **`format`:** which codes beyond `{}`, `{:?}`, width, alignment, precision are allowed
  (`{:x}`, `{:+05}`)?
- **A Rust function that returns a list** gives the runtime's list type, while list inputs and
  outputs are `graph_std::VecList`: two Rust list types at the edge (to be unified; not a book
  question, noted so it is not lost).

---

## 32. Section 13 details

- **The name of a worked-out constant.** The book writes what is left of `pace` with a constant
  named `km_per_h`. The compiler cannot make that name up; built: named by where it sits
  (`pace_speed_unit`). A known struct that is the value of a name in the program is written by
  that name (`unit: kilometre`).
- **How `given` is written.** "What is left of `given` is its value": built as the whole value
  written out; it could also be `pace & { … }` with the inputs.
- **What "waiting" covers in the REPL.** A value worked out in the language from a set whose
  store is your own Rust type (`level.y` where `level` is a `Reading` kept by your type): built
  as answered normally; only names that need the Rust directly are shown as waiting.

---

## 33. The library written in the language: four points

- **A name for "every struct".** To write `keys` in the language, the library needed a
  definition that every struct meets; it is called `Struct` (`Struct: { fields: Finite, keys:
  [k for [k, _] in fields] }`). The book has no such name (`{}` cannot be defined by a
  statement). Keep `Struct`, choose another name, or keep `keys` provided?
- **Empty separators.** As written in the language, `split` with an empty `by` and `replace`
  with an empty `this` give `never`; Rust (used when the text arrives while the program runs)
  gives the characters, or inserts between them. Should the written definition do what Rust
  does, or should the run-time version refuse too?
- **Helper fields are visible.** The written `join`, `split`, `replace` and `same` need helper
  fields (`sep`, `tail`, …), because inside braces `{ by: by }` would be the field mentioning
  itself. A program can read them, and they appear in `fields`. Accept that, or add a way to
  keep a field private?
- **Fields of numbers and texts** (`abs`, `trim`, …) stay provided: a field written in the
  language cannot name the value it belongs to (a number is not a struct), so `abs` cannot be
  written as a `match` on itself.

---

## 34. Regex and `is` details

- **A regex asked about a known non-text.** `3 is r"a"` gives `false` (as a bound gives "not in
  it"). The book says a regex "asks only about something known to be a text": should a known
  number be refused instead?
- **`x is y` where `y` makes a new name** (not a top-level name) is always `true` under Rust's
  rule. Surprising; refuse it?
- **Patterns with `&` or `|` after `is`** need parentheses: `x is (0 | 1)`, because `is` binds as
  the comparisons do and `|`, `&` bind more loosely. Confirm.
- **Regex features that automata cannot handle** (`\b`, look-around): the compiler cannot decide
  overlap or coverage, so such arms need a default arm. Keep, or refuse those features?
- **The Rust name of an enum for an output that is a value or some tags**: built as the program's
  name for the set when it has one, otherwise the runner's name plus the field's.

---

## 35. A struct with some fields known and some arriving while the program runs (raised by you)

**Decided by you (2026-11-20): "do the dynamic stuff dynamically and the const stuff constly."**
Written into section 10: known fields are worked out when compiling and not stored; only the
names that arrive are kept, in the map's store; a name that arrives and is also a known field
must give the same value, or the result is `NotUnique` (my reading, reusing the existing rule
for two pairs giving one name different values). Also a principle for the generated Rust: write
it so Rust can fold everything known into constants.

`{ unit: "km" } & { [k, v] for [k, v] in incoming }` with `incoming` given by Rust: as a set it is
clear (structs whose `unit` is `"km"`, plus the fields that came in). But it has no Rust form in
the book. The obvious one is a generated struct for the known fields plus a map of the others
(`struct Thing { unit: …, extra: HashMapStore<String, f64> }`). To settle: if a name that arrives
equals a known field (`"unit"` in `incoming`), is the result `NotUnique`, or `never`? Can the
store of the extra part be fixed with `extern` separately? Or should mixing not be allowed (keep
the map in a field of its own)?

Note: a plain map whose names arrive while the program runs (section 10's `rates`) is built
(2026-11-27, checked while building `OrderedMap`; the evaluator's `book/maps.rs` and the
generated Rust had it since round 7): `{ k: v for [k, v] in incoming }` is the map or
`NotUnique`, read with `get`, walked, counted, matched against a struct; an output of it is a
`graph_std::HashMapStore`. Still not built: a store of your own for a set of maps (`export
Rates = …;`, the book's "Not built yet").

---

## 36. Which sets can be listed?

Section 3 says a set does not remember how it was built (`Int8 | Int16` is the same set as
`Int16`). Section 8 now says a set made with `in` from a list that ends can be listed (walked,
counted) and keeps the order of first appearance. So `in ["a", "b"]` can be walked but `"a" | "b"`,
the same set, cannot, and `(in xs) & Str` loses the ability. Built: only sets made with `in`
can be listed. Options: keep that; or any finite union of known values can be listed (then `5`,
a set of one, could be walked too); or the book says what survives `&`.

Related: a field written `users: in names` holds one member of the set, not the set (a field
holds a value; question 1). To use the set inside a struct, write it where it is used:
`(in names).len`, `"ann" is in names`.


---

## 37. Passing a field down under the same name

Inside braces a field's name means that field, so `comment & { viewer: viewer }` is the field
mentioning itself, not "pass my `viewer` on". In a layered UI (the reactive page case study)
every layer that passes a component down must therefore give it a new name, or reach it by a
path. Options: (a) Rust's shorthand: `{ viewer }` in braces means `viewer:` the `viewer` of the
scope around the braces; (b) keep renaming; (c) another notation for "the outer one".

Related: a computed field holding a component still waiting for a field (like `profile`,
waiting for `user_id`) has no Rust form, so it is left out of a runner's outputs with a note.
Section 12 says every computed field is an output.

---

## 38. Rust's rule for pattern names across included files

A library file uses `n` as a throwaway name in a pattern: `[n for n in nodes]`, or
`match v { n => … }`. A program that includes the library also has a top-level `n: 5;`. Under
Rust's rule (question 20), the library's `n` is now a top-level name, so the pattern becomes the
test "equals 5": the walk keeps only members equal to 5, and the arm stops being the catch-all.
Nothing in the library changed; the program merely chose a common name, and nothing reports it.
Rust avoids this because a library's names live in its own module.

Options: (a) a bare name in a pattern is tested against top-level names of the same file (and
the files it includes) only; (b) `include` without `as` keeps each file's names apart for
patterns; (c) keep it, and library writers prefix their pattern names (what `html.graph` does
now); (d) something else.

---

## 39. A store from another crate (Rust's orphan rule)

`extern Node = graph_html::Node;` asks for a Rust type from another crate to keep the values of
the program's `Node`. A store must implement the library's `Store` trait using types the
compiler generates for this program (how a `Node` is looked at and made). Rust forbids the
user's crate from implementing a trait it does not own for a type it does not own, and
`graph_html` cannot implement it either, since it does not know this program's generated types.
Options: (a) the other crate compiles the same definitions itself and the program reuses its
generated types instead of making its own; (b) the other crate exports those types and the
compiler uses them when an `extern`'d crate has them; (c) keep a conversion written in Rust (what
the reactive page example does now).

---

## 41. Names and sets that mention themselves: three readings to confirm

- **`a: b; b: a;`** Built: both are `never`, so `c: a + 1` does not build ("nothing is worked out
  from itself"). By section 8's reading of sets that mention themselves, the two would instead
  hold every value (no step of a check ever goes wrong). The two answers disagree, which is
  question 9 (is a name that mentions itself a set or one value?).
- **`X: Int32 | X;`** Built by section 8's reading: `X` holds every value, `"s"` included (the
  same situation the book describes for `Pow2: 1 | Pow2 * 2`).
- **An endless list the compiler cannot see fits a set** (`naturals is S` with
  `S: [] | [Int8, ..S]`): built as `false`. Section 8 says such a list "can be narrowed only where
  the compiler sees, from how it is written, that every member fits": should it instead not
  build?

---

## 42. Two decisions from review round 2

- **The sum of an empty list.** At run time `[].sum` gives 0; while compiling, the written
  definition (an empty list has no `sum`) refuses it. Making run time refuse too would break the
  sensor example (`samples.sum` of a window that may be empty) and several tests. Options:
  (a) `[].sum` is 0, written as `{ len: 0, sum: 0 } | …` in the library (this answers the `[].sum`
  point of question 17); (b) refuse, and require a `match` proving the list is not empty first.
  Recommended: (a). **Decided (a)** (branch `eval-gaps-2`, 2026-12-01, under the designer's "take every
  recommended path"): `Empty` says `sum: 0`, so `[].sum` is `0` while compiling as when the
  program runs; `Cons`'s `sum` adds no `0` to a list that has members (`[2.5f64].sum` is the
  `F64` itself). **Amended** (branch `sum-zero-fix`, 2026-12-01, coordinator: the sum of a list
  that may be empty is the zero of its members' own set): a sum starts from the `zero` of what
  is added (`number_zero`, `float_zero` in the library: `0`, `-(0f64)`, `-(0f32)`, IEEE's `-0` being
  the float that adding changes nothing of); a list that may be empty, of members a
  set `M` says (`xs: [F64; _]`, a walk whose members are `F64`s), sums to `M`'s `zero` when
  empty, so `[F64; _]`'s sum is an `F64` and the Rust made is `.sum::<f64>()`. `[]` written
  alone is no set's list, and sums to `0`. The empty list is one value, so `Empty`'s own
  `sum` cannot say which zero: the members' set is read where the list is known only by its
  set (DESIGN_TYPES §7). Whether an empty list should carry its members' set is question 130.
- **How the library's written definitions get their quick Rust versions.** `split`, `join`,
  `replace`, `same` and `get` are written in the language, but when their inputs arrive while
  the program runs, the compiler uses Rust's own versions, found by the definition's name. To do
  that without looking at names, the language would need a way to say "this Rust code answers
  this definition", e.g. `extern split = graph_std::text::Split;`. But the book's stores are
  for sets of values (lists, structs), not for a struct like `split` that is used by giving it
  fields. Options: (a) extend `extern` to such definitions; (b) a table keyed by the definition,
  not its spelling; (c) leave it as it is.

---

## Your answers of 2026-11-21 (being worked on)

- **2:** check nested structs fully, and make it fast. Being built; consequences will be listed.
- **25:** "you decide": the choices described there stand.
- **39:** "it's in Rust so use Rust rules": a store for a type from another crate follows Rust's
  orphan rule (the `Store` implementation lives in a crate that owns the type or the trait).
- **7:** `fields` lists all fields; your idea of metadata on built-in fields (for example `eq`
  marked as an operator) is being analysed.
- All other open questions are being analysed in full (no assumed knowledge, what other
  languages do, consequences, a recommendation), with your comments as input.

---

## 43. A list not known when compiling: `xs: List;`

`xs: List;` (any list at all), `List & { first: 10 }`, or a program's own copy of `List`, end in
"working this out goes too deep": checking the computed `len` of a list that is not known
unfolds `rest.len` without end. Options: (a) the list's store answers `len` (section 10 allows a
store to answer a field); (b) a field asked again of the same definition is answered from what
its statements say (its set), as is already done for a choice made while the program runs;
(c) keep it an error. Related: the design analysis (Part A) recommends no endless values, which
would make `List` and `Finite` the same set and `len` always a whole number.

## 44. Which structs become Rust types that run them?

**Decided by you (2026-11-21): only exported things are visible to Rust.** `export name;` lets
the compiler choose the Rust form; `export Name = rust::Path;` chooses it (the Rust type is the
set's store, so no `store` keyword is needed). What an exported item needs comes with it.
`extern` is now only for Rust items the program does not define. Written into sections 10, 12,
14, 15 and 16.

Section 12: every struct with fields still to give becomes a Rust type that runs it. In the
reactive page (section 15) that makes nine runners — `Page`, and also `Txt`, `Esc`, `AttrHtml`,
`UserProfile`, `Header`, `Sidebar`, `Comment`, `CommentList`, which are only components of
`Page` — about 2,200 lines of generated Rust nothing uses (dropped from the final program by
Rust's linker, but compiled and read). Options: (1) only structs you mark become runners (fits
your answer to question 28 that what crosses to Rust is stated); (2) only structs no other
struct uses (no syntax, but a hidden rule); (3) keep the book as written. Recommended: (1).

---

## Decided 2026-11-27: a condition at the top of a file narrows, as one in braces does (built)

Today a statement whose left side is not a name (a condition, book "Conditions") narrows the
names it mentions inside braces (`Span: { lo: Int32, hi: Int32, lo <= hi: true }`), but at the
top of a file it is only checked: `fib.optim: { memoize: true };` fails with `E-NEVER` ("the
compiler cannot see that the condition … holds") instead of narrowing `fib`. A file is a struct,
so **a top-level condition narrows its names as one in braces does** (the designer: "add it
yes"). `fib.optim.memoize: LRU: { depth: 1000 };` then means `fib: { optim: { memoize: LRU: {
depth: 1000 } } };`, which is what a tuning file wants (CUE `fib: optim: memoize: …`, TOML and
Nix dotted keys). A condition that leaves nothing is still `E-NEVER`.

**Built** (branch `top-conditions`, book "Conditions"). A condition `a.b.c: X` narrows `a`,
in braces and at the top of a file alike, where `a` is a name its own scope writes and is a
struct: one more piece `{ b: { c: X } }` (narrowing `b`, or adding it where `a` has none, so
`App.build.memoize: Memoize;` works), with `X` read where the condition is written (`p.x: x` is the file's `x`, not a field reading
itself). Any other condition is checked as before. Within the existing rules for files, a
condition narrows only its own file's names: a file that includes another cannot add a
piece to an included definition (book, "Files and Rust items"), so a separate tuning file
that *includes* the program does not narrow it (its condition is checked, and "cannot see
that the condition holds" while the setting is open), and an included file cannot see the
names of the one including it. Tuning from a separate file therefore needs its own
decision (question 113).

## Decided 2026-11-27: two copies in one pair of braces must agree

`{ ..a, ..b }`, where `a` and `b` both give a field: both hold, as two pieces of one definition
do, and a clash is an error at the braces naming the field and both copies. The order of the
copies means nothing (no "later wins"). A field written in the braces still replaces a copied
one, as the book says. Override (one side wins) is not an operator: it is a library struct
written over descriptions, which needs complement (the review in
tmp/analysis/set-operations.md proposes `except`, not decided). No infix form: `..` already
means a range, a list's rest and a copy. Not built yet: the book's Copying page needs the rule
and a test.

## Decided 2026-11-21: the "total" design (design analysis, Part A)

You accepted the four rules: (1) an empty value is an error where it is written, read or not;
(2) a struct with an empty field is empty; (3) a name that mentions itself holds only what can be
built in finitely many steps, so there are no endless values; (4) Rust's inputs are checked at
the door for every reason. This settles questions 2, 3, 9, 12, 13, 21 and 41, and most of 43 (a
list's `len` is always a whole number; `Finite` is the same set as `List`). Being written into
the book and built, with a test file per rule.


---

## 45. How does a struct keep something from one pass to the next? (decided 2026-11-25: by narrowing the prelude's `Stateful`; superseded 2026-11-26 by "Events in, events out", after question 56)

**What it is.** A program says what its names are; it never changes anything. Yet a counter
must remember its count between two clicks. Something must link "what the program worked
out the last time" to "what it works out now". Time between two runs is outside the
language (Rust decides when to run it), and a program cannot describe an endless sequence
of states (an endless value has no value, question 41). The question is how a program asks
for memory, and who keeps it.

**Words.** A *pass* is one run of a struct Rust runs: inputs in, outputs out. The *host* is
the Rust program around it.

**Decided (the designer).** One pass is one iteration. A struct that wants memory narrows
the prelude's `Stateful`:

```graph
// prelude, in the section that lists what only the compiler provides (`Self`, question 72):
Stateful: { last: Self | None };          // the pass before of whatever refines this; `None` at the first

// a program
Counter: Stateful: {
    clicks: [Click; _],                                   // the clicks since the pass before
    count:  (run: { update: count_update, start: last.count ?? 0, messages: clicks }).now,
    view:   div: { body: [span: { body: f"{count}" }, ..counter_buttons] },
};
export Counter;
```

- `last` is a field of `Stateful`, read bare inside `Counter`'s braces (the direction of
  `:`, question 49). It is the whole pass before of `Counter` (`Self` there is `Counter`),
  and `None` at the first pass. A field of `None` is `None` (question 54), so `last.count ??
  0` is the count before, or 0 at the first pass. The first value is in the program and may
  read the first inputs.
- **The host feeds back the last pass.** The generator runs an export that is a `Stateful`
  again and again and gives each pass back as `last`. **A struct narrows `last` to what
  it keeps** (decided 2026-11-25): `Counter: Stateful: { last: { count: Count } | None, … }`.
  The host keeps exactly the fields that set names: the counter keeps one number, as an
  `Option` of a Rust struct with only those fields (pay for what you use); that set is also
  the save format, checked on restore; giving them back is one `update` (question 80).
- `last.count` is checked against `Counter`'s own fields, so a misspelt field does not
  build. `last.last.count` is the count two passes back, and keeps one more pass.
- A whole run is tested in the language with the prelude's `run`, the pass as the state:
  `(run: { update: { was: _, message: _, now: Counter: { last: was, clicks: message } },
  start: None, messages: [[Inc, Inc], [Preset: { to: 5 }, Inc]] }).now.count` is 6.
- **Shapes on top, in the prelude.** `Loop: Stateful: { clock: Int64, outside: List, out:
  [Out; _] }` is the whole contract with the host (what arrived, the time, what to do);
  `App` (a reducer with requests), `Machine` (a state machine as data) and `Fields` (a
  handler's fields are the message) are prelude shapes that give a `Loop`, so their users
  never write `Stateful` themselves.
- There is no reserved field name: a field called `next` is an ordinary field.

**The other ways that were studied** (twelve, each on the same four programs: a counter, a
todo list that sends events, a filter with an alarm, a door that locks itself; scored 1 to 5
on magic, purity, runner, automation, clarity, being saved as one value, and laziness; the
study is `analysis/state-case-study.md` of the job folder):

| Way | Total of 35 |
| --- | --- |
| `last` through `Stateful` (decided) | 32 |
| `Loop`: `last` plus one fixed contract with the host | 30 |
| Kept fields: a reserved field `next` says what each kept field will be | 29 |
| State machines as data | 29 |
| Messages in, requests out (Elm's way) | 27 |
| Streams, an event log, signals kept by Rust | 26 each |
| `delay`: the value one pass ago, anywhere | 25 |
| A button holds the new values; requests that wait; actors | 23, 23, 21 |

**What other languages do.**

- *Lustre and Esterel* (flight-control software): a program is a pure step from this
  instant's inputs and the kept state to the outputs and the next state; `pre x` is "x at
  the instant before". `last` is `pre` of a whole struct.
- *Elm*: `update: msg -> model -> model`, with the runtime keeping the model; the whole
  program's model is one plain value. `last` is the model, and `App` is Elm's shape.
- *Cycle.js*: `main(sources) -> sinks`, with drivers doing the effects: `Loop`'s contract.
- *Mealy machines, game loops*: the next state from the state and the input, run by a loop
  outside.
- *Excel, signals libraries (Solid, Incremental)*: state is the inputs the outside keeps;
  nothing in the program says what is remembered.

**Options and their consequences.**

- **(a) A reserved field `next`** (kept fields; built first): short, and the generator knows
  the kept fields at once, but the link "next becomes current" is a rule tied to the
  spelling `next`, which CLAUDE.md forbids, and the first value comes from Rust.
- **(b) Say it on the export line** (`export counter keeps count from new_count;`): no magic
  field, but a second language of export lines, and parts with memory cannot be written.
- **(c) `Stateful` with `last`** (decided): one provided name, `Self`, listed with the other
  things only the compiler provides; `Stateful` is one ordinary prelude line; a struct opts in
  where a reader sees it. Cost: a reader must know that `last` comes from `Stateful`; a part
  with its own memory gets it from its parent in one line (`avg: Smoothed: { last:
  ^last.avg, … }`).
- **(d) `delay`, a provided "one pass ago" anywhere**: lets a part hide its own state, at
  the price of the most magic and an exception to the rule about a name that mentions
  itself.

**Why (c).** The best total of the study (32 of 35), the clearest to read (5), and the
whole state is one plain value: send the pass before, cut down to the fields read through
`last`, and give it back on any machine. Every `next` program becomes a `last` program line
by line (`next: { avg: smooth }` becomes `avg: before + (reading - before) * 0.25` with
`before: last.avg ?? 0.float`).

**Left to settle while building.** Whether a pass takes one outside event or all that are
waiting (`outside` as a list allows both); the kinds of `Out` the host carries out (draw,
send, store, alert, wake); how a host avoids comparing the old page with the new (the
generated struct knows which outputs were forgotten); how a page gives a click to a `Loop`
inside another.

## Decided 2026-11-21: names and scopes (design analysis, Part B)

Accepted: `^name` (the `name` the nearest one hides) and Rust's shorthand `{ x }` (Q37); a field
brought by `:` from the definition it refines is a name inside the braces (Q19, question 49); pieces narrow a copied
field, as built (Q4); the left of `:` is a pattern and a condition binds nothing; `..` copies
conditions too (Q5); each included file is its own scope (Q38); `^b` in a pattern means the set
`b` already is, and an unused pattern name that hides another is refused (Q40, refining Q20);
the library's helper fields go (Q33), and the value being defined is named by a name of its
own, `Room: r: { … }` (question 72). Being written into the book and
built, with tests per rule.

## Decided 2026-11-21: lists' two shapes (Q6) and stores (Q18)

- **Q6: option (c).** `Empty: { len: 0 }; Cons: { first: _, rest: List, len: rest.len + 1 };
  List: Empty | Cons;`. A list written out by hand names its shape at each level.
- **Q18:** any definition, not only `List`, gets a store trait generated from what it lets you
  look at, so any shape (a `Tree`, …) can have a specialised store of your own; every library
  store is generic over an allocator (Rust's `Allocator` trait, through the `allocator-api2`
  crate until std's is stable), with the global allocator as default. Also taken as
  recommended: looking (`rest`, a position) never copies, only keeping in another set's store
  does; `export List = graph_std::VecList<_>;` with `_` for the members' store.

## Decided 2026-11-21: `repr` and `display` (Q14, Q27)

You left it to me, with: "repr should by default show … a shallow view of the potentially
infinite structure, intelligently … python has the same issue but it works still." Decided:
`repr` exists on every value by default, a shallow and bounded view (data fields only, nesting
cut to `{…}`/`[…]` after a few levels, long lists and texts shortened with a count, sets and
values not known shown as their set); a struct may give its own. `display` is opt-in (numbers,
texts, Bools have it; a struct only when it gives it; `{}` of a struct without it does not
build). Being worked into the Q7 analysis (which decides data vs behaviour fields), then built.

## Decided 2026-11-21: iteration and reflection (Q7) and the default view

No iteration protocol: `for` walks lists only, always written out (`for x in bag.items`,
`for u in users.members`); `items`, `members` and the like are ordinary data fields (you: "for x
in should be explicit, and the items/members should just be data"). A set made from a list keeps
its members as a data field `.members`. `fields` lists everything; `keys` goes; `data` is every
field except those that back notation (`add`, `sub`, `mul`, `div`, `rem`, `eq`, `cmp`, `repr`,
`display`). `..xs` may stand anywhere in brackets. The default view (for `{:?}` when a struct
gives no `repr`, and in the REPL) shows data fields only, expanding one depth at a time,
breadth-first, within a size budget; `{:#?}` writes everything; `display` is opt-in. Being built.
Also decided: iteration helpers are ordinary list fields written in the library, chainable
(`thing.items.sorted.enumerated`): `enumerated` (`[[i, x], …]`), `pairs` (neighbours), and a
library struct `zip`; mapping and filtering stay `for`, and a `for` in braces builds a map from
pairs. Queued.

## 46. May a `match` leave values out? (decided 2026-11-21)

The REPL session's change let a `match` whose arms miss some values mean "no value here"
(`never`) instead of being refused. The review (DESIGN_ANALYSIS.md, Question 46, now taken out;
full runs in tmp/analysis/F-match.md) found that a forgotten arm then builds silently, values
from Rust are never checked at compile time, and the exemption for operator-named fields is a
special case covering an older emptiness bug.

**Decided: option C.** The arms of a `match` must cover everything the value is known to be,
counting the struct's own conditions (`n > 0: true`); otherwise `E-MATCH` at the `match`, naming
what is not covered where the compiler can find it (a value, a range left over such as `< 0`,
or a text no regex arm matches). A value known while compiling needs only the arm it fits. To
leave values out, narrow the input (`n: Int32 & > 0`) or write `_ => never`. The list of exempt
operator names goes, replaced by one rule: a field holding a struct with open fields of its own
(an operator's `left` and `right`) is empty only when no choice of those fields gives a value;
what it says only about its own open fields narrows it, not its owner. Built, with the bugs found
along the way: two partial arms losing "or nothing", kept fields never checked after `new`, an
exported struct with a regex door test generating nothing, a door's `Mismatch` pointing at the
start of the statement, and an operator's error naming a field `value` the program never wrote.
(Part 2 of the recommendation, "operators end with `_ => NotMine` or `_ => never`", is replaced
by question 47.)

## 47. How does `a * b` find its meaning? (`NotMine` removed, decided 2026-11-21; implementations as one program-wide union, proposed 2026-11-25, queued)

After question 46, every operator ended with `_ => NotMine`, a tag whose only job was to say "I
am not a value"; a mistyped tag in its place became an answer, and the error for a pair no side
knows could not say who declined (analysis: tmp/analysis/G-notmine.md).

**Decided: option G.** The tag `NotMine` is removed from the language. An operator ends with
`_ => never` for the pairs it does not know, and `a * b` is short for

```
((a.mul | b.mul) & { left: a, right: b }).value
```

(the same for every operator and comparison). A side whose operator has no value for the pair is
an empty struct for it, and an empty part of `|` leaves nothing; neither side gives `never`; when
both sides have the same operator it is one (section 1). Two different types that both answer
one pair give either answer, `x | y` (accepted, and said in the book). "No one may combine these"
can no longer be written: the only other side ever asked is the other operand's own type. The
error for a pair no side has a value for names the pair and the arm each side reached:
`` `r` has no value: neither side's `mul` has a value for [DegreesC, Metres] (Quantity's `mul`
reaches `_ => never` on line 67) ``. Built; the generated Rust of the case studies is unchanged.

### Proposed: an operator's implementations as one program-wide union

**What it is.** Above, `a * b` reads the field `mul` of each operand, so an operator's
meaning is spread over the definitions of the values it works on: a number's `add` is in
the prelude, a `Vec2`'s in the `Vec2` definition. The proposal: each operator is one
definition, a union of arms, and a file adds an arm for its own types by widening it.

```graph
// prelude
add: { left: Rational, right: Rational, value: … }
   | { left: Float64,  right: Float64,  value: … }
   | …;
// a + b   stands for   (add: { left: a, right: b }).value

// vectors.graph
Vec2: { x: Float64, y: Float64 };
add: ^add | { left: Vec2, right: Vec2, value: Vec2: { x: left.x + right.x, y: left.y + right.y } };
mul: ^mul | { left: Float64, right: Vec2, value: Vec2: { x: left * right.x, y: left * right.y } };

// anywhere in the program, the prelude's `sum` included:
total: [v1, v2, v3].sum;          // finds the Vec2 arm
```

Narrowing the union by `{ left: a, right: b }` keeps the arms whose `left` and `right` fit,
so the arm for the operands' sets is chosen by the language's ordinary rule.

**Why `^` is needed.** A statement about an included name makes a new name in the file
that hides the included one (book, [Where a name is looked
for](book/src/names/where-a-name-is-looked-for.md)). So `add: { left: Vec2, … }` alone
would replace `+` for this file, and `add: add | { … }` would be a name that mentions
itself, which builds nothing (question 41). `^add` is "the `add` the nearest one hides"
(question 37): `add: ^add | { … }` says "the included `add`, and one more arm".

**The three rules it needs.**

1. **A file widening an included definition extends it for the whole program.** Otherwise
   the prelude's `sum`, which writes `+` and does not include `vectors.graph`, would never
   find the `Vec2` arm. This is a new rule of the core, against "each included file is its
   own scope" (question 38), so it must be stated for every name, not for operators, and it
   should apply only to definitions that say they may be widened: a file widening `Bool`
   with its own tag would break every `match` on a Bool. The prelude would mark the operator
   unions as open to widening by narrowing a prelude shape (say `Extensible`), not by their
   spelling.
2. **An orphan rule.** An arm must involve a set the widening file defines (`Vec2` above),
   so two unrelated libraries cannot both give `Int32 + Str` a meaning.
3. **Overlap is an error.** Two arms whose `left` and `right` sets meet are refused where
   the second is written, naming both, rather than giving "either answer" at a use (today's
   `x | y` rule above).

**What other languages do.**

- *Rust*: one trait per operator (`std::ops::Add`), implemented anywhere for any pair, under
  the orphan rule (the crate must own the trait or the type) and coherence (two
  implementations that overlap are refused). This proposal is that design.
- *Haskell*: type classes; orphan instances are allowed with a warning, overlapping ones
  only with an extension.
- *Julia*: multiple dispatch; any file adds a method to a generic `+`; "type piracy" (a
  method on types you do not own) is the known hazard, and ambiguities are found when the
  program runs.
- *Swift, Scala*: protocol conformances and `given` instances can be added retroactively,
  for the whole program.
- *C++*: operator overloads found by argument-dependent lookup, from the operands' own
  namespaces: closest to the field model above.

**Options and their consequences.**

- **(a) Operators as fields of the values** (built, above). A type says its own operators
  in its own definition; either side may answer, so `2 * v` works through `Vec2`'s `mul`.
  But values carry behaviour fields: walks, `data`, `by_fields` and `Closed` must tell
  them from data with a hand-kept list (`notation`).
- **(b) One program-wide union per operator** (proposed). Values hold only data; every
  meaning of `+` is in one definition a tool can list; overlap is found where it is written;
  the Rust is one `impl Add` per arm. Cost: a rule that a file can widen a definition for the
  whole program, and its two guards; families (question 73), which today read "values that
  have an `add`", are rewritten as "sets that have an arm in `add`".
- **(c) The union scoped to the file and its includers** (as programs add operator tokens,
  syntax question J): no program-wide rule, but generic code in the prelude never sees a
  program's arms, which is what operators are for.

**Recommendation: (b), with the three rules, and as the only model:** not beside the field
model, which it replaces, and after "everything is a struct" is built, since both rewrite
the prelude's operators.

## 48. How is a set of lists written: length, members, repeating groups? (decided 2026-11-22)

The book wrote "any number of `Int32`s" as `[Int32 for _ in Finite]`: a walk over a set of
lists, used to describe one. It reads oddly, says nothing but "each member is an `Int32`",
and has no way to say a repeating group (`Int32, Int64, Int8`, again and again), a suffix after
a repeat, or a length that is a multiple of 3. Combining such sets also went wrong:
`X: Ints & Triples` was `E-DEPTH`, `List & { len: 3 }` was a set whose `len` the compiler could
not see had a value (an older build used more than 1 GB on it in the REPL), and
`Ints & { len: <= 2 }` did not hold `[1, 2]` (analyses: tmp/analysis/L-lists-A.md and
L-lists-B.md, which agree).

**Decided.**

1. **`[items; n]`**: the group `items` written out `n` times. `[items; 0]` is `[]`, and
   `[items; _]` is the unnamed set `R: [] | [items, ..R];`, so "a name that mentions itself is
   the only way anything is repeated" stays true. `n` is an ordinary pattern for a whole
   number and counts copies of the group: `_`, `3`, `>= 1 & <= 16`, `in [2, 4, 8]`, a name, or
   another field (`{ count: UInt8, body: [UInt8; count] }`). In value position `[0; 4]` is
   `[0, 0, 0, 0]`. Each copy is as if typed out: `[Int32; 3]` is three `Int32`s that may differ.
2. **`..` of a set of lists may stand anywhere in brackets**, patterns included:
   `[Header, ..[Int32, Int64, Int8; _], Checksum]`, `[first, ..middle, last]`. A pattern that
   makes names must fit in one way only (a name holds one value).
3. **The model**: a set of lists is a regular language over member sets, with what is known of
   `len`. `&` is the product of the automata, labels combined with `&`. Emptiness, overlap and
   inclusion are exact for counts that repeat from some point on (ranges, finite sets, and `&`
   and `|` of these); for other counts known values are checked exactly and set against set
   may answer "cannot tell", under the rule the book already has. The run-time check is the
   same automaton, in one pass.
4. **`[T for _ in Finite]` stays valid** but is no longer the idiom: the book, library,
   examples, tour and tests write `[T; _]`, and `[_ for _ in Finite]` is `List`. `Finite` is
   removed from the library and the book.
5. **The Rust form follows the shape as written**: `[T; _]` is `Vec<T>`, `[T; 3]` is `[T; 3]`,
   `[Str, Int32]` a tuple, `[A, B, C; _]` a `Vec<(A, B, C)>` (or of a generated struct),
   prefix and suffix a struct of the parts, `[A | B; _]` a `Vec` of an `enum`, `[A; _] | [B; _]`
   an `enum` of `Vec`s, a bounded count the existing fixed-capacity store where one fits; what
   the Rust type cannot carry is tested at the door. `export Name = …` still chooses.
6. **Vary or uniform needs nothing new**: `[Int32 | Str; _]` varies per member,
   `[Int32; _] | [Str; _]` is one kind for the whole list, `{ k: Int32, xs: [k; _] }` one value.

**Built**: the syntax (`ExprKind::Repeat`, `ExprKind::Concat`, `PatternKind::Seq`); the
automaton (`book/auto.rs`) and where `&`, fits, disjointness and inclusion hand sets of lists to
it (`book/listsets.rs`); taking apart with `..` before the end (a known list, one way only);
the three bugs above, with regression tests (`tests/sections/s04_lists.rs`); `Finite` gone;
the book's sections 4, 7, 8, 10, 12 and 16; the tour. A list of one member set crosses to Rust
as before (`[T; _]` a `VecList`, `[T; <= 64]` the same with a door test or the pool named for
it).

**Then built (2026-11-22, second round)**: the Rust forms of point 5 for values Rust gives:
`[Str, Int32]` is a tuple, `[T; 3]` an array (`Desc::Array`, `Repr::Array`), `[A, B; _]` a
`VecList<(A, B)>` whose flat `len` is the groups times two, `[Header, ..[A, B; _], Checksum]`
a tuple `(Header, VecList<(A, B)>, Checksum)` read and taken apart part by part; each member,
each group and the number of groups is tested where Rust gives it. A list from Rust is tested
against a set made of parts by the same automaton, made deterministic over the classes of
members and run in one pass (`EachKind::Dfa`); a test that depends only on the length reads
the length. Tests: `crates/graph/tests/list_forms_rust.rs`; target:
`crates/graph-codegen/tests/targets/lists.rs` (generated 1.23 times its lines).

**Third round (2026-11-22)**: a list of known length the program works out reaches Rust as
an array when its members have one Rust type, a tuple otherwise, and a known one as a constant
(`pub const primes: [i32; 4] = [2, 3, 5, 7];`, `pub const pair: (&str, i32)`); a list kept by a
store named for it keeps that store. `[first, ..middle, last]` takes apart a list that
arrives in one `Vec`: the members before `..` read from the front, those after from the end,
the middle a part of the list (its `len` worked out without making it), where the list is
long enough (a test in an arm; a name that may be empty elsewhere). The `len` of a `Vec` of
groups is in the narrowest type its count allows (`[A, B; <= 3]` is an `i32`), and a door
test no longer repeats a bound its Rust type keeps.

**Fourth round**: a list of several parts of any length given by Rust
(`[..[Int32; _], Str, ..[Str, Bool; <= 2]]`) is a tuple of its members and a `VecList` per
repeat, each part tested where Rust gives it, its `len` the sum of the parts', and taken apart
part by part (`[..a, s, ..b]: xs`).

**Fifth round (2026-11-22)**: a choice of values of different Rust types has a store of its own,
an `enum` with a variant for each kind of value named for its type and one for each tag
(`Int32 | Str | None` is `enum { Int32(i32), Str(String), None }`; one kind of value with tags
keeps `Value(T)`); `[A | B; _]` is a `VecList` of it, and `[A; _] | [B; _]` an `enum` of
`VecList`s, `{ Int32(VecList<i32>), Str(VecList<String>) }`. The evaluator sees a value of one
of some sets of lists as a choice, made as the program runs, of a list of each set
(`TagIs(x, Alt(i))`, the set kept in `Cx::alt_descs`); the empty list is in both, Rust may
give it as either variant, and one the program gives is in the first. A `match` on such a value
is a Rust `match` on the `enum`, the variant's value bound in its arm; the door tests the
variant given against its own set. Tests: `crates/graph/tests/list_forms_rust.rs`; target:
`crates/graph-codegen/tests/targets/choices.rs` (generated 1.19 times its lines).

**Still to build** (refused, never silently): a list the program writes out given to Rust as one
of some sets of lists; walking one with `for`; a choice of sets of lists made of parts, or of two
sets Rust keeps alike (`[Int32 & > 0; _] | [Int32 & < 0; _]`); and a count written by
arithmetic (`Even: 0 | Even + 2`), which waits for sets built from themselves by arithmetic
(section 16). A `for` with two `in` parts
over a set of lists (`[m for _ in List, m in [A, B]]`) stays `E-UNSUPPORTED`; `[A, B; _]` says
it.

---

## Questions from the review against other languages (2026-11-22)

Questions 49 to 57 come from comparing the book and the compiler with the languages that met
the same problems (CUE, Dhall, Nix, Jsonnet, Prolog and Mercury, MiniZinc, Elm, Haskell, OCaml,
Rust, Zig, TypeScript, Idris, Lean, Koka, Unison, Lustre, F#, spreadsheets). Each is a decision
that defines the language rather than a gap in the text, and each is open: nothing was built
for any of them. The small things the comparison turned up that needed no decision were fixed
(error messages, three text tests in the library, the book's layout); they are in the
implementation log's commits of this date. In the order I would settle them: 49 and 53 change
what programs build, so earlier is cheaper; 50, 51, 52 and 54 are mostly sentences the book
lacks; 55 and 56 are one model seen from two sides; 57 can wait for the first outside library.

## 49. Does a struct say all of its fields, or only some, and which way does `:` narrow? (decided: open by default, closedness by `Closed`, option R, 2026-11-24; `:` is directional, 2026-11-25)

**Decided (the designer): option R of the study** (`analysis/open-vs-closed.md`): "a trick
using map comprehensions to define a `:` Only users can use". Structs stay open, as the book
says ("A struct says what is known about its fields, and nothing about any others").
Closedness is not part of the core: it is a prelude definition, `Closed`, written with a rule
over names, that a struct is narrowed by to say "these fields and no others".

**The final form.**

```graph
// prelude.graph
Closed: { fields: {}, names: [n for n: _ in fields],
    value: fields: { k: match k { in names => _, _ => never } for k in Str },
};

// a program
Point: (Closed: { fields: { x: Int32, y: Int32 } }).value;
p: Point: { x: 1, yy: 2 };
```

```text
error[E-NEVER]: `p` is given a field `yy`, and `Point` has no field of that name
 --> 2:19
  = because: `Closed` (prelude) says there is no member named `yy`
  = because: its fields are `x`, `y`
  = help: did you mean `y`?
```

The names are written once (read from `fields` by a walk); the error is at the field where it
is given, in a list member (`ps[1]`), a component or a struct inside a struct alike. Book:
[Saying a struct has no other fields](book/src/structs/saying-a-struct-has-no-other-fields.md).

### `:` has a direction (decided by the designer, 2026-11-25)

**What it is.** `A: B` narrows `A` by `B`. The question is whether the two sides are equal
partners (the values in both, whichever side says what), or whether `B` is a refinement of
`A`: it may say more about `A`, but not contradict it, and inside `B`'s braces `A`'s fields
are known.

**The programs that show it.**

```graph
Room:    { w: Int32, h: Int32, area: w * h };
kitchen: Room: { w: 3, h: 4 };                 // fine: 3 and 4 are Int32s
hall:    Room: { w: "wide" };                  // `w` is an Int32, and "wide" is not one
lab:     Room: { w: Int };                     // wider than what `Room` allows for `w`
loft:    Room: { depth: 2 };                   // a field `Room` does not write
Point:   (Closed: { fields: { x: Int32, y: Int32 } }).value;
p:       Point: { x: 1, yy: 2 };               // a field a closed struct does not have

Stateful: { last: Self | None };              // question 45
Counter:  Stateful: { clicks: [Inc; _], count: (last.count ?? 0) + clicks.len };
save:     Button: { ..button_defaults, color: "primary" };   // question 64
```

Read with two equal sides, `hall` is the empty set, so the error appears where `hall` is
used, as "this has no value", without saying which field was wrong; `lab` is the same as
`Room`, and the writer's belief that `w` may be any whole number is silently dropped; the
braces of `Counter` cannot read `last`, because "the two sides of `:` do not see each other's
fields" (as the book said), so they would have to write `last: _` to mention it.

**Decided: in `A: B`, `B` refines `A`.**

1. **A field `A` defines may only be narrowed by `B`.** Where `B` writes a set for it that
   is not inside `A`'s (another kind of value: `hall`; or wider: `lab`), that is an error at
   that line, naming the field, what `A` allows and what was written.
2. **`B` may add fields `A` does not define**, because structs are open (`loft` is a `Room`
   that also has a `depth`). If `A` is closed with `Closed`, an added field is an error with
   "did you mean" (`p`: "`Point` has no field `yy`: did you mean `y`?").
3. **Inside `B`'s braces, `A`'s fields are names.** `last` in `Counter`'s braces is
   `Stateful`'s field, read bare, with no `last: _`. There is no `self` (question 72).

Two things keep their present meaning:

- **Several statements about one name stay symmetric with each other.** `a: Int32; a: > 0;
  a: 3;` are pieces of one definition (book, [Saying it in
  pieces](book/src/names/saying-it-in-pieces.md)); none of them refines another, and their
  order does not matter. Only the `:` inside one statement has a direction. A chain `a:
  Int32: > 0: 3` reads left to right: each set refines what is before it.
- **`..thing` fills the fields not written** in the same braces, as now: a field written
  beside `..` replaces the copied one. It is Rust's struct update (`Button { color: Primary,
  ..defaults }`). With `:` the result is also checked: in `save` above, `..button_defaults`
  fills `size` and `look`, `color: "primary"` replaces the usual colour, and `Button:`
  checks every field against `Button`. This answers question 64.

**What other languages do.**

- *CUE* (the closest relative): `&` is unification and fully symmetric; definitions
  (`#Room`) are closed, and a field they do not allow is an error, "field not allowed".
- *Rust*: struct update syntax (`..base`) fills the rest from a value of the same type, and
  the struct's type checks every field. Traits: an `impl` may not change a method's
  signature, only give a body.
- *Java, Kotlin, Scala*: a subclass may narrow a method's result type (covariance) and add
  members, never widen what the parent promises; Scala's refinement types (`A { type T <:
  X }`) narrow a member and must stay inside its bound.
- *TypeScript*: `satisfies T` checks a value against a type without changing it; an object
  written where a type is expected may not have fields the type lacks (excess property
  check).
- *Jsonnet, Nix*: `+` and `//` are directional, but the right side replaces fields rather
  than narrowing them, so a base's promise can be broken from outside.
- *Dhall*: record completion `T::{ field = … }` fills from `T.default` and checks against
  `T.Type`: the closest to `Button: { ..button_defaults, … }`.

**Options that were weighed.**

- **(a) Two equal sides** (what the book said). Simple to state ("`:` does not care about
  order"), but a contradiction is an empty set found later, a wider set is silently ignored,
  and the braces cannot read the fields they refine.
- **(b) `B` refines `A`, and may add fields to an open `A`** (decided). Errors at the line,
  the braces read `A`'s fields, and opening or closing a struct (`Closed`) decides whether
  adding is allowed.
- **(c) The strict one-way rule: `B` may name only `A`'s fields.** Every narrowing is then a
  closed one; `Point: { name: Str }` (section 3's "the Points that also have a name") would
  be refused, which goes against open structs.

**Consequences.** The set a statement describes is the same as under (a) wherever (a) gave
a value: `kitchen` is the same set either way. What changes is what is refused, and where: a
contradiction or a widening is an error at its line instead of an empty value further on.
`A: B` and `B: A` are no longer the same thing to write, though when both build they are the
same set. Rust code is unchanged.

**What "wider" means for a bound (settled when building).** `Room: { w: > 0 }` stays a
narrowing, though `> 0` is not inside `Int32` taken alone (it has fractions and very large
numbers): `B`'s set is read inside `A`'s. It is refused when nothing is left (another kind
of value, as `hall`), or when it holds every member of `A`'s set and more (written wider
than `A` allows, as `lab`: the writer expects values `A` refuses). A bound that cuts `A`'s
set (`> 0`) is a narrowing, and a set equal to `A`'s (restating `w: Int32`) is allowed. A
value, one not known yet included (`unit: u` with `u` some `Unit`), is never wider: it fits,
or is tested where it is given. `x: _` is wider than any set but `_`, so the old way of
mentioning a field of the other side (`number_type: _`) is now refused, with the help
"leave `number_type` out".

### Built (2026-11-25)

- **The check (rule 1)** is in the core, with no rule about any name: a struct value made by
  `A: B` keeps which of its pieces came from which side (`val.rs`, `Refine`; kept through
  every later `:`, `sets.rs`, `meet`), and where a field is worked out, what `B`'s pieces
  say of it is compared with what `A`'s say (`eval.rs`, `field_statements`,
  `check_refine`). So the check costs nothing for a field nobody works out, and every field
  of every name is worked out when the program is checked: the compiler and the evaluator
  give the same error. It is `E-NARROW`, at the field written in the braces (at the `:`
  when `B` is a name), naming `A`, the field, and both sets:

  ```text
  error[E-NARROW]: `Room` says `w` is `Int32`, and `"wide"` is not in it: `:` narrows what is on its left, and nothing would be left
    = because: `Room: { … }` refines `Room`: what is on the right may only narrow `w`
  error[E-NARROW]: `Room` says `w` is `Int32`, and `Int` is wider: `:` narrows what is on its left, and may not widen it
    = help: write a set inside `Int32`, or leave `w` out to keep `Int32`
  error[E-NARROW]: `{ w: 3, h: 4 }` says `w` is `3`, and `Int32` is wider: …
    = help: the wider set comes first: `Room: { w: 3, h: 4 }`
  ```

- **Names (rule 3).** The braces on the right of a `:` are read in a scope that has the
  left's fields (`val.rs`, `Frame::Refined`; `eval.rs`, `refined_env`, `meaning`): each is
  the field of the value the braces describe, so it is in every struct written inside them
  too. A field the braces write hides one of the left of the same spelling; `^name` skips
  the pair as one. **One consequence to know:** a field of the left also hides a name
  outside. `(format: { text: "{}", with: [value] })` inside a struct with a field `value`
  now reads `format`'s own `value`; the outer one is `^value`. One program had to change
  for it (`Above5`'s `repr`), and the prelude's `replace` now names its value (`replace: r:
  { … (split: { text: r.text, … }) … }`), since its `text` is hidden by `join`'s.
- **Pieces stay symmetric (rule 4)**: statements about one name are met with no direction,
  and a field another statement's `:` brings is not a name in these braces.
- **`..` with `:` (rule 5)** needs nothing of its own: the copied fields are pieces of the
  braces on the right, and are checked as the written ones are.
- **`Closed` (rule 2)** works as before: an added field is refused where it is given, with
  "did you mean". Its `fields`/`.value` form cannot be made shorter by the direction: see
  below.
- **The one slip that is not refused**, a misspelt field added to an open struct (`k: Room:
  { widht: 3, h: 4 }`), gets a warning, `W-UNUSED`: "`widht` is added to `Room`, and
  nothing reads it", with "did you mean `w`?" (the nearest field of `Room` the braces do not
  give). "Nothing reads it" is decided from what the program reads as the evaluator works it
  out (a name used, a field read with `.`, by its name in braces, by a pattern, by a walk,
  and whatever an export holds), never from spelling (`unused.rs`). It is measured only in a
  file that exports something, and only for fields added to a struct of the program's own
  file: a library's element walks the attributes it is given, and the page's runtime reads a
  component's `key`, where the compiler does not see it. Fields of other structs are not
  measured: a value handed to Rust or to the page's runtime is read where the compiler
  cannot see it; nor are top-level names, since every file is also a notebook whose names
  are shown or asked about there (book, [Warnings](book/src/left/when-a-program-does-not-build.md#warnings)).
  **Open, for you:** a top-level name nothing reads could be warned about too, if the
  notebook's rule for what is shown (the last statement of a cell, written without its `;`)
  became part of the language, so the compiler sees it; today it is the notebook's reading
  of the layout. A deliberately unread field has no way to say so: the cleanest would be to
  read it (`_: x.f`) or to give it to the left's definition, rather than a spelling rule.

**How many programs had to change.** The book's law that "the order of narrowers does not
change what the chain holds" and "the two sides of `:` do not see each other's fields" are
rewritten ([Combining](book/src/set-operations/combining.md), [Narrowing](book/src/set-operations/narrowing.md),
[Copying](book/src/set-operations/copying.md), [Saying it in pieces](book/src/names/saying-it-in-pieces.md),
[Where a name is looked for](book/src/names/where-a-name-is-looked-for.md), [Saying a struct
has no other fields](book/src/structs/saying-a-struct-has-no-other-fields.md), [When a
program does not build](book/src/left/when-a-program-does-not-build.md)). Programs: the
`view: _` mentions of `Fields`, `Reducer` and `EventLog` in `html.graph` (and its README),
the book's `Rectangle` (`..Shape` and `number_type: _` no longer needed), the prelude's
`replace`, and the tests that expected a contradiction on the right of `:` to give `never`
(now `E-NARROW`) or a name of the left to be unseen.

**Why `fields` is a field of `Closed`, and not `Point: Closed: { x: Int32, y: Int32 }`.** The
shorter form would have `Closed` walk the value it narrows (`Closed: s: { k: never for k in …
[n for n: _ in s] }`). That has a meaning, and the meaning is useless: a walk of the value
sees the value after all narrowing (question 72), so in `p: Point: { x: 1, yy: 2 }` it
finds `yy` among its fields, and the rule allows it. The direction of `:` does not change
this: it orders what may be said about a field, not what fields the value has. Nothing inside a set can tell the
fields of its definition from the fields given later. So the allowed names must be held
apart from the value they are about: `fields`, a field of its own, with `value` as the result,
the way every prelude struct gives an answer (`(join: { … }).text`). A shorter form for
closed structs waits for question 59 and for the proposed `shape` (types as data, second
part), which can read the fields a definition writes.

**What the evaluator needed (three general changes, no rule about the name `Closed`).**
1. *A rule's names may be any set of texts that cannot be listed*, not only `Str` or a
   regex: `Str` or a regex narrowed by comparisons with texts (`!= "x"`) or a test with its
   subject left out. `{ k: never for k in Str: != "x": != "y" }` is a rule about every name
   but these; it was refused with `E-NOT-LIST` (`rules.rs`, `names_that_cannot_be_listed`).
   `Closed` itself does not use this: see below.
2. *A rule that says a name is `never` says there is no field of that name.* Reading such a
   name is the usual `E-NO-FIELD` ("nothing says `p` has a field `zz`"), not an empty value;
   so `==`, `repr` and `display` of a struct under `Closed` behave as without it (`eval.rs`,
   `field`). A field given that such a rule refuses gets its own message, at the field, with
   the program's definition that holds the rule and the nearest allowed name (`mod.rs`,
   `no_such_member_error`).
3. *Two struct sets are apart when one has a field the other's rule says is `never`*
   (`sets.rs`, `disjoint`): every value of a struct set has each of its fields. So `match` on
   `Circle | Square`, each narrowed by `Closed`, builds with no field that differs, and the Rust
   is `enum { V0(Circle), V1(Square) }` with no tag in the data.

**Why `Closed` uses `match k { in names => … }` and not a set of names `Str: != …`.** A set
of names worked out from a list (`except: { texts, set: match texts { [] => Str, [t, ..r] =>
(except: { texts: r }).set: != t } }`) is a field that holds a set; read from a struct, it is
taken as *some text in that set* (question 1), and narrowing it by `!= t` is then a value
that may be empty, which the struct check refuses. A rule over every name whose answer is
`never` for the names not listed says the same and needs no set of names to be worked out.
If question 1 is settled so that a field may hold a set, the rule can be written over
`Str` narrowed by the names instead.

**Rust.** Nothing of the rule is left: an input `p: Point` is
`pub struct Point { pub x: i32, pub y: i32 }`, as without `Closed`.

**Considered, not taken** (the question as it was asked, kept for the record):

>
> **What this is about.** Section 3 says: "A struct says what is known about its fields, and nothing about any others. So `{ x: 3, y: 4 }` is every struct whose `x` is 3 and whose `y` is 4, whatever else it has." A struct written this way is called *open*: more fields may always be there. The other choice is *closed*: `{ x: 3, y: 4 }` is the structs with exactly these two fields.
>
> **The program that shows the problem.**
>
> ```
> Room:    { w: Int32, h: Int32, area: w * h };
> kitchen: Room & { widht: 3, h: 4 };      // `widht` is a slip for `w`
> size:    kitchen.area;
> ```
>
> This builds today. `Room & { widht: 3, h: 4 }` is "the rooms that also have a field `widht`", a perfectly good open set. `w` is still any `Int32`, so `size` is not 12 but "some whole number": nothing reports the slip, here or at any later line. The REPL answers `kitchen.area` with `kitchen.area`. This is the one mistake the review could not give a better error for, because by the book it is not a mistake.
>
> The same openness is why section 5 has to say "to make a choice that can never be both, give each alternative a field that differs": `Circle` and `Square` do not rule each other out, so a `match` between them is refused for a value that could be both.
>
> Three places in the book are already closed: a store ("A store is closed. It holds exactly the fields of its definition", section 10), a value from Rust ("exactly that type's fields", section 12), and every value as the program runs ("a struct then has the fields it was given, each with one value, and no others", section 6).
>
> **What other languages do.**
> - **CUE**, the closest relative, started fully open and found exactly this problem. Its answer: a struct is open, but a *definition* (`#Room`) is closed, and `#Room & {widht: 3}` is an error, "field not allowed". `...` inside a definition opens it again. Two kinds of struct, told apart by how the name is spelt.
> - **TypeScript** types are open (a value with extra fields fits), but an object written out directly where a type is expected may not have extra fields ("excess property check"). That is a special rule about where a value is written, and it is the most complained-about corner of its type system: the same object passes when it goes through a name first.
> - **Elm, Rust, Dhall, OCaml**: records are closed. Elm writes the open kind on purpose: `{ a | area : Float }` is "any record with at least an `area`".
> - **Rust patterns** are closed too, and `..` opens them: `Point { x, .. }`. The book already follows Rust for patterns (question 20) and writes "and any others" as `.._` in lists: `[1, .._]`.
>
> **Options.**
> - **(a) Keep every struct open.** Nothing changes. A misspelt field given with `&` is never an error. A linter could warn, but a warning is a rule beside the language: it would have to guess when an extra field is meant (`Point & { name: Str }` in section 3 is meant).
> - **(b) CUE's way: a named struct is closed, an unnamed one open.** Catches the slip, but there are then two kinds of struct that differ by where they are written, which is the kind of exception the design avoids, and `HasArea` (a named struct that must be open) needs a way out anyway.
> - **(c) Braces say all the fields; `.._` says "and any others".** `{ w: Int32, h: Int32 }` is the structs with exactly `w` and `h`. `{ area: Float64, .._ }` is every struct with at least an `area`. This is the same `..` as in lists: `[1, .._]` is a list that starts with 1 and goes on with anything, `{ x: 1, .._ }` a struct that has `x` and goes on with anything. `{}` is then the struct with no fields, and "every struct" is `{ .._ }`.
>
> **What (c) changes, worked through the book.**
> - `Room & { widht: 3, h: 4 }` is `never`, and the error names `widht` (with "did you mean `w`?", which the compiler can now say).
> - An interface says it is one: `HasArea: { area: Float64, .._ };` and `Shape: { number_type: NumberKind, area: number_type, perimeter: number_type, .._ };`. `Circle` (closed) is still inside `HasArea` (open).
> - Adding fields to a struct is copying, which the book already has: `named: { ..Point, name: Str };` in place of `Point & { name: Str }`. `&` is then only ever narrowing, which is what section 1 says it is.
> - Section 3's units, section 14's sensor and section 15's page give only fields their structs already have; they are unchanged. `Quantity`'s operators are pieces of its own definition, also unchanged.
> - Two structs with different fields can never be the same value, so `match c { Circle => …, Square => … }` needs no telling-apart field and is never refused for "could be both". `Inc` and `Dbl` (same field names, different computing) still need their `kind`.
> - "What a struct is as a set" becomes the same as "what it is as the program runs", "what its store holds" and "what Rust gives": one meaning in place of the three closed places listed above.
> - Cost: section 3's sentence is rewritten, `{}` changes meaning (the library's `data`, `by_fields`, `same` and `get` write `{}` for "any struct" and would write `{ .._ }`), and the examples `named`, `HasArea`, `Shape`, `area_of` and `UserProfile`'s `db: {}` change by a few characters each.
>
> **Recommended: (c).** It fixes the definition instead of adding a check beside it; it uses notation the book already has for the same idea in lists; it makes the static meaning equal to the run-time one; and the commonest slip in every language of this family becomes an error with a suggestion. If you would rather keep section 3 as it is, the fallback is (a) with a warning, knowing the warning must guess.
>
> **On hold:** nothing built depends on this, but every example that gives fields with `&` is affected, so it is best settled before more of the library is written.


Also considered in the study and not taken: **closed by default** (`{ … }` says all the
fields, `.._` for "and any others": every narrowing would need `.._`, since `Room: { w: 3 }`
would be empty); **CUE's way** (named structs closed); **the strict one-way rule** (`A: B`
where B may name only A's fields: every narrowing closed, option (c) of the direction of
`:` above); and **a check "given
and never read"** beside the language (must guess what reading is).

---

## 50. Does a statement ever work backwards? (checking a constraint, or solving it)

**What this is about.** Every statement narrows a name. `area: w * h` says `area` is exactly the product. Read as a constraint, that also says something about `w` when `area` and `h` are known. Does the language ever use it that way?

```
A: { x: Int32, y: x + 1 };
r: A & { y: 10 };
q: r.x;                    // 9? or not known?
```

Today `r` does not build ("its field `y` may be empty"): `y` is computed from `x`, the compiler does not work out that `x` must be 9, and so it cannot see that `x + 1` is 10. Section 16 lists this under "Built, with limits: solving backwards", which reads as something still to come. Whether it is *meant* to come decides what kind of language this is, so it should be a decision, not a limit.

Some narrowing does flow between fields already: `Window: { from: Int32 & <= to, to: Int32 }` bounds `from` by `to`; section 11's `convert` says `dims` twice so that two units must agree. Those intersect sets that are written. They never undo a computation.

**What other languages do.**
- **CUE**: unifies values that are written; `y: x + 1` with `y: 10` and `x` open is "incomplete", never solved to 9. A checker.
- **Prolog**: `Y is X + 1` runs one way only; with `X` unknown it is an error. Its constraint libraries (CLP(FD)) do solve, by search, and may give no answer, one, or many.
- **Mercury**: each predicate declares its *modes*: which arguments come in, which go out, and whether there is exactly one answer, at most one, or several. The compiler writes one procedure per mode. It is the fullest answer to "which way does it run", and the price is a mode declaration on everything.
- **MiniZinc** and other constraint languages: a solver searches for values. No promise about time; the answer may not be unique; the generated program is a call into a solver.
- **Spreadsheets**: a cell is computed from others, one way. Solving backwards is a separate tool (Goal Seek), outside the formulas.

**Options.**
- **(a) One way only, said in the book.** A computed field follows from the fields it is written from, and never the reverse. A statement that says more about a computed field is a condition that is checked. To go the other way, write the other struct (`B: { y: Int32, x: y - 1 }`).
- **(b) Solve what can be undone exactly** (`+`, `-`, `*` and `/` by a known number, copies). `r.x` is 9. Needs rules for what is undone (`x * x: 9` has two answers, `x * 0: 0` every answer, `(x / 2).floor: 3` two), and the Rust form of a struct then depends on which fields are given: `A` has two ways to run, and section 12's "inputs are the fields that nothing decides" stops being readable from the text.
- **(c) A general solver.** MiniZinc inside the language. Gives up "a name holds one value" being decided by reading, bounded compile time, and "the generated Rust is what you would write".

**Recommended: (a), stated as the definition, and moved out of section 16's limits.** Reasons: a name holds one value, and going backwards has none, one or many; static = dynamic means the running program would need the same solver the compiler has; which fields Rust gives must be readable from the struct; and the error for `A & { y: 10 }` can then say plainly "`y` is computed from `x`: give `x`, or write the struct that goes the other way". What stays is what is already built: sets that are written are intersected, wherever they are written, and the compiler may use any fact it can prove to see that a condition holds.

**On hold:** nothing. Deciding (a) only moves a sentence and improves one error.

---

## 51. What exactly must the compiler be able to see? (the promise behind "does not build")

**What this is about.** Many rules of the book end in "if the compiler cannot see that …, the program does not build": that two arms of a `match` never both fit, that the arms cover everything, that a value is not empty, that a list set lies inside another, that a struct combining with itself ends. Whether a program builds therefore depends on how clever the compiler is. Section 16 says so: "the check that `match` arms are apart is as strong as the prover", and list sets are worked "up to 4096 copies"; the compiler also has a work budget (`E-TOO-BIG`) and a depth limit (`E-DEPTH`).

```
s: { n: Int32, w: match n { > 0 => "p", >= 0 => "z", _ => "n" } };   // (was refused: 5 fits two arms; now the first arm wins, question 90)
t: { a: Int32, b: Int32, w: match a * a + b * b { >= 0 => "ok" } };   // true for every a and b. Seen?
```

The second is always covered, since a sum of squares is never below zero, but seeing it takes more than comparing ranges. Today it is refused ("no arm fits the values `< 0`"), and so is the same `match` on `a * a` alone. That may be the right answer. The point is that it is a fact about this implementation. Nothing in the book lets a programmer predict it, a second implementation match it, or a new version of this one promise not to refuse a program the old one built.

**What other languages do.**
- **Dhall**: every program ends and every check is decidable, by leaving out what would make it hard (no names that mention themselves at all). The promise is total and the language is small.
- **CUE**: no general repetition; its checks are structural and decided. Cycles are an error it detects.
- **Rust**: what the borrow checker accepts is specified closely enough that each version accepts everything the last one did. Exhaustiveness of `match` is decided exactly, because patterns are kept simple: a range, a literal, a shape, never arithmetic.
- **Elm, OCaml, Haskell**: the same: patterns are simple enough for an exact answer.
- **Dafny, Liquid Haskell, F\***: checks go to a general prover (an SMT solver) with a time limit. Known cost: a proof that passed fails after an unrelated edit or a tool upgrade. Their users call it "proof brittleness", and it is the main complaint about those tools.
- **Idris, Lean**: recursion must be seen to end by a stated rule (an argument gets structurally smaller); otherwise the definition is marked `partial` and is not trusted by the checker.
- **Nix, Jsonnet**: no promise: a program may run forever while being evaluated.

**Options.**
- **(a) As now: as strong as the compiler happens to be.** Cheapest. Builds can break across versions; the book cannot say which programs are valid.
- **(b) The book lists what the compiler sees, exactly.** A stated list of kinds of fact, each with a complete procedure: ranges and comparisons of numbers against known numbers; equality with known values; lengths and shapes; tags; regexes (automata); sets of lists (automata); a struct's own conditions; and for ending, section 8's rule (a part of what was given, or a smaller whole number with a lower bound). Inside the list the answer is always right and always the same. Outside it the answer is always "cannot tell", and the error says which kind of fact was needed and that a `match` settles it. Budgets are counted in steps the book defines, never in time or memory, so the same program gives the same answer on every machine.
- **(c) (b) plus a way to assert** what the compiler cannot see (`assume`, or a test at run time that Rust's door performs). Contradicts "a value of a set is really in it; nothing is assumed" unless it is always a run-time test, which is what `match` with `_ => never` already is.

**Recommended: (b).** The pieces exist and are already decision procedures (section 16 lists the same things as "what the prover handles"). What is missing is the promise: write the list into the book as part of the language, make "cannot tell" outside it a rule rather than an accident, and add the conformance tests on both sides of each boundary. Then `t` above has a definite answer (not seen: arithmetic on two values not known is not in the list), the error says so, and a cleverer compiler may add to the list only by a change to the book.

**On hold:** nothing built; but each new "the compiler sees that …" added without this grows the unstated part.

---

## 52. Is "worked out by the compiler" a promise, and how does a program say it relies on it?

**What this is about.** Section 6: "What is known when the program is compiled is computed by the compiler. What is not known is computed when the program runs. The same statement may be either." That is the design's "static = dynamic". Section 11 then makes a much stronger claim about one library: with units, "nothing about them is stored, and nothing about them is checked as the program runs".

That claim is true only while every unit is known when compiling. Nothing in the units library says it must be:

```
pace: { distance: Kilometres & { amount: Float64 }, … };    // unit known: one division at run time
any:  { distance: Length & { amount: Float64 }, … };        // unit arrives: now what?
```

Today the second is stopped by an accident: a `Unit` holds a `Rational` and `Int`s, which have no Rust form, so it cannot arrive. Give `scale` a `Float64` and the whole apparatus (the `match` on the pair, the join of the powers, a map of dims) would quietly move to run time. The program would still be right. It would be many times slower and nothing would say so.

**What other languages do.**
- **F# units of measure**: always erased; a unit can never exist at run time. The promise is absolute, and the price is that units are a separate little language, not ordinary values.
- **Zig**: `comptime` marks a value that must be known when compiling; using one that is not is an error at that line. One language for both times, with the requirement written where it matters.
- **C++ / Rust**: `constexpr`, `consteval`, `const`: a marked subset of the language that may run when compiling. Two worlds with a border; Rust's `const fn` cannot do everything an ordinary one can.
- **Idris 2**: each argument has a count; count 0 means "erased, never there at run time", checked by the compiler.
- **CUE, Dhall, Nix**: everything is "compile time"; there is no running program, so the question does not come up.
- **Partial evaluators** in general: the known cost is exactly this cliff: a small change makes something unknown and the result is silently slower.

**Options.**
- **(a) Leave it implicit.** What has no Rust form must be known; everything else goes wherever it lands. No way to state or test the claim of section 11.
- **(b) A marker on sets**, as in Zig: `unit: known Unit`. Clear, but it is a second kind of set ("known ones"), which the design rejected when it rejected a separate dynamic type.
- **(c) Say it with what the language already has.** `v.graph` (section 6) is the list of steps by which `v` follows from what is not known; for a value known when compiling it is `[]`. So "this must be known" is an ordinary condition:

  ```
  Quantity: { unit: Unit, unit.graph: [], … };       // a quantity's unit is known when compiling
  ```

  The pieces are built: `{ x: 3 * 4, x.graph: [] }` builds, `{ km: Float64, s: km * 2.0, s.graph: [] }` is refused, and `ok: d.y.graph == [];` about a value that was given is `true`. One piece is not: written in a definition whose field is still open, as above, the condition is refused at once, because an open field's steps are not `[]` yet. It has to wait for the field to be given, as `lo <= hi: true` waits in `Span`, and then be checked where the field is given.

**Recommended: (c), and say in section 6 what the promise is.** Three sentences: a value is worked out when compiling exactly when everything it reads is known then; a set with no store (`Int`, `Rational`, a set, a struct still waiting for fields) can only be known; and a program that relies on something being known says so with `x.graph: []`. The units library then states its own claim, and the sentence in section 11 becomes something the compiler checks. No keyword, no second kind of set. Two things to settle with it: the error for a failed `graph: []` condition should name the input that arrives ("`unit` follows from `distance.unit`, which Rust gives"), and whether a shorter spelling is wanted (a library name, `known: { of: _, of.graph: [] }`, not syntax).

**On hold:** nothing. The work is the waiting condition, its error message, and the book text.

**Changed 2026-12-01 (question 131):** `graph` is gone (no field is the compiler's), so (c) as
written has no means. The same idea fits a setting of the definition better, since it is about
how the definition is made: `Quantity.build.known: ["unit"]`, read by the postlude and refused
when the evaluator leaves steps for that field. Still open.

---

## 53. Numbers: when does an exact number become a float, and may `==` be true of two values no set holds both of? (decided 2026-11-27: NUMBERS_PROPOSAL stage 1, built)

**Decided by the designer (NUMBERS_PROPOSAL.md, option D), built the same day.** The three
rules that disagreed are gone, because a float is no longer a kind of number:

- **No set of numbers rounds.** `Number` is the one leaf (every number is exact); `Rational`,
  `Int`, the sized integers, `Dyadic`, `Decimal`, `Cents` and `Float64`/`Float32` are patterns
  over it. `Float64` is the set of numbers an `f64` holds: `1.5 is Float64` is `true`,
  `Float64: 0.1` leaves nothing, and arithmetic on its members is exact.
- **Rust's `f64` is a value, `F64`**: a prelude struct that `holds` a member of `Float64` or one
  of `MinusZero`, `Infinity`, `MinusInfinity`, `NotANumber`, with IEEE 754's operators written
  in the prelude ("the exact answer, put to the nearest member, ties to even"). `F32` likewise.
- **An exact number meeting an `F64` becomes its nearest `F64` first** (`x * 0.2`), known or
  not: an `i: Int64` that arrives is rounded by the same written arm (option (b)'s "only known
  numbers convert" is superseded: it made a rule depend on what the compiler knows, and with
  `F64` a struct the conversion is a visible arm of the prelude, not a hidden rule). A program
  that wants the conversion refused narrows the number first (`Int64: >= -2^53: <= 2^53`).
- **An `F32` meeting an `F64` becomes an `F64`** (exactly: `Float32` is inside `Float64`).
- **Comparisons are exact**: `0.1f64 == 0.1` is `false`; an `F64` and a number compare as the
  numbers they are, NaN equal to nothing.
- `match f { 0 => … }` on an `F64` never fits (an `F64` is a struct, not a number); a program
  matches `f.holds`.

So `w` is `match f.holds { 0 => "zero", _ => "other" }` (`"zero"` for `0f64`), `h` is an `F64`
by the written arm, and `k` (`1.5f32 + 1.5f64`) is `3f64`.

---

## 54. Three ways to have no answer: `never`, a tag, and a refused input. Which is for what? And one absent value, `None` (decided 2026-11-25)

**What this is about.** "There is no special way to fail" (section 5). In practice a program has three ways to say there is no ordinary answer, and the book uses all three without saying how to choose:

1. **A tag in the answer's set.** `value: Int | Odd`. Whoever reads it must `match`. This is the stated way.
2. **`never` for some inputs.** `_ => never` in a `match`, a condition, or a field that is empty for some givens. Those inputs are then "not in the struct's set": refused when compiling if known, and refused by Rust's door (`new` returns a `Result`) if they arrive.
3. **The library's own values for "no answer"**: `None` (nothing is there), `NotANumber`, `NotUnique`, `Unordered`.

```
half:  { n: Int, value: match n % 2 { 0 => (n / 2).floor, _ => Odd } };      // way 1
halve: { n: Int, value: match n % 2 { 0 => (n / 2).floor, _ => never } };    // way 2
```

Both are right. They differ in who must deal with an odd `n`: with `half`, every reader of `value`; with `halve`, whoever gives `n`. A library writer has to pick one for every struct, and readers have to know which was picked.

Two further things follow from tags being plain members of a set, with no wrapper around the answer:

- **Passing a failure on** takes a `match` at every layer. It can be written once for all tags, since an arm that is only a name takes what no other arm fits: `match (half: { n: of }).value { h: Int => …, failed => failed }` (checked: this builds and passes `Odd` through). The book's `quarter` example lists the tag by name instead, which does not scale to two failures.
- **A missing thing inside a missing thing cannot be told apart.** A map whose values may be `None`: `get` gives `None` both for a field that holds `None` and for no field. A list of `Int32 | None` searched by something that answers `None` for "not found" cannot tell "found a `None`" from "found nothing". Whoever needs the difference writes a wrapper for the found value (`Found: { value: _ }`).

**What other languages do.**
- **Rust, Elm, Haskell, OCaml**: a wrapper: `Option<T>`, `Result<T, E>`. `Some(None)` and `None` differ, so nesting works. Passing on is short (`?` in Rust, `andThen` in Elm); a default is `unwrap_or`. A violated precondition is separate: a panic, or a type that cannot be built.
- **Zig**: the closest to this language: an error is a tag in a set of tags, `!T` is "a `T` or one of them", and `try x` passes any error on. No nesting; errors are deliberately flat.
- **TypeScript, Kotlin, Swift, C#**: a union with `null`, narrowed by a test, with `a?.b` (a field of nothing is nothing) and `a ?? b` / `a ?: b` (a default). JavaScript has two absent values, `null` and `undefined`, for exactly the map case above, and it is a known source of confusion.
- **Objective-C**: a message sent to `nil` answers `nil`: what reading a field of `None` does here. Its known cost is a `nil` that travels far before anyone notices.
- **SQL**: `NULL` spreads through every expression; `COALESCE(a, b)` is `??`.
- **CUE**: only way 2: an error is the empty value, and it spreads to whatever holds it.
- **Go**: a second result beside the value; nothing checks that it is looked at.

**Options for choosing a way.**
- **(a) Leave it to each author.**
- **(b) State the rule in the book, keep the mechanisms.** *A struct gives `never` for what its giver should not have given, and a value of its answer's set for what can happen in a correct program* (`halve`'s odd number is the giver's mistake; a name missing from a database is not). The idiom for passing on (`failed => failed`) replaces the one in `quarter`. For Rust: a set of a value and tags is already an `enum`; `T | None` is `Option<T>`, and everything else is a generated `enum`, never `Result`, since the language has no notion of which alternative is the failure.
- **(c) Wrappers**: `Some: { value: _ }`, a library `Result`. Solves nesting; every reader unwraps; `Int32 | None` (section 10) goes. It is a second way of doing what sets already do.
- **(d) Syntax for passing on** (`x?`). Shorter, but new syntax for what one arm already says.

**Recommended: (b).** The mechanisms are right and fit the one idea (a failure is a member of the answer's set; a bad input is outside the struct's set). What is missing is the rule for choosing and the idioms, and they cost a paragraph.

**On hold:** the library's choices for `min`/`max`/`first` of an empty list (today: does not build; way 2) and `[].sum` (question 42) are instances of this rule and should follow it.

### One absent value: `None` (decided by the designer, 2026-11-25)

**What it is.** "Nothing here" turns up in two places: what an `Int32 | None` holds when it holds no number, and what `get` answers for a field that is not there. With a separate tag for each (say `None` and `Missing`), every reader must know which one a struct answers, and a shorthand for "this, or that when it is absent" cannot be written without a list of which tags count.

**Decided.**

```graph
// prelude
None:     { k: None for k in Str };                              // any field of `None` is `None`
Optional: { of: _, value: of | None };                           // a value that may be absent
"??":     { ..Binary, value: match left { None => right, v => v } };   // an entry of the binary table

// a program
port:  (get: { from: settings, at: "port" }).value ?? 8080;
city:  user.address.city ?? "unknown";       // `None` if `address` is `None`, then "unknown"
maybe: (Optional: { of: Int32 }).value;      // Int32 | None
```

- **One absent value, `None`.** `get`, maps, the book and the compiler's lookups by name all answer `None`; there is no second tag for "not there".
- **Reversed by the designer 2026-12-02 (question 147): a field of `None` does not build; the value is matched or given a default first.** Was: **Reading a field of `None` gives `None`** (optional chaining, with no syntax): `None` is the struct whose every field is `None`. `a.b.c` is `None` as soon as one step is.
- **`a ?? b`** is `a`, or `b` where `a` is `None`. It is an entry of the prelude's table of binary operators, written in the language; `b` is worked out only when it is needed, as everything is.
- **Rust:** `T | None` is `Option<T>`, `??` is `unwrap_or` (or `unwrap_or_else` when `b` costs something), and a field read through a value that may be `None` is `.and_then(…)` or `?`. `None | None` is `None`, so an `Optional` of an `Optional` is one `Option<T>`, not `Option<Option<T>>` as in Rust: the nesting case above is told apart with a wrapper.

**Options that were weighed.** (i) Keep two tags, each with one meaning (`get` answers `Missing`, never `None`): tells nested absence apart, at the price of two words for one idea and no `??`. (ii) One `None`, with field reads giving `None` and `??` in the prelude (decided). (iii) A wrapper, `Some`, as Rust: nesting works, every reader unwraps.

**Consequences.**
- A misspelt field read through something that may be `None` is checked on the part that is not `None`: `last.cuont` in a `Stateful` struct (question 45) is an error, because `last` is `Self | None` and `Self` has no `cuont`. Where the other part is unknown (`_ | None`), a misspelt field gives `None` silently.
- **Built (2026-11-27, branch `ev-core`, ported from `self-stateful`):** `a ?? b` narrows the prelude's `otherwise: { left: _, right: _, value: match left { None => right, v => v } }` (the parser reads `??` looser than `or`, tighter than `|`); in Rust it is `unwrap_or` of the `Option`. A field of `None` is `None`, **answered by the evaluator for the value `None`**, not yet by the prelude's rule `None: { k: None for k in Str }`, because of the detail below; until it is settled this one rule is the evaluator's (`get_field_of`). One cost of the name: a program's pattern `otherwise` now reads the library's (it is in the frozen list of names every program sees).
- **Detail to settle when building** (still open). "Everything is a struct" says a field that only a rule describes is not known to be there, so reading it does not build (decided 2026-11-23). `None`'s fields are given by a rule over every name, and must be readable. The two meet at one point: whether a rule whose answer is the same struct for every name (`None`, and question 86's `Any`) makes its fields known. And `{}` must not be `None`: a struct pattern asks for the fields it names, and a rule over every name asks for all of them, which only `None` has.

---

## 55. How does anything happen? (effects, time and the outside world) (decided 2026-11-26: "Events in, events out", after question 56)

**What this is about.** A program says what its names are. It cannot print, read a clock, ask a database or send a message; section 1 calls the language pure. A real program must do all of these. Today the pieces are spread over section 12 and the case studies, and they add up to a model that is never stated:

- Rust gives **inputs** and reads **outputs** around `settle`.
- **The pass before** comes back as `last` in a struct that narrows the prelude's `Stateful` (question 45).
- **What happened** arrives as a list input: section 12's `clicks`, section 14's `samples`.
- **What should happen** leaves as an output that is data: section 14's `events` is a list of log lines Rust is to write.
- A **source** is asked by name with `get` and filled by Rust (`provide_…`); not built, question 11.
- `extern name: fn (A) => B = rust::path;` names a Rust function, used as a struct. Nothing says what that function may do.

```
Monitor: Stateful: { samples: Window, …, avg: … last.avg ?? 0.float …, events: Events: match [high, alarm] { … } };
```

The open points: may an `extern` function do something (write a file, return the time)? The compiler works a computed field out when it is read, perhaps never, perhaps once for two readers, perhaps again after a settle; a function with an effect would run an unknowable number of times. How does a program ask for something and get the reply (an HTTP request)? Where does the time come from?

**What other languages do.**
- **Elm**: the model this already resembles. A program is `update: msg -> model -> (model, commands)` and `view: model -> html`. It never does anything: it returns *commands* as data, the runtime performs them and sends the results back as messages. Time and randomness are subscriptions: messages from outside.
- **Haskell**: effects are values of a type (`IO a`) built by the program and run by the runtime; ordering is in the type.
- **Koka, Frank, Unison**: a computation states the effects it needs ("abilities"), and a handler supplies them. Powerful; built on calling and resuming, which this language does not have.
- **Excel**: cells are pure; `NOW()` and `RAND()` are "volatile" and recalculated at every pass: an effect hidden in a pure-looking cell, and a known source of confusion.
- **Lustre / Esterel** (the languages of flight-control software): a program is a pure step from this instant's inputs and the kept state to this instant's outputs and the next state; all sensing and acting is outside, in the loop that calls the step. This is section 14, exactly.
- **CUE, Dhall, Nix**: no effects in the language; a tool around it acts on the result.

**Options.**
- **(a) State the Elm / Lustre model, which is what is built.** A program is a pure step. Everything from outside is an input (the time is an input Rust sets; a reply is an input). Everything to be done outside is an output that describes it, as `events` does. A request and its reply are two settles: the request leaves as data with an id, the reply arrives later as an input or through a source keyed by that id. An `extern` function must be pure: the same answer for the same `of`, and nothing else happens, because the compiler decides how often it runs. That is the same trust the book already asks for a store.
- **(b) Effects in the language** (abilities). A large addition resting on ideas the language avoids.
- **(c) Allow `extern` functions with effects**, run in an order the language would have to define. Gives up "statements are not run in order" and laziness for every program that uses one.

**Recommended: (a).** It needs no new feature; it needs a section of the book ("A program in time") that says the six bullets above are one model, a sentence in section 12 that an `extern` function is pure and may run any number of times, and the request/reply pattern shown once (it is the page of section 15 with a database that is asked rather than given). It also tells question 45 what `last` is: the "state before" half of the step. Sources then need only their own small decision (question 11): they are replies keyed by name.

**On hold:** sources; the `htmx-demo` in the language (its events and state are exactly this pattern).

---

## 56. What is one `settle`? (instants, several inputs at once, and what "changed" means) (superseded 2026-11-26: there is no `settle`; see "Events in, events out", below)

**What this is about.** Section 12: Rust sets inputs with `set_…`, then `settle` "brings the outputs up to date, recomputing only what follows from what changed". For a `Stateful` struct (question 45), a settle is also the moment the pass before is given back as `last`. Several things about that moment are not said, and each changes what programs mean.

```
Counter: Stateful: { clicks: [Int32; _], step: Int32,
                     count: Int64: (last.count ?? 0) + clicks.len * step };
Span:    { lo: Int32, hi: Int32, lo <= hi: true };
```

1. **Is every `settle` a step?** If Rust settles twice without setting anything, is `count` advanced twice? Yes: every settle after the first is a new pass, with the one before as `last` (and does no other work if nothing changed). So `clicks` is counted again at each settle until Rust sets it to `[]`. Section 12 calls `clicks` "what happened since the last settle", which is true only if Rust makes it so (question 11 asks whether the list empties itself).
2. **Setting two inputs that must agree.** `Span` at `lo: 2, hi: 9`; Rust wants `lo: 20, hi: 30`. "A setter that would empty the struct is refused and keeps the old value": `set_lo(20)` is refused (20 > 9), so the order of two setters decides whether a valid change goes through (question 25 notes this).
3. **What is "changed"?** `double_changed()` is true when the value differs from before, compared how? As built: floats by their bits (so a not-a-number equals itself, and -0.0 differs from 0.0), other values by equality. Is an output that was worked out again to the same value "changed"? As built: no.
4. **Are outputs ever seen half-updated?** As built: no; a settle works everything out before anything can be read.

**What other languages do.**
- **Lustre / Esterel**: time is a sequence of instants. At each instant all inputs are read together, all outputs computed, and `pre x` is "x at the instant before". An instant is atomic; there is no "between". Every tick is an instant whether or not inputs changed.
- **Elm**: one message, one `update`, one new model. Never two inputs at once; a combined change is one message carrying both.
- **Signals libraries (Solid, S.js, Jane Street's Incremental)**: writes are batched; nothing is recomputed until the batch ends ("stabilize"), so no reader sees a mix of old and new ("glitch-free"). A recomputed value equal to the old one stops the change from spreading ("cutoff").
- **Excel**: every edit recalculates at once; two cells that must agree are inconsistent between the two edits, which is why it has no conditions of this kind.
- **Databases**: a transaction: several writes, checked together at commit, all or nothing.

**Options for points 1 and 2** (3 and 4 are right as built and only need saying):
- **(a) As built**: every settle is a step; each setter is checked alone.
- **(b) One settle is one instant, and inputs are checked together at it.** Setters never fail: they only stage a value. `settle` checks the staged inputs as a whole (sets, conditions, computed fields that would be empty) and returns a `Result`: either the whole instant happens (outputs updated, the pass given back as `last`), or nothing does and the old state stands, with the error naming the input or condition. `Span` goes from `(2, 9)` to `(20, 30)` in either order. Every successful settle is an instant, as built; inputs keep their value until set again, with no input that empties itself (that would be a rule tied to a kind of input). A program that wants "what happened since the last instant" is given it by Rust at each instant, which the generated type can make easy (`settle_with(inputs)`).
- **(c) One message at a time**, as Elm: `settle(event)` with one value. Simple and atomic, but every struct Rust runs then needs an event set, and section 14's plain inputs become messages.

**Recommended: (b), with points 3 and 4 written down as they are built.** It is the synchronous model (Lustre's), which is what section 14 already is; it removes the one place where the order of Rust statements changes the result; it keeps "no magic" for list inputs; and the cost is in the generated Rust only (`set_…` returns nothing, `settle` returns a `Result` where a struct has anything to check). The book gets a short definition: *an instant is one settle: the inputs as staged, the pass before as `last`, and every output.*

**On hold:** the list input that empties itself (question 11); testing conditions across inputs (question 25).

**Point 2 decided (the designer, 2026-11-24; question 80).** Several inputs are changed together
with `update`, which tests the struct's conditions on all of them at once: `Span` goes from
`(2, 9)` to `(20, 30)` with `g.update(|i| { i.lo = c(20); i.hi = c(30); })?`, where `set_lo(20)`
alone is refused. Refused, nothing changes. The setters stay, each the same as `update` of one
input. A value outside its own set never reaches the struct (its set is its Rust type), so what
`update` tests is only what no single value can know (`lo <= hi`, `user: in ids`). `settle` stays
the instant: it works out what the inputs given since the last one reach. Point 1 (is every
settle a step) is as built.

---

## Decided 2026-11-26: events in, events out (supersedes questions 45, 55 and 56)

Decided with the designer on paper. The full design, with twelve worked cases, is the design
page "Events In, Events Out" (`DESIGN_EVENTS.md`, approved 2026-11-27, which supersedes the
names below: `Receiver` for `Listener` and `Recipient`, `Machine` with `before` and `states`
for `last`). **Built 2026-11-27** in the evaluator (`book/events.rs`, the library's
`events.graph`); points found while building it are question 99.

- **The whole interface to Rust is events in, events out.** `App::new()` hands in the event
  `Start`; `app.handle(e)` hands in one event and returns the events addressed to the outside
  world (`files`, `clock`, `browser`, and connections that arrive inside events). Rust never
  reads the program's fields, and there is no `settle`.
- **I/O is a request out and a reply in**; waiting is a state (the newest event is the
  request). Time is an event (`Tick`, from a timer asked of `clock`).
- **Events.** `Event: { id: Id }` is any kind; a sent event also carries `to: Address`
  (`Increment: { to: counter }`); there is no separate message type. `events` is the log.
- **Receiving and sending.** `Listener: { listens_to, events_in }`; `Recipient` hears what is
  addressed to its own `id`; `Sender: { events_in, events_out }`, where `events_out` is what
  the newest event sends, sent each time `events_in` gains an event. Events sent inside the
  program are handled in the same `handle`, after the event that caused them, breadth first:
  a queue drained per handed-in event, with no settling.
- **State.** `Machine` replaces `Stateful`: `last` is the list of the value's earlier versions,
  newest first (`last[1]` is the value before its own newest event); the value itself is the
  current state. A count is not a `Machine` (`events_in.len`).
- **Identity.** `id` is one value unique to where it is written; `{ id }` is short for
  `{ id: id }`. In a `for`, the programmer gives the key (`id[k]`). A copy keeps its ids.
- **The page** is a diff of `view`, sent to `browser` as `Patch` events.
- **Still open** (on the design page): the page's patches; finding the live values that
  receive events; sending on a change of a value (`Changes`), which needs a second "before":
  the value before the newest event anywhere in the program.

---

## 57. What does a file show to those who include it, and can a library grow without breaking its users?

**What this is about.** A program is made of files: `include "file";` makes a file's names usable, `include "file" as geo;` puts them in one struct (section 12). The library is one such file that every program sees (section 10). Three things about this are not decided, and all three are about what happens when someone else's file changes.

```
// units.graph (a library)             // main.graph
include "helpers.graph";               include "units.graph";
Quantity: { … };                       speed: trip / time;
                                       h: helper + 1;       // builds today: `helper` is in helpers.graph
```

1. **Everything is public, and includes pass through.** A file cannot keep a name to itself, and (checked) a program sees the names of the files its includes include. So every helper a library ever defines is something a program may come to depend on, and removing one breaks it. The language's own library shows it: `insert`, `split_from`, `order`, `number_operators` and `notation` are helpers, and all are names a program can read.
2. **A new library name can break a program in one way.** A program's own name hides the library's of the same spelling, which is the right rule: adding `starts_with` to the library (done in this review) cannot change a program that has its own. But a *field* the library gives to every value of a kind is reserved in every struct (section 10: "no struct of yours may have a field called `type`, `min`, `fields` or any other of them"). Adding a list field `last` would have refused section 14's sensor, which has a kept field `last`. That was met in this review, and is why `last` was not added. Question 22 already recommends reserving only `type`, `graph` and `fields`; this is the strongest reason for it.
3. **A library is found by a path.** `include` takes a file name. There is no way to say "the units library, version 2", or to include a file that another crate ships (graph-html's `html.graph` is reached by a relative path into its crate).

**What other languages do.**
- **Elm**: a module lists what it exposes; imports do not pass through; the package tool compares the exposed names of two versions and *enforces* the version number (a removed name forces a major version).
- **Rust**: private unless `pub`; `use` does not re-export unless `pub use`; new reserved words come only with an edition a crate opts into.
- **Go**: a capital first letter exports. **CUE**: `_name` is hidden, and packages have versions. **Jsonnet**: `local` and `::` hide.
- **Dhall**: an import is a path or URL, optionally with the hash of its contents, so what is included cannot change unnoticed.
- **Unison**: a definition is known by the hash of its contents; names are labels on top, so renaming breaks nothing. Section 1's "two things with the same definition are the same thing" is the same idea, applied to values but not yet to files.
- **Nix**: flakes pin every input in a lock file.

**Options.**
- **(a) As now.** Public, passing through, by path.
- **(b) Includes do not pass through; a file shows only its own names.** No new syntax. A library keeps its helpers in a file it includes (`units.graph` includes `units_helpers.graph`); a program that includes `units.graph` sees `Quantity` and not `helper`. To show a name from an included file on purpose, state it: `Quantity: inner.Quantity;` with `include … as inner`. This is Elm's and Rust's rule. For the language's own library: its helpers move to a file the library includes.
- **(c) A marker for hidden names** (`_name`, or a word). Finer than (b), since it also hides a *field*; but a spelling with a meaning is the kind of magic name the design avoids, and after question 33's decision the library needs no hidden fields.
- **For point 2:** take question 22's recommendation (reserve only `type`, `graph`, `fields`), so that no library change can ever refuse a program's field name.
- **For point 3:** leave versions to Cargo, since every program lives in a crate: a library of the language is a crate that ships its files, and `include` can name it by crate (`include "graph_html/html.graph";` found through the crate's dependencies) instead of by a relative path. The language adds no package tool of its own.

**Recommended: (b), question 22's answer for fields, and Cargo for versions.** Together they give the promise that matters: *a library may add anything, and may change or remove what its own file does not state, without breaking a program that builds.* Each part uses what exists (files, statements, Cargo). One smaller point to decide with it: a tag's identity is the place it is written (section 4), so the same library file compiled into two crates makes the same tag in the language but two Rust `enum`s; if tags are to cross between crates, the Rust type must come from the library's own crate (the same answer as question 39).

**On hold:** nothing built. The library's helpers are visible today; programs may already lean on them.

---

## Decided 2026-11-22: types as data, first part (T-types-as-data, Parts 1 to 3 and 5)

What was decided and built on branch `book-implementation-wip`, with the reasons. What is
held back waits for a decision still being made (end of this section).

- **No compiler-provided `type` field** (question 68, point 4). `type` is a field name like
  any other; a struct may write `type: value % 1 == 0`. The set a value is known to be in is
  what the REPL answers, not a field. Reason: "no field is magic but `fields`" (`CLAUDE.md`);
  nothing in the repository read `.type`; the designer's model makes `type` the ordinary Bool
  field a type computes. `type` is no longer a reserved word or a reserved field name.
  `html.graph` keeps `type_`, because the prelude's coming rule (below) gives every struct a
  `type`. **`graph` is unchanged for now** (the designer's call; Part 1 recommended it become a
  tool's view).
- **Every set of exact numbers has one form** (question 10, for these sets; question 51, the
  list of what is seen). A sorted list of intervals with `std::ops::Bound` ends and a step of
  remainders (`numset.rs`), shared so that equal sets are one object. `&`, `|`, "inside" and
  "apart" are worked out exactly on it. `Int & >= 0 & <= 255`, `Int & in 0..=255`,
  `Int & > -1 & < 256` and `UInt8` are one set; `Int8 | Int16` is `Int16`;
  `Rational & > 0 & < 1` keeps its open ends; `Int & != 3` is two intervals. Reason: the
  designer asked for canonical sets with cheap equality, and an exact procedure is what
  question 51 recommends. Floats keep their bounds as before (not yet in this form).
- **A pattern may start with an operator or a field read** (Part 1, question A1, option a):
  `% 2 == 0`, `* 2 + 1 > 10`, `.len <= 80`, `.first is Str`. It is the set of values for
  which the test is `true` with the value put at its start, and must end in a comparison or
  `is`. `-` is not allowed first (it is a minus sign); `.x` alone stays a field name. The
  compiler reasons exactly about `% m == r` and comparisons with a known number on exact
  numbers (also inside `and` and `or`), and about `.len` compared with a known whole number on
  texts (an automaton); any other test is worked out on known values and at Rust's door, and
  is "cannot tell" for sets. Reason: it widens the bound the book has instead of adding a
  notation, and its shapes are ones the compiler can keep reasoning about. The same
  recogniser is ready to read a predicate in `type` (`type: value % 1 == 0 and value >= 0`).
- **`%` is defined on every exact number** (question 11, first point, extended; Part 1, A3):
  what is left after taking whole `b`s away toward zero, as Rust's `%`: `3.5 % 1` is `0.5`,
  `-3.5 % 1` is `-0.5`. Before, `%` of a fraction had no value, and **a condition whose left
  side had no value passed silently**: `{ value: Rational, value % 1 == 0: true }` let 3.5
  through while `value.floor == value: true` refused it. Both are fixed: a condition whose
  left has no value does not hold (a struct with an empty value is empty, section 3).
- **Two sides that answer an operator differently** (Part 1, C1): no special rule. The answers
  combine as `a | b`, as the book says, and a value that is not one value is an error where it
  is used; that error now names both answers ("this is not one value: both sides' `add` have a
  value for [C, D]: C's gives { v: 1 }, and D's gives { v: 2 }"). Reason: the designer's
  decision; the book's existing rule already refuses it.
- **The library's file is the prelude**, `prelude.graph` (Rust's word): every program begins
  as if it included it, and the book shows the file itself (The library, "The prelude").
- **Generated Rust**: a test that one number is in several ranges is
  `matches!(d, 1..=3 | 7..=9)`; a remainder by a known number other than -1 is Rust's `%`
  (`d % 2 == 0`). Range tests were already `matches!(d, 1..=31)` in `const fn`s, which is
  what a Rust programmer writes; `core::range::RangeInclusive::contains` is not `const`, so
  it was not used.

**Held back, waiting for the designer** (T-types-as-data, Part 5): `Int`, `Nat`, the sized
integers and `Numeric` moving into the prelude as `Int: { value: Rational, type: value % 1 ==
0 }` (needs `v.value` on a plain value, a second provided field the designer is asked about);
the prelude's rule that every member has `type: true` (`Sound`, needs the `for` over a set of
names being built on branch `lists-and-rules`); `Bool` as two tags. Until then `Int` and the
others are still sets the compiler provides, now kept in the canonical form above.

---

## Decided 2026-11-23: types as data, second part (designer's option 2), and one provided `shape` (proposed 2026-11-25)

- **Number types are prelude patterns.** `prelude.graph` writes `Int: Rational & % 1 == 0;`,
  `Nat: Int & >= 0;`, `Int8` … `UInt64` as `Int & >= … & <= …`, `Numeric: Rational | Float32
  | Float64;` and `Bool: true | false;`, and states the Rust form of each sized set, of the
  floats and of `Bool` the way a program does (`export Int32 = i32;`). The compiler's table
  keeps only the leaves: `Rational`, `Float32`, `Float64`, `Str` (with tags and structs, the
  other kinds of value). No `value` field on plain values. A test checks that each export
  agrees with the set it names and with the residual layer's table of sized integers.
- **A prelude set before `&` in a pattern stays a test.** The book's rule "the name before
  `&` in a pattern is a new name" made `5 is (Int8 & > 200)` bind a name `Int8` once `Int8`
  was the prelude's (before, the compiler's own names were not names a pattern could hide).
  The name before `&` is now a test when it means a set of the prelude or of the language,
  and a new name otherwise. Reason: those are the language's words for sets; a name of the
  program before `&` stays a new name, so an arm such as `[a & Quantity, …]` in a library
  does not change meaning when a program defines `a`. *For the designer:* the bare-name rule
  (question 20) treats every top-level name as a test; the `&` rule now treats only the
  prelude's. Whether the two should be one rule is open.
- **No provided fields: `fields` is gone.** `for` walks a struct as its `[name, value]`
  pairs (numbers first, then names alphabetically, operators included, `graph` not), and a
  map whose names arrive as its entries: `{ [k, v * 2] for [k, v] in point }`. The prelude's
  `Struct` (which only held `fields`) is gone; `data`, `get` and `html.graph`'s `attrs_of`
  walk the struct. A list is walked as its members, so its fields are no longer listed.
  `CLAUDE.md` says so.
- **The default module's rule** (question 70 below): every struct written in a program holds
  the prelude's `Sound: { [k, true] for k in r"type" };`, so a struct type written
  `{ …, type: <predicate> }` holds only the structs whose `type` is `true`.
- **Generated Rust:** a field named `type` is written `r#type`; a set of whole numbers with
  one number left out is `d != 3`; a test of several ranges never starts `matches!` with
  `..=` (`i32::MIN..=2 | 9..=12`).

### Proposed: a definition's parts as data, through one provided `shape`

**What it is.** A program sometimes needs to read what a *set* says, not what a value
holds: which fields a struct type writes, which of them are given and which worked out, its
conditions, whether it is closed. Today each need is met on its own:

- `Closed` (question 49) walks a value given as `of` to find the allowed names, because a
  walk of the value itself would see fields given later.
- `by_fields` and `data` (prelude) compare and list "the data fields" by leaving out a
  hand-written list of behaviour names (`notation: in ["add", …, "repr", "display",
  "suffix"]`); question 7 asked which fields count.
- A derive of `repr` (question 29) walks the value by its own name (`d: { … }`), and so also
  meets computed fields.
- `Self` (question 72) is provided only so that a definition can name its own set.

**Proposed.** One struct the compiler provides, `shape`, listed in the prelude's section of
what only the compiler provides. Narrowed with a set as `of`, its `value` describes that set
as plain data:

```graph
Counter: Stateful: { clicks: [Inc; _], count: (last.count ?? 0) + clicks.len };
(shape: { of: Counter }).value
// { fields: { last: { set: Counter | None, given: true },
//             clicks: { set: [Inc; _], given: true },
//             count: { set: Nat, given: false } },
//   conditions: [],
//   open: true }

Span: { lo: Int32, hi: Int32, type: lo <= hi };
(shape: { of: Span }).value.conditions        // [the set of `{ lo, hi }` with lo <= hi]

Point: (Closed: { fields: { x: Int32, y: Int32 } }).value;
(shape: { of: Point }).value.open              // false
```

With it, the helpers above are written from what a definition says:

```graph
Closed:      { of: {}, names: [k for [k, _] in (shape: { of }).value.fields],
             value: of: { k: match k { in names => _, _ => never } for k in Str } };
// the given fields of a value `of` of the set `set`
given:     { of: _, set: _, value: [[k, of[k]] for [k, { given: true }] in (shape: { of: set }).value.fields] };
// copied in with `..by_fields`, so `Self` is the set it is copied into
by_fields: { eq: { left: _, right: _,
                   value: (given: { of: left, set: Self }).value == (given: { of: right, set: Self }).value }, … };
```

- **`shape` is not a field on every value.** CLAUDE.md forbids a field nobody wrote that
  every value seems to have (`v.shape`, `v.type`). `shape` is one struct, read by narrowing
  it, as `join` is.
- **`type` keeps its meaning**: the Bool field a struct type computes, its condition
  (question 70). `shape` lists it among `conditions`; it adds no `type` to any value.
- **It would replace `Self`** where `Self` is used to read a set's parts, and simplify
  `Closed`, `by_fields`, `data`, `repr` and derive-like helpers: the "given" fields are told
  from computed and behaviour fields by what the definition says, so the `notation` list
  goes. Whether `Self` itself can be written with `shape` (the set the value being defined
  was made by) depends on the same detail as `Self` under narrowing (question 72).
- **Worked out when compiling.** A set is known when compiling, so `shape` leaves nothing in
  the generated Rust; a derive written with it is Rust's `#[derive]` written in the
  language.

**Recursive sets.** `List: Empty | Cons` with `Cons: { first: _, rest: List, … }`: the
fields of `shape` hold sets as values, so `rest`'s `set` is the set `List` itself, not
unfolded, and `(shape: { of: Cons }).value` is finite. A union answers with its alternatives
(`{ any_of: [Empty, Cons] }`, a fourth form beside fields, conditions and open). A helper
that walks deeper narrows `shape` again by a field's `set`, and must stop itself: either by a
depth it is given, or by keeping the sets it has met and comparing with `==`, which needs
equality of sets decided (it is exact for sets of numbers today, question 10).

**Dependent sets.** A field whose set depends on another field: `Span`'s `hi: Int32: >= lo`,
or `Vec: { n: Nat, items: [Float64; n] }`. A field's `set` cannot be one plain set there.
Proposed: `fields` gives each field's set with the other fields not known (`hi: Int32`,
`items: [Float64; _]`), and what ties fields together is in `conditions`, each a set of whole
values (the `{ lo, hi }` with `lo <= hi`), so `v is c` tests one. The alternative, a field's
set as a struct to narrow with the other fields (`{ given: { lo }, set: Int32: >= lo }`), is
exact but makes every reader of `shape` handle two kinds of field.

**What other languages do.**

- *Zig*: `@typeInfo(T)` gives a struct describing a type (its fields, their types, defaults),
  used while compiling; the closest model to this proposal. `@Type` builds a type back.
- *C++26*: static reflection, `^^T` and `std::meta::members_of`, worked out while compiling.
- *Rust*: no reflection; `#[derive]` macros read a type's tokens. Each derive is a program
  of its own outside the language.
- *Haskell*: `GHC.Generics` turns a type into a representation type (`Rep`) of sums and
  products that generic code walks.
- *TypeScript*: `keyof T` and mapped types read a type's fields while checking.
- *Go, Java, C#, Python*: reflection while the program runs (`reflect`, `getFields`,
  `dataclasses.fields`), with its cost and with no check while compiling.
- *CUE*: no reflection struct; definitions are values, and closedness is a property of a
  definition.

**Options and their consequences.**

- **(a) As now:** walks of values, the `notation` list, `Closed`'s `of`, the provided `Self`.
  Nothing new is provided, but each helper has its own trick, and "which fields are data" is
  a hand-kept list of names.
- **(b) One provided `shape`** (proposed): one listed thing in place of several tricks; every
  question about a set is answered the same way. Cost: what `shape` gives (the forms of a
  union, a dependent field, a condition) must be fixed and documented, and it is a second
  thing only the compiler provides beside the `raw_…` primitives.
- **(c) A field on every value** (`v.type`, `v.shape`): shortest, and forbidden by
  CLAUDE.md.
- **(d) Several provided structs** (`fields_of`, `conditions_of`, `is_open`): each smaller,
  but more names that every program sees (the problem of syntax question K).

**Recommendation: (b), after `Self` and the direction of `:` are built**, so that its
first users (`Closed`, `by_fields`, a `repr` derive) can be rewritten on it and measured
against what they replace. Decide then whether `Self` stays a provided name of its own.

---

## 70. The default module's rule: how it is attached (decided 2026-11-23; replaced 2026-11-28, see question 111)

**What it is about.** Types are data: a struct type says what its values must be in a Bool
field `type` (`Span: { lo: Int32, hi: Int32, type: lo <= hi }`), and one rule, written in the
prelude, says that `type` is `true`. Something has to put the program under that rule:
Part 5 of the analysis called it "the one hook".

**Decided and built.**

- The rule is `Sound: { [k, true] for k in r"type" };` in `prelude.graph`: a rule over the
  one name `type` (question 69).
- The hook: **every struct written in a file of the program holds the prelude's `Sound`**
  (its rule pieces are added where the braces are worked out, `eval.rs`, `make_struct`).
  Structs written in the prelude do not: it is where the rule is stated. Depth comes from
  this: a struct inside a list or inside another struct was written in the program too.
- What the coordinator first sketched, `Sound: { [k, { type: true } & Sound] for k in r".*" }`
  applied to the program's top-level names, was built and measured first, and rejected for
  three reasons: (1) a rule over every name makes every name readable (question 69: "a name
  nobody gave, read under a rule, waits"), so a misspelt field would no longer be an error
  anywhere in a program; (2) `{ type: true } & 3` is nothing, so every plain member would
  need its own exception; (3) it reached the prelude's own lists and operators, and broke
  the sharing of equal structs (`twins.rs`). The rule over the name `type` alone has none of
  these: a misspelt field is still an error, plain values are untouched because they are not
  structs, and a struct without a `type` has nothing for it to say.
- A rule is now part of the key by which equal structs are shared (`twins.rs`) and of a
  definition's key (`strict.rs`), so holding the rule costs no sharing. A rule about none of
  a list's own fields does not stop a struct pattern from being read as a set of lists.
- Consequences: `{ type: 1 }` and `{ type: false }` written in a program do not build; `({ lo:
  1, hi: 2 }) is Span` is `false` (a struct pattern asks for the fields it names, `type`
  among them); `(Span & { lo: 1, hi: 2 }) is Span` is `true`. In Rust a `type` that depends on
  an input is a test at the door (`new` returns `Err`), and the `type` itself is a stored
  `bool` output that is always `true` (left: a Rust programmer would not store it).

**Open for the designer:** whether a file may state its own rule instead of `Sound` (Part 3,
"how a file says of itself which set it is in"); whether the hook should be "every struct
written in a file" (built) or "every top-level name of a file, deep" once a rule over every
name no longer makes every name readable.

---

## Built 2026-11-22: ranges that include their end, and the set of a range (ergonomics round)

Asked for: "ergonomics, like ranges of integer shorthand syntax, for infinite lists and such".
Two things were built, because each is only a shorter or cheaper way of saying what the book
already said; everything that would change what the language means is in questions 58 to 61.

- **`a..=b`** is short for `a..b + 1`: the list that has `b` in it. `1..=7` is
  `[1, 2, 3, 4, 5, 6, 7]`; `xs[..=3]` and `xs[1..=3]` are the same shorthand in the brackets
  after a list. The spelling is Rust's, since `0..5` (without the end) was already Rust's and
  the language lives inside Rust (question 61, point 3, asks you to confirm it).
- **A range of whole numbers as a set is `in` and the range**: `Digit: in 0..=9;`,
  `[Str; in 1..=16]`, `day: in 1..=31`, `match score { in 90..=100 => …, in 0..90 => … }`,
  `n is in 0..=9`. Nothing new was needed in the language: `in xs` was already "the members
  of the list `xs`" (section 2), and a range was already a list. What was missing was the
  compiler: it kept every member, so `in 0..65536` did not finish. Now the set of a run of
  whole numbers is kept as its two ends (it is the same set as `Int & >= 0 & < 65536`), the
  check that a `match` covers its value sees arms written this way, an input said to be in a
  range is a Rust integer tested with `matches!(day, 1..=31)`, and `i is in 0..n` with `n`
  arriving while the program runs is two comparisons, with no list made.

So a list range and a set range do not clash: `0..5` is always the list, and `in 0..5` always
the set of its members, by the rule `in` already had. The other reading (a range written
alone is a set where a pattern is expected and a list elsewhere, as in Rust and Swift) would
have given one piece of text two meanings by place, which section 1 rules out: a type and a
value are the same kind of thing, written in the same places.

The book has a new subsection "Ranges" in section 4, and a table "Said with what is there" in
section 10: how to say `all`, `any`, `contains`, `count`, `take`, `drop`, `last`, `flatten`,
the smaller of two, and a default for a missing value with what the language already has (each
row is a test in `tests/sections/s04_ranges.rs`). No library field was added; question 61,
point 4, says why.

## 58. May a list go on without end? (`1..`, endless ranges, lists made by repeating a step) — decided 2026-11-22

**Decided (the designer, against the recommendation below):** "you describe it as if the data
already exists using an infinite for loop; if you store the first five elements in another
value and that value is at runtime, then it needs to store that, otherwise compile time." The
rule is now **every read ends, and everything kept ends** (Part 4 of the types-as-data
analysis):

```
naturals: [n for n in 0..];             // 0.. is the set of whole numbers from 0 up
squares:  [n * n for n in naturals];
first5:   squares[..5];                 // [0, 1, 4, 9, 16], kept
ones:     [1, ..ones];                  // a list that mentions itself after a member written first
```

- A description is lazy: only the members read are worked out. `xs[i]`, `xs[..k]`, `xs[a..b]`,
  `xs[a..]`, `first`, `rest`, a `for` that keeps every member, `[a, ..xs]`, and
  `match xs { [h, ..t] => … }` work; a part (`xs[..k]`) is a `List`.
- Reads that need the end are refused when compiling (`E-NO-END`, with "take a part first,
  `xs[..n].len`"): `len`, `sum`, `min`, `max`, `sorted`, `reversed`, `enumerated`, `==`, `<`,
  `is` any set of lists, `[.._, last]` (does not fit), a `for` with a filter or a pattern that
  may not fit, a field (kept) and an export ("export a part, `xs[..n]`").
- Still nothing: `xs: [..xs]`, `a: b; b: a;`, `{ n: n - 1 }`, and a set of lists that never
  ends (`zs: [Int32, ..zs]`). `List` stays the lists that end.
- Rust: a part known when compiling is a constant array; `squares[k]` with `k` from Rust is the
  body at `k` (`k * k`, no list); `squares[..k]` is the range `0..k` mapped and collected where
  it is kept. Nothing endless is stored.
- With it the designer decided that **`a..b` is a set** of whole numbers, not a list (also
  question 36): `Digit: 0..=9` is a pattern with no `in`; `in a..b` is the same set (`in` of a
  set is the set; the book drops it); a list of a range is `[x for x in a..b]`; `xs[1..3]`
  still cuts a list; `for i in 0..n` walks the set from its least member up, since whole
  numbers have an order (any set of whole numbers with a least member is walked so: `Nat`,
  `in [3, 1]`, `Int & % 2 == 0 & >= 0 & < 10`); `0..` is the set with no end.
- Built; tests in `crates/graph-compiler/tests/sections/s08_lists_with_no_end.rs`,
  `s04_ranges.rs`, `s04_data.rs` and `crates/graph/tests/lists_and_rules_rust.rs`.
- Left open (Part 4's open points): a struct that combines with itself describing an endless
  list (kept refused); `zip` rewritten on `first` and `rest` so a list with no end can be
  zipped with one that ends (today `zip` reads `len`, so it is refused); an exported endless
  field as a Rust iterator.

The analysis as it was before the decision:

**Where things stand.** Every list ends. This is rule 3 of the "total" design you accepted on
2026-11-21: a name that mentions itself holds only what can be built in finitely many steps.
So `ones: [1, ..ones];` builds nothing and does not build, a list's `len` is always a whole
number, and `1..` written alone is refused with "a range needs an end". (`xs[2..]` is fine: it
is a part of a list that ends.) This question is here because the request for this round named
"infinite lists", and adding them would undo that rule, so it is yours to decide and nothing
was built.

**What an endless list would be.** A list whose members are worked out as they are read, and
which never reaches the empty list:

```
naturals: 0..;                            // 0, 1, 2, 3, …
evens:    [n * 2 for n in naturals];      // 0, 2, 4, …
powers:   [1, ..[p * 2 for p in powers]]; // 1, 2, 4, 8, …
ten:      evens[..10];                    // the first ten: read ten, stop
```

**What other languages do.**

- *Haskell*: every list is worked out as it is read and may go on for ever: `[1..]`,
  `take 10 (iterate (*2) 1)`, `zip xs [0..]`, `cycle xs`. Nothing in a list's type says
  whether it ends, so `length [1..]`, `sum [1..]` and looking for a member that is not there
  run for ever, and the compiler cannot warn.
- *Clojure*: the same idea (`(range)`, `(iterate inc 0)`, `(take 10 …)`), and the same trap:
  `(count (range))` never returns.
- *Rust*: keeps two kinds apart. `1..` is an iterator, something that hands out the next
  member when asked; a `Vec` or a slice always ends. What needs the end (`len`, sorting,
  indexing from the back) exists only on the kind that ends. `(1..).take(10)` turns the first
  kind into the second.
- *Python*: lists end; generators (`itertools.count()`, `islice`) may not. `len` of a
  generator is refused, but `sum(count())` runs for ever.
- *CUE*, the closest relative of this language: there are no endless lists at all. An "open
  list" `[...int]` is a *set* of lists that each end, which is this language's `[Int32; _]`,
  and "from 1 up" is the bound `>=1`. CUE programs always finish.
- *Ada*: a range always has two ends (`range 1 .. 10`); a range type is a set, as `in 1..=10`
  is here.

**What it would cost here.**

1. *The rule itself.* "Built in finitely many steps" would no longer be what a name that
   mentions itself means. `ones: [1, ..ones]` would have to be a value, and then so would
   `a: b; b: a;` or a reason why not: questions 9, 21 and 41, which rule 3 closed, open again.
2. *`len` and everything that reads to the end.* `len`, `sum`, `min`, `max`, `sorted`,
   `reversed`, `==`, `repr`, `v is in xs`, and asking whether a list is in a set of lists
   (`xs is [> 0; _]` reads the members once, front to back) have no answer for an endless
   list. Either the language has two kinds of list again (`Finite`, removed two days ago with
   question 48, comes back, and every one of those fields asks for it), or these do not
   finish and the compiler stops them with its work budget, at a place that is hard to
   explain.
3. *Static = dynamic.* What is known is worked out by the compiler, and the same statement
   must mean the same as the program runs. An endless list that arrives or is made while the
   program runs needs members worked out on demand in the generated Rust: a closure or an
   iterator kept for each such list. Today "laziness is what the language means, not how it
   runs" (section 13), and a list is a `Vec` or a fixed pool. A machine with no heap (the
   sensor, section 14) could not hold one.
4. *Rust's side.* A list crosses to Rust as a `Vec`, an array or a pool. An endless one would
   need its own Rust form, and a list from Rust could not be one.

**What endless lists are used for elsewhere, and how each is said today.**

| Elsewhere | Here, today |
| --- | --- |
| `zip xs [0..]` (each member with its position) | `xs.enumerated` |
| `take n (iterate step x)` (repeat a step `n` times) | a list that reads itself, with its length said: `powers: [1, ..[powers[i] * 2 for i in 0..63]];` |
| `[1..]` as "every whole number from 1" | the set `Int & >= 1` |
| `cycle xs` (round and round) | `xs[i % xs.len]` |
| "the first member that fits", in a list with no end | a struct that combines with itself, given a number of steps it may take (section 8) |
| events that keep arriving | Rust settles the struct as often as it likes; `last` gives back what the pass before worked out (question 45) |

In each case the bound that an endless list leaves unsaid is said where the list is made.
That is the same trade the language makes everywhere else: a wide thing is narrowed before it
is used.

**Options.**

- **(a) Keep the rule: every list ends.** Nothing changes. `a..` stays a way to say "to the
  end" inside `xs[a..]` only.
- **(b) Lists may be endless, as in Haskell.** `0..` is a list. Costs 1 to 4 above, all of
  them.
- **(c) A second kind beside lists**, as Rust has iterators beside `Vec`: something with a
  `first` and a `rest` and no `len`, which `for` may walk only under a bound, and of which
  only `s[i]` and `s[..n]` are read. Costs 1 (it still needs a value that is not built in
  finitely many steps, so rule 3 gets an exception for this one shape), 3 and 4; avoids 2.
  It adds a second thing `for` walks, where section 7 says lists are the only one.
- **(d) `1..` only as a set**: allow `in 1..` to mean `Int & >= 1`. Then `in` would accept
  something that is not a list, in this one spelling: a special case, to save writing a
  bound that is already shorter.

**Recommended: (a).** The uses are covered, each by something the language already has, and
the cost of (b) or (c) is the rule that makes every check in the compiler finish. What the
request asked for in ranges is met by `a..=b` and `in a..=b` (above). If the idiom for
repeating a step, `[start, ..[seq[i] … for i in 0..n]]`, turns out to be too clumsy in
practice, a shorter way to write *that list, with its length said* is a much smaller
question than endless values, and can be asked on its own.

**On hold:** nothing. `1..` stays refused with the message that says why.

## 59. A shorter way to give a struct its fields and read one

**The problem.** Using a struct that computes something is always this shape: parentheses,
the struct, `&`, braces, parentheses closed, a dot, a field.

```
words: (split & { text: line, by: " " }).parts;
label: (join & { parts: names, by: ", " }).text;
f5:    (fact & { n: 5 }).value;
```

The parentheses carry no information: they are there only because `.` binds more tightly than
`&`. The shape is written 48 times in the book, and it nests badly:

```
(join & { parts: [(attr_html & { a: x }).html for x in o.attrs], by: "" }).text
```

This is the most common clumsy thing in the tour, the library and the case studies, well
ahead of anything about ranges.

**What other languages do.**

- *CUE* has exactly this shape, `(#Join & {parts: xs}).text`, and no shorthand. CUE code
  works around it by naming the middle step.
- *Jsonnet*, a language of structs like this one, lets braces follow a value directly:
  `base { n: 5 }` is short for `base + { n: 5 }` (its "combine"), and a field can be read
  from the result, `base { n: 5 }.value`.
- *Nix*: `(fact { n = 5; }).value`, the same parentheses problem.
- *Rust, Swift, Kotlin*: `Point { x: 1, ..base }`, `base.copy(x = 1)`: braces or brackets
  straight after a name to give fields.
- *Elixir, F#, Hack*: a "pipe" mark that feeds a value into the next step
  (`names |> join(", ")`), which reads left to right but needs each step to have one main
  thing it is given.

**Options.**

- **(a) Keep it.** Nothing new to learn; the parentheses stay.
- **(b) Braces straight after a value narrow it**: `S { … }` is short for `(S & { … })`, and
  binds as tightly as `.`, so a field is read from it directly.

  ```
  words: split { text: line, by: " " }.parts;
  label: join { parts: names, by: ", " }.text;
  f5:    fact { n: 5 }.value;
  kitchen: Room { w: 3, h: 4 };
  join { parts: [attr_html { a: x }.html for x in o.attrs], by: "" }.text
  ```

  It is only notation: what is given, what is read and what is refused are `&`'s. Costs: the
  value a `match` looks at cannot be written this way without parentheses, since `{` after it
  starts the arms (the book already says so for a struct written there); and it looks like
  the notation other languages use to make a value from a type or to run a step, which you
  have objected to before ("our 'function call' esque notation", 2026-11-20, then about
  `..`). It is `&`, and the book would say so in one line, but the look is yours to judge.
- **(c) A struct read where a value is wanted gives its `value`.** `fact & { n: 5 }` would
  stand for its field `value`. Shorter still, but a rule about one field name, and `join`
  reads `text` and `split` reads `parts`: either they are renamed or the rule has a list.
  A special case; not recommended.
- **(d) A pipe mark**, `names -> join.parts`: needs to say which field the value goes to and
  which is read, so it is no shorter than (b) and adds a mark.

**Recommended: (b)**, or (a) if the look is wrong to you. (b) removes the parentheses, which
say nothing, and adds no meaning. It should be decided together with whatever the general
review of the language says about the same shape, so nothing is built.

**On hold:** rewriting the library, tour and case studies in a shorter form.

## 60. `if c then a else b`

**The problem.** A choice between two values on a Bool is a `match` with two arms:

```
min: match first <= rest.min { true => first, false => rest.min },
```

The library writes this nine times. `if`, `then` and `else` are already words of the language
that cannot be names (section 2), but nothing uses them.

**Proposed.** `if c then a else b` is short for `match c { true => a, false => b }`:

```
min: if first <= rest.min then first else rest.min,
```

Nothing else comes with it. `c` must be a Bool, both results are checked as arms are, and
there is no `if` without `else`: it would be a `match` that leaves `false` out, which
question 46 refuses. A chain is `if a then x else if b then y else z`.

**What other languages do.** Haskell, ML and Kotlin have `if … then … else …` as a value in
this form; Rust has `if c { a } else { b }`; Python `a if c else b`. CUE has no such form and
uses a guard on a field (`if c { … }`) or a default mark instead.

**Consequences.** Two ways to write one thing, which the book would state as "short for" in
section 5. A `match` on a Bool stays valid. No change to what builds.

**A shorthand for "this, or that when it is absent"** is a separate entry of the prelude's
binary table, `a ?? b`, because there is one absent value, `None` (question 54):
`(get: { from: m, at: k }).value ?? 0`. It is not a form of `if`.

**Recommended:** add `if … then … else …` as that shorthand. Not built: it is new notation
that was not asked for by name.

## 61. Smaller points about ranges and the fields of a list

1. **A range with a step** (`0, 5, 10, 15, 20`). Kotlin writes `0..20 step 5`, Python
   `range(0, 21, 5)`, Haskell `[0, 5 .. 20]`, Rust `(0..=20).step_by(5)`. Here it is a walk,
   `[i * 5 for i in 0..=4]`, and as a set `in [i * 5 for i in 0..=4]` (or `Int & >= 0 & <= 20`
   with the condition `n % 5: 0` in a struct). Built: nothing new. Recommended: leave it; the
   walk says what the members are without a second notation for ranges.
2. **A range that goes down.** `5..0` is `[]`, as in Rust, not `[5, 4, 3, 2, 1]`. Going down
   is `(0..5).reversed`. Recommended: keep.
3. **The spelling of "including the end".** Built as Rust's `a..=b`. Swift writes `a...b` and
   `a..<b`; Kotlin and Ruby write `a..b` for *including* the end, the opposite of what `0..5`
   means here. Since `0..5` already left the end out, as in Rust, and programs sit inside
   Rust, `..=` adds the least. Please confirm.
4. **Every field the library gives a list is a name no struct may use.** `sum`, `min`, `max`,
   `sorted` and `reversed` are reserved (section 10; question 22). So each list field added
   takes a word from every program: `last` (the last member) is the obvious one to add, and
   it is the name of a kept field in the sensor case study, which would stop building;
   `product`, `mean` and `count` would be lost the same way. (A test written for this round
   named a field `sum` and was refused.) So no list field was added, and the book got the
   table "Said with what is there" instead. Options: (a) keep; (b) a library field's name is
   reserved only on the kind of value that has it, so a struct that is not a list may have a
   `last` or a `sum`, and `{ sum: … }` is refused only where the struct is also a list;
   (c) keep the rule and add no more list fields, ever. Recommended: (b), then add `last` and
   `product` as ordinary definitions in the library (`last: match len { 1 => first, _ =>
   rest.last }`).
5. **Which sets can be listed** (question 36). `in 0..=9` and `Int & >= 0 & <= 9` are the
   same set, and the compiler now keeps them the same way, but only the first has `len` and
   `members`, because only it was made with `in`. If question 36 is answered "a set that the
   compiler can see is finitely many known values can be listed", a set of whole numbers
   with two known ends should be one of them, in rising order.
6. **A range's end that arrives while the program runs.** `i is in 0..n` is built (two
   comparisons, no list), and `[k for k in 0..=n]` is a walk over a list made as the program
   runs. A *field* said to be in such a range, `{ n: UInt8, i: in 0..n }`, is checked when
   both are known to the compiler, but given by Rust it was tested only against the largest
   `n` could be (`0..=254`), so an `i` of 200 was let in under an `n` of 4. That hole is older
   than this round, and is closed by refusing the struct ("not built yet") until the door can
   test one input against another; `{ from: Int32 & <= to, to: Int32 }` (section 3's
   `Window`) given by Rust has the same gap and is already refused. Nothing to decide; it is
   listed in section 16.

## Questions from the HTML library (2026-11-22)

The HTML library (`crates/graph-html/html.graph`, book section 15) is written with what the
language has: an element is a struct, its attributes are fields, what is inside is `body`.
Questions 62 to 67 are what writing it, the daisyUI components, the reactive page and the
to-do demo raised. Each is built in its option (a), which adds nothing to the language.

## 62. A shorter way to put one element inside another

**The problem.** You wrote the model as you would like to read it:

```
element: p & {h1 & {body: f"Hello {name}"}}
```

That does not mean anything today: braces hold fields, and `h1 & { … }` there has no name.
What is built is the nearest thing the language can say, and it says `body` once per level:

```
element: p & { class: "lead", body: h1 & { body: f"Hello {name}" } };
```

For a real page that is a `body:` and a pair of brackets on every line that nests:

```
view: main & { body: [top_view, div & { class: "body", body: [side_view, talk_view] }] },
```

HTML itself says neither word: `<main>…<div class="body">…</div></main>`.

**What other languages do.**

- *Elm, and its many copies*: an element is given two lists, attributes and children:
  `div [ class "body" ] [ sideView, talkView ]`. No word for "children", but two brackets
  always, even when one is empty.
- *JSX (React)*: the HTML notation itself inside the language, `<div className="body">{side}{talk}</div>`,
  turned into calls by a preprocessor. Reads as HTML; costs a second grammar.
- *Kotlin's HTML builders, Swift UI*: the children are the statements of a block after the
  element: `div(classes = "body") { +side; +talk }`. Needs blocks that collect what is
  written in them, which those languages added for this.
- *Hiccup (Clojure)*: an element is a list: its name, then optionally a map of attributes,
  then the children: `[:div {:class "body"} side talk]`. Plain data, no syntax of its own.
- *Jsonnet and CUE*: only fields, like here; HTML libraries in them write `children: [...]`.

**Options.**

- **(a) Keep it** (built). `body:` is said at every level.
- **(b) Braces straight after a value narrow it** (question 59's option (b)), which removes
  the `&` and the parentheses everywhere, here too:

  ```
  element: p { class: "lead", body: h1 { body: f"Hello {name}" } };
  view:    main { body: [top_view, div { class: "body", body: [side_view, talk_view] }] };
  btn { color: "primary", body: "Save" }
  ```

  It does not remove `body:`, but an element then looks like `p { … }`, close to what you
  wrote, and it is one decision for the whole language, not one for HTML.
- **(c) What is inside is the element's members, as a list's.** The language already says a
  list is a struct, and that a struct may be a list and have other fields too
  (`[1, 2] & { colour: "red" }`, section 10 "Stores"). So an element could *be* the list of
  what is inside it, with its attributes as its other fields, and no new notation:

  ```
  element: p & { class: "lead" } & [h1 & [f"Hello {name}"]];
  view:    main & [top_view, div & { class: "body" } & [side_view, talk_view]];
  ```

  This is Hiccup's shape, and the nearest to yours: the brackets are the nesting. Costs: an
  element with one text inside is `p & ["hi"]`, with brackets; an element is then a list,
  so `len`, `first`, `rest`, `sum` and the others are fields of it that are not attributes
  (the renderer leaves them out, as it leaves out `element` today); and a list with other
  fields fits no store (section 10), so such an element has no Rust form of its own, which
  costs nothing here, since Rust is given its `nodes` and its `html`, never the element.
  With (b) as well it is `p { class: "lead" } & [h1 & [f"Hello {name}"]]`.
- **(d) A field without a name in braces is the `body`**, exactly what you wrote. It is a
  rule about one field name, built into the notation: a special case, and "body" would have
  to mean the same in every struct. Not recommended.

**Consequences.** (a) and (b) change nothing in the library. (c) changes what an element is:
`body` goes, the renderer walks the element itself, a component's `view` is such a list,
and the book's section 15 and the examples are rewritten; nothing in the compiler changes.

**Recommended:** decide question 59 first. If (b) there is taken, take it here and stop:
`p { body: h1 { … } }` is then the general notation doing its work. If you want the page to
read with no `body:` at all, (c) is the one that needs no new rule; I would try it on the
reactive page and the demo before deciding, since "an element is a list" has to feel right
when read, not only be sound. Nothing beyond (a) is built.

**On hold:** rewriting the library and the examples in a shorter form.

## 63. Elements are names like any other, and they are short common words

**The problem.** The library defines `a`, `b`, `i`, `p`, `q`, `s`, `u`, and `html`, `body`,
`title`, `header`, `label`, `main`, `time`, `code`, `link`, `form`, `input`, `table` … as
names at the top of a file, because that is what makes `p & { … }` read as HTML. A program
that includes the library has all of them. Two rules of the language then bite, and each
bit me while writing the library and its examples:

1. **In a pattern, a name defined at the top of a file means its set** (section 4). So with
   the library included,

   ```
   authors: [a for [a, w] in comments];
   ```

   no longer names the first of each pair `a`. It asks for pairs whose first member is an
   `a` element, finds none, and gives `[]`. Nothing is refused. The reactive page had exactly
   this line; it now says `[who, said]`.
2. **Inside braces, a name finds the nearest field of that spelling** (section 3), and an
   element's fields are named like elements and like the things around them. Each of these
   was written wrongly first, and each built and gave an empty or wrong page:

   ```
   document: { title: "", body: [], html: …,
       view: html & { … },                          // `html` is this struct's field: `^html`
           title & { body: title }                  // the element is `^title`
           body & { hx_ext: "morph", body }         // inside `html & { body: [ … ] }`: two levels out
   card: { body: [], view: div & { body: div & { body: [ …, body, … ] } } }   // which `body`?
   item: { id: Str, view: li & { id: f"item-{id}", … } }                      // the `li`'s own `id`
   ```

   The rule is doing what it says. But a page is the place where the same few words (`body`,
   `title`, `id`, `class`, `label`, `header`) are both what you have and what you are making.

**What other languages do.**

- *Rust* has rule 1 (a constant's name in a pattern is a test) and avoids the accident by
  spelling: constants are `UPPER_CASE`, and the compiler warns when a pattern's name looks
  like one or the other wrongly.
- *Elm, Haskell*: constructors are capitalised by the grammar, so a lowercase name in a
  pattern is always a new name.
- *Elm's Html, Kotlin's html, Python's dominate/htpy*: elements are ordinary lowercase names
  in a module, and the usual advice is to import them under a name (`Html.div`, `H.div`) or
  to import only those used. Those that export everything (`a`, `i`, `p`, `s`) are a known
  source of clashes with loop variables.
- *JSX*: lowercase tags are HTML, capitalised ones are yours; they live in a notation of
  their own, so they clash with nothing.

**Options.**

- **(a) Keep it** (built): lowercase elements, included unqualified. The library's own
  patterns avoid element names, and the book says so in section 15. A program's own struct
  cannot be called `header`, `title` or `form` and still use that element: its statement
  hides the included name in the whole file, and `^header` does not reach it (the reactive
  page's `header` is now `banner`).
- **(b) Elements under a name always**: `include "html.graph" as h;` and
  `h.p & { body: h.h1 & { … } }`. Safe from rule 1, not from rule 2 (`body` and `id` are
  fields either way), and further from what you wrote. It does not build today, for a
  reason that is rule 1 again: under `as h` the file's names are fields of `h`, not names
  at the top of a file, so the library's own tests by name (`color is State: true`) turn
  into patterns that make a new name, and are refused. A file that tests against its own
  sets cannot be included under a name.
- **(c) Capitalised elements**: `P & { body: H1 & { … } }`. Safe from rule 1 by the
  convention the book already follows for sets (`Point`, `Str`), not from rule 2.
- **(d) A change to rule 1**: a bare name in a pattern is refused when it is a top-level
  name *and the same name is read inside the scope the pattern makes*. In
  `[a for [a, w] in comments]` the pattern's `a` tests and the result's `a` reads the
  element: almost certainly a slip. It is a refusal, not a new meaning; the test is still
  written `_ & a` or `^a`-style when meant. It would not catch a pattern whose name is not
  read (`[w for [a, w] in comments]` would still keep nothing).
- **(e) A change to rule 1 the other way**: a bare name in a pattern always makes a new
  name; testing against a set is always written with `&` (`_ & Str`, `s & Odd`). Then no
  library can change what a program's patterns mean. Costs: `match v { Str => …, Odd => … }`
  becomes `match v { _ & Str => … }`, in every book example that tests a set by name; it
  undoes "follows Rust's rule" (decided 2026-11-21).

**Consequences.** Rule 2 is not something to change for HTML's sake; what would have helped
is being told. A check that fits the language: *a field that mentions only itself is
refused where it is written* (today `{ body: [body] }` is an empty value found only when
read). That is question 51's subject ("what must the compiler be able to see").

**Recommended:** (a) with (d). The look is the one you asked for, and the one silent
failure that changes a program's meaning from outside becomes an error at the line. I would
not take (e): tests by name are most of what `match` is for. Not built beyond (a).

## 64. A field with a usual value (decided 2026-11-25: the usual values are copied in with `..`, and `:` checks them; built the same day)

**The problem.** A daisyUI button has a colour, a size and a look, each with a usual value,
and one wants to say only what differs. A plain element is given its fields by narrowing:

```graph
p: { class: "lead", body: "Hello" }                       // an element: narrowed
Button: { color: Color, size: Size, look: Look, body: Html, … };
button_defaults: { color: "neutral", size: "md", look: "solid" };
```

Narrowing alone cannot give a usual value. `Button: { size: "md", … }` says `size` *is*
"md", so narrowing it by `{ size: "lg" }` is a contradiction. And `Button: { size: Size, …
}` says `size` is some size not known yet, so `Button: { body: "Save" }` has a class that is
not known. Section 3's answer is to copy a struct that has every field and replace the ones
that differ, with `..`. A field written beside `..` is not checked against the one it
replaces, so on its own a copy lets `size: "huge"` through, and each component had to repeat
the check as a condition (`size is Size: true`).

**Decided (the designer, with the direction of `:`, question 49).** The two are used
together, each for its own job:

```graph
save: Button: { ..button_defaults, color: "primary", body: "Save" };
huge: Button: { ..button_defaults, size: "huge" };        // error at this line
```

- `..button_defaults` fills the fields the braces do not write (`size`, `look`), as Rust's
  struct update does. The usual values are plain values, written once, and copied in.
- `Button:` checks every field of the result against `Button`: `size: "huge"` is not a
  `Size`, and the error is at that line, naming `size`, what `Size` allows and what was
  written.
- No value "gives way" to another: a field still has one value, and narrowing still only
  narrows. Nothing new is added to the core; the components drop their repeated conditions.

**What other languages do.**

- *CUE* (the closest relative) has a mark for it: `size: *"md" | "xs" | "sm" | "lg"` says
  "one of these, and `md` if nothing else is said". Unifying with `size: "lg"` gives "lg".
- *Nickel*: `size | default = "md"`; merging with a value that is not a default wins.
- *Dhall*: record completion, `Button::{ color = "primary" }`, fills the rest from a
  `default` record that the type carries and checks the result against the type: the
  decided form, with the defaults named apart from the type.
- *Jsonnet*: objects inherit, `btn { color: "primary" }`, with no check of the result.
- *Rust*: `Button { color: Primary, ..Default::default() }`: copy and replace, checked by
  the struct's type, as decided here.

**Options that were weighed.**

- **(a) Copy alone**, with a condition in each component to check it: works, but the check
  is written twice and its error does not say which field.
- **(b) A default that narrowing respects** ("this value, unless narrowed otherwise", as CUE
  and Nickel): one notation for elements and components, but a value that gives way is a
  change at the core, and it touches "a struct with an empty field is empty" (question 2).
- **(c) Copy everything**, elements included: one notation, no check.
- **(d) `..` to fill, `:` to check** (decided): two notations, each with one meaning already
  in the language; the check comes from the direction of `:` and needs nothing new.

**Built** with the direction of `:` (question 49): nothing of its own was needed, since the
copied fields are pieces of the braces on the right and are checked as the written ones are.
`huge` above is `E-NARROW` at `size: "huge"`: "`Button` says `size` is `Size`, and
`"huge"` is not in it". Book: [Copying](book/src/set-operations/copying.md), "Copying, then
checking".

**Consequences.** Components are written `Name: { ..name_defaults, … }`. A component's
usual values live in a plain struct beside it, which a program can copy, change or read
like any value. `Button: { color: "primary" }` without the copy is still a `Button` whose
size is not known yet: it is the fill that gives the usual values, never the set.

## 65. What a notebook shows, and what it shows for an element

**Built.** A value says how it is shown with two fields: `content_type`, a MIME type, and
`value`, the text of that type (book section 10, "What a value is shown as"). `Html` already
was such a value; `Markdown`, `Svg` and the plots are the same and need nothing from the
notebook but a way to draw each type. Everything is also shown as text
(`docs/notes/NOTEBOOK_OUTPUTS.md`).

**The questions.**

1. **An element is shown as a struct.** Decided 2026-11-23 (below, "HTML is one set"): every
   element and component is an `Html`, with its text in `html`, so the notebook shows it as
   a page by the one rule it already had.
2. **One cell, one value.** Jupyter cells can show several things (`display(a); display(b)`).
   Here a cell has one value; a list of two plots is a list, shown as text. Options: (a)
   keep; (b) a list whose members each have a `content_type` is shown as each in turn; (c) a
   library struct that lays values out (`{ ..row, of: [plot, table] }`), made of HTML.
3. **`Markdown` and `Svg` are not `Template`s**, so `Markdown & t"…"` does not work as
   `Html & t"…"` does; they are `Markdown & { value: f"…" }`. A program cannot define a set
   as `Template & { content_type: … }` itself: the library may leave `format`'s `with` open,
   a program may not ("`format` with a list not known when compiling"). Either the two move
   into the language's library beside `Html`, or the check learns to pass a template whose
   holes are still open.

**Recommended:** 1 (b), as a button, not as the default, so the rule stays one rule; 2 (b),
which is the same rule applied to each member; 3: move `Markdown` and `Svg` into the
library beside `Html` (two lines), which I did not do because the web notebook lists the
library's names and its tests were not mine to change.

## 66. Who works out what changed on a page — decided 2026-11-23

**Decided (yours):** "Html and nodes are the same thing": the tree of elements the program
writes is the data the patcher compares. There is no flat list of nodes and no `render`.
Rust works out what changed: `graph_html::patch::diff` compares two trees of elements, by
`key`, else `id`, else place. The runtime that keeps state (`graph_html::App`) keeps the tree
it walked from the program's values; Rust that `graph!` generates gives an element (an
`Html`) as its finished text, its `html`, and `graph_html::patch::parse` reads that text back
as the same tree (an element known there by its `id`: `key` is not written out). The
compiler knows nothing of HTML. What was option (b), the compiler giving the ops itself, is
not wanted now; the two compiler pieces it needed stay as they were (book, "What is not
built").

Measured on the reactive page in Rust (1000 users, 200 comments, release build): see
IMPLEMENTATION_LOG, 2026-11-23.

## 67. Smaller points from the HTML library

1. **Names the language keeps and HTML wants.** `type`, `min`, `max` are fields every value
   has, and `for` is a word of the language, so the attributes are written `type_`, `for_`,
   `min_`, `max_`: a `_` at the end of a field's name is left out of the attribute's
   (Python's convention, Elm's `type_`). The same in `json` (`type_` is `"type"`, which
   Vega-Lite needs). `tag` was a word too, so the field that says which element a struct is
   is `element`. (Since 2026-11-27 the word is `id`, not `tag`: the attribute `id` is still a
   field, `div: { id: "app" }` and `x.id`, and inside braces with a field `id` it is read
   through the value's own name, `m: { id: "modal", … m.id … }`.) Question 61's point 4 (b) would free `min` and `max` on structs; `type`
   would stay. Recommended: keep the `_` rule; it is one rule for both libraries.
2. **`data` is a library name**, so there is no `data` element: a program that includes the
   HTML library would lose the library's `data`. Recommended: leave `<data>` out (it is
   rare); question 57 (what a file shows to those who include it) is the general matter.
3. **Attributes are written in the order of their names**, because that is the order of
   `fields` (section 10). HTML does not care, tests are stable, and it is one less thing to
   decide. A `true` attribute is written alone, `checked` (2026-11-23).
4. **Only two attributes have a set**: `hx_swap` and `method`. Every other attribute takes
   any text, a number or a Bool. More can be added as lines of `attr_value`; each is a
   choice of how strict to be (`type_` differs for `input`, `button` and `script`).
   `hx_swap`'s modifiers (`"outerHTML swap:1s"`) are outside the set and so refused.
   Recommended: add sets as they are asked for.
5. **Found, not changed:** (i) the drawing of a graph (`graph_view`, older than this work)
   builds as a definition and has no value for any real graph: `graph_rows` reads itself by
   a position that arrives (`rows[r]`), and comes out empty. It is ported to elements and
   still does not draw. (ii) A field said to be `Bool`, given a `Bool` that is a member of a
   list from Rust, inside a `for`, is refused ("this may have no value"); the same field
   said to be `_`, or a struct holding the Bool, builds. The demo passes each item as a
   struct for this reason. (iii) `{ ..card, title: name }` with a `name` that arrives does
   not build for Rust: the title is left out when it is empty, which is a part that may be
   there or not (question 66, point 1).

## 68. The fields the compiler still answers itself

**What this is about.** The rule is now: no field of the library is magic, except `fields`
(the one that walks over a struct's members, which the language cannot state). Every other
field is written in the language (`prelude.graph`, `html.graph`), and the compiler works it
out from what is written. Where the program runs, the generated Rust may use Rust's own
`str::split` or `Vec::len`, with a test that the two agree. This question lists every field
the compiler still answers itself, for a value known when compiling, and asks what to do
with each.

**Done in this round.** `split`, `join` and `replace` of texts known when compiling were
answered with Rust's `str::split`, `join` and `replace` (added because the written ones made
the reactive page take 5.8 s). That is gone: they are worked out as written, and the page
takes 0.37 s, because the evaluator was made cheaper instead (a struct given the same values
as one already worked out is that one; a list is cut and read at a position at once; see
IMPLEMENTATION_LOG). `same`, `get`, `starts_with`, `ends_with`, `contains`, `zip`, `data`,
`by_fields`, `Template`, `Html` and the list fields were already written, and are worked out
as written for known values (but point 2).

**What is left**, in four groups.

**1. Fields of numbers, texts, Bools and tags.** A number's `abs` `floor` `ceil` `round`
`float` `float32`; a text's `len` `trim` `upper` `lower` `chars` `int` `float`; `repr` and
`display` of numbers, texts and Bools, and `repr` of tags; and the operators themselves
(`x + y` of two numbers, `==` and `<` of texts and Bools). The library writes a list's
fields because a list *is* a struct: `Cons: { first: _, rest: List, sum: first + rest.sum, …
}` names the list's own fields. A number or a text is not a struct, so a written field has no
name for the value it belongs to. That, not the computing, is what stops most of them:

| Field | Could it be written, given a name for the value? |
| --- | --- |
| `abs` | yes: `match x < 0 { true => 0 - x, false => x }` |
| `floor` `ceil` `round` | yes, from `%`: `x - x % 1` for `x >= 0`, one less below 0 when there is a rest |
| text `len` | yes: `chars.len` |
| text `int` | yes, from `chars` and a table `"0" => 0, …, "9" => 9` |
| `repr`/`display` of a whole number | yes, digits from `%` and `/`, and the same table |
| `chars` | no: it is how a text is seen as a list at all (with joining characters, the primitive pair) |
| `upper` `lower` `trim` | in principle: tables of Unicode's cases and white space (thousands of lines of data) |
| `float` of a number or text, `repr` of a float | no: the nearest float to an exact number, and the shortest digits that read back as the same float (Rust's own algorithms) |
| `+ - * / % == <` of numbers, `==` `<` of texts | no: arithmetic and comparison are the primitives (section 9 says so) |

What other languages do: Haskell's `abs`, `floor` and `show` are written in Haskell, as
class instances, over a few primitive operations (`+#`, `quotInt#`); Rust's `i32::abs` is
Rust over compiler intrinsics; Smalltalk's numbers are objects whose methods are written in
Smalltalk, down to a set of "primitive" methods the VM provides. All three name the value a
method belongs to (`self`, or the instance's argument), and keep a short, listed set of
primitives.

Options:
- **(a) A struct per kind that names the value, and a short list of primitives.** The library
  writes `number_fields: { of: _, abs: match of < 0 { true => 0 - of, false => of }, floor:
  …, repr: … }`, and `x.abs` reads `(number_fields & { of: x }).abs`, as `2.mul` already
  reads `number_operators.mul`; the same for `text_fields`. What can be written is written
  (the rows marked yes). What cannot is a named list of primitives in the book (section 10):
  arithmetic and comparison, a text as its characters and back, a number as the nearest
  float, a float's shortest digits. Consequence: one more rule (how a value's own fields are
  found: its kind's struct, with `of` the value), which is the rule lists already follow;
  some fields get slower in the evaluator until it is made cheaper for them.
- **(b) Declare all of group 1 primitive.** The book lists them as the compiler's, as it now
  lists arithmetic. Nothing changes in the code; the "no magic" rule gets a list of
  exceptions about thirty long.
- **(c) Leave it as it is.** The fields stay where they are, and the rule is not true yet.

Recommendation: (a). It is the rule the library already follows for lists, it shrinks the
compiler's part to what is really primitive, and it makes each primitive visible in one list.

*Built in part (2026-11-27, numbers stage 1, question 102):* a number's `binary`, `decimal`,
`f64` and `f32` are written in the prelude, each a struct of its own read with the number as
`of` (`library::OWN_FIELDS`); `float` and `float32` are gone (`f64`, `f32`), and so is the
"nearest float" primitive: `nearest` is written. Every field of an `F64` or `F32` is written.
`abs`, `floor`, `ceil`, `round` of numbers, and the texts' fields, are as before.

**2. A known list's `len`, `sum`, `min`, `max`, `reversed` and `sorted`.** These are written
(`Cons` and `Empty` in `prelude.graph`), and the written ones are what they mean; for a list
whose members arrive while the program runs, a run-time step answers, which is allowed. But
for a *known* list the evaluator still answers them itself (`store_list_field`), because the
written ones are too slow there: `sum: first + rest.sum` goes one field deeper for each
member, and `sorted` is an insertion sort. With the shortcut off, the test of long lists
(`reversed.sorted` of 1 000 members, `sum` and `max` of 20 000) did not finish within 3 GB.
Measured (release): `sum` of 4 000 members 0.13 s; `sorted` of 400 members 1.4 s as written,
0.07 s with `sorted` written as a merge sort (same meaning: stable, and `never` for members
that are `Unordered`), but the merge sort of 2 000 members took 22 s, a cliff not yet
understood. This needs
no decision of yours; it is evaluator work for the next round: work a field that combines
with itself along `rest` out from the end of the list, one member at a time, instead of one
level deeper per member, and write `sorted` as a merge sort. One point does need you: is a
list's `len` its own field, as `first` and `rest` are (what the list is kept as answers it),
or the computed `len: rest.len + 1` that `prelude.graph` writes? Recommended: computed, as
written; the evaluator then keeps it per list as it keeps any field.

**3. `format`.** It is Rust's `format!`: the holes, widths, alignment, fill, signs, bases,
precision and exponents. With group 1 decided as (a), most of it can be written: finding the
holes and reading the spec is work on characters, and padding and aligning is joining texts.
What stays primitive is writing a number's digits (a float's especially). Recommended: once
group 1 is settled, write `format` in the language over those primitives; until then it stays
provided.

**4. `type` and `graph`.** *(Decided 2026-11-22 for `type`: it is not provided; it is an
ordinary field. `graph` is unchanged for now.)* Every value has them: its set, and the drawing of what it is worked
out from. They are what the compiler knows about a value, as `fields` is, and cannot be written
in the language by their nature. Options: (a) they are reflection, like `fields`, and the rule
names all three as its exceptions; (b) they leave the library and become things the REPL and
the notebook show (`:type x`), not fields. Recommended: (b) for `graph` (it is a tool's view,
and has had no value for a real graph for a while, question 67, point 5), (a) for `type`.

The rest is not magic: `fields` (the rule's one exception), a Rust function's `value` (it is
Rust, section 12), and the run-time steps the generated Rust uses for values that arrive.
A set made with `in` (its `members` and `len`) and a map's `len` and `fields` belong to group 1
if (a) is chosen: `members` can be written from the list it was made from.

## 69. Rules: a `for` in braces over a set of names (decided 2026-11-22)

**What it is about.** A program often wants to say something about *every* member of a struct,
whatever the members are called: "every member is a number above 5, at any depth", "every
name ending in `_i` holds an `Int`", or (the library's coming rule) "every value has a `type`
that is true". Until now a struct could only say things about members it names.

**Decided (Part 3 of the types-as-data analysis, adopted):** a `for` in braces over a set of
names that cannot be listed (`Str`, a regex `r"…"`) writes no field. It says what any field
with such a name is:

```
Ints_i: { [k, Int] for k in r".*_i" };               // any name ending _i is an Int
Deep:   { [k, (Int & > 5) | Deep] for k in Str };    // every member, at any depth
bigger: Deep & { a: 6, b: { c: 7 } };                // fine
small:  Deep & { a: 3 };
// error: in `small`, the field `a` has no value: `a` is 3, but `Deep` (line 2) says
// every member is `(Int & (> 5)) | Deep`
```

- Over a list (or a set that can be listed, such as `in ["a", "b"]`), a `for` in braces writes
  a field for each member, as before. A list over `Str` is still refused: a list has an order.
- `&` narrows the fields that are there; `is` and `match` test the fields that are there
  (`({ a: 1 }) is Deep` is `false`, `({}) is Deep` is `true`). A name in two rules, or in a rule
  and written, gets both.
- A name nobody gave, read under a rule, is what the rule says such a field is: not known yet
  (it waits, as `h` of `Room & { w: 10 }` does). A regex rule keeps the check for names outside
  it.
- The pair must be `[k, T]` with `k` the name walked, one `in` part, no conditions
  (`E-RULE` otherwise). `T` may read `k`.
- `fields` stays read-only: a rule writes no field, so `Deep.fields` is `[]`; narrowing
  `fields` (Part 2) is withdrawn. Question 50 is untouched.
- **Question 49 (recorded, not changed):** "and any others" could be *defined* as a copy of
  `{ [k, _] for k in Str }` if braces came to say all their fields; `{ x: Int32, ..Ints_i }` is
  "an `x`, and any names ending `_i`, which are `Int`s". Note that with open structs `&` adds
  fields, so `Deep & { b: { c: 1 } }` with `Deep`'s `T` a union containing a struct can be
  satisfied by adding fields; `is` is the strict test.
- Rust: names known when compiling are a plain struct and the rule costs nothing. A struct
  that is only a rule, given by Rust, is a `graph_runtime::Map<String, T>` when `T` is a Rust
  type (`Int32`, `Str`, `Float64`). Not built, and refused with a message that says so: a map
  whose members are a narrower set than their Rust type (`Int32 & >= 0`), or whose names are a
  regex (both need a door check of each entry), and a rule that mentions itself (`Deep`) with
  names that arrive.
- Built in `crates/graph-compiler/src/book/rules.rs` (`Piece::Rule`); tests in
  `crates/graph-compiler/tests/sections/s07_rules.rs` and
  `crates/graph/tests/lists_and_rules_rust.rs`. Book: [Rules](book/src/for/rules.md).
- Open points of Part 3 still for the designer: whether one notation with two outcomes is
  kept or the rule gets a spelling of its own; how a file says of itself which set it is in
  (a module's own rule); `for` over sets that can be listed in brackets other than whole
  numbers (question 36).

## Decided 2026-11-23: HTML is one set, `Html`

Yours: "Why isn't it just Html & everything." Built so:

- **`Html` (the prelude) is the set of HTML values**, told apart by `content_type: "text/html"`:
  `Html: { content_type: "text/html", text: Str, with: List, html: …, display: html }`. A
  text of HTML with holes is one (`Html & t"<b>{name}</b>"`), and so is every element and
  component of the HTML library. `Html` is no longer a `Template` (an element's `value` is one
  of its attributes, `input & { value: … }`); a `Template` keeps `value`, an `Html` has `html`.
- **A hole of an `Html` is filled as HTML fills it** (`html_part`, the prelude): a text
  escaped, a number written (with its format), an `Html` put in as its `html`, a list each of
  its members side by side. Nothing else is HTML, so a `body` or a hole holding a `Bool`, a
  tag or another struct does not build. `esc` is the one definition of escaping and no
  program uses it; a `Template` that is not `Html`, and `f"…"`, escape nothing.
- **An element is a text of HTML with holes**: `Element: Html & { element: Str, text:
  "<{}{}>{}</{}>", with: [element, attributes, body, element] }` (two holes for the elements
  with nothing inside). Its `html` is so made from its children, each its own `html`:
  `page.html` on the top element is the whole page. Each attribute is an `Html` too,
  ` name="{}"`, its value escaped in its hole.
- **A component is an `Html` written as its `view`**: `Component: Html & { view: Html, text:
  "{}", with: [view] }`. The daisyUI components and the three contracts (`Fields`, `Reducer`,
  `EventLog`) narrow it; a component of a program says `Component & { … }`.
- **An element reads its attributes by a name for itself** (`Element: e & Html & { … }`,
  question 72), not from a provided `fields`.
- **Examples write `page: main & { … }`**, never `Html & main & …`: an element is already
  `Html`. `Html` is written as a set where a field may hold any HTML (`content: Html`).

## 72. Naming the value being defined: `Self` (decided 2026-11-25, not built yet), no `self`, and a name of one's own, `e: …` (built 2026-11-23; `self` and the end of the own name: question 149)

**Superseded in part by question 149 (built 2026-12-03):** every struct has a member `self`,
given by the prelude's `(s: {}).self: s;`; the own name `e: { … }` and its rule are gone. `Self`,
the set, stays as decided below.

**What it is about.** A definition needs a name for the value it describes, and sometimes
for the set it describes. Three things need one:

- The HTML library. An element's `html` must list the attributes somebody gave it by
  narrowing (`a: { href: "/x", class: "link", body: "Go" }` is `<a class="link"
  href="/x">Go</a>`), and the element's definition cannot name them: they are whatever was
  added later.
- "Everything is a struct" (T-types-as-data, Part 6). A type with one stored field writes its
  other fields from the value: `floor`, `display`, and sometimes the value itself (`abs` of a
  number that is not negative is that number). A derive written in the language (question
  29) walks the value's own fields.
- State (question 45). `Stateful: { last: Self | None }` must say "the pass before of
  whatever narrows me", which is a set, not a value: `Counter`'s set when `Counter:
  Stateful: { … }` is written.

### `Self`, and why there is no `self` (decided by the designer, 2026-11-25)

**Decided.** One name that the compiler provides, listed in the prelude's section of what
only the compiler provides (beside the `raw_…` primitives):

- **`Self`: the set of the definition that narrows by this one or copies it in.** Written in
  a definition used on its own, it is that definition's set; copied in with `..`, it is the
  set of the braces it is copied into; narrowed by (`Counter: Stateful: { … }`), it is the
  refining definition's set, `Counter`.

There is **no `self`**. What it was wanted for is already said without it:

- *A field brought by `:`.* Since `:` has a direction (question 49), the fields of the left
  of `A: B` are names inside `B`'s braces: `last` in `Counter`'s braces is `Stateful`'s
  field, read bare. `self.last` would say the same thing longer.
- *The whole value*, every field it has, those added later by narrowing included: the name a
  definition gives its value, `Room: r: { … }` (below). It is chosen by the writer, so a
  struct inside still reaches the outer value by its name, where `self` would mean the inner
  one.

```graph
Stateful: { last: Self | None };
Counter:  Stateful: { clicks: [Inc; _], count: (last.count ?? 0) + clicks.len };
// in Counter, `last` is `Counter | None`, so `last.count` is checked against Counter's fields

Money: m: { cents: Int,
    display: f"{(cents / 100).floor}.{cents % 100:02} EUR",
    owed:    match cents < 0 { true => Self: { cents: 0 - cents }, false => m },
};

described: d: { repr: (join: { parts: [f"{k}: {v.repr}" for [k, v] in (data: { struct: d }).value],
                               by: ", " }).text };
Point: { x: Int32, y: Int32, ..described };      // in the copy, `d` is the Point
```

**What other languages do.**

- *Rust*: `self` is the value a method is given and `Self` the type of the `impl`; inside a
  trait, `Self` is the type that implements it, which is the reading decided here for
  narrowing (`Self` in `Stateful` is `Counter`).
- *Swift*: `self` and `Self` the same way; in a protocol, `Self` is the conforming type.
- *TypeScript*: the `this` type in a class or interface is the type of whatever extends it
  ("polymorphic `this`").
- *Python*: `self` is passed in; `typing.Self` (3.11) is the class it is used from,
  subclasses included.
- *Jsonnet*: `self` is the object after every later `+`, and a later `+` may *replace* a
  field a base worked from, so a base's promise can be broken from outside.
- *Nix*: `rec { … }` fixes names where written; late binding is a hand-written fix-point.
- *CUE*: no `self`; an alias (`X={ … }`) names a value, as the name of one's own does here.

**Options that were weighed.**

- **(a) No provided name; a definition names its value with a pattern name** (`Element: e:
  Html: { … }`, built below). Nothing provided, but each definition picks a name, and no
  name exists for the set, so `Stateful` cannot be written.
- **(b) `self` and `Self` provided.** One spelling everywhere, the same as Rust's. Weighed
  first; `self` was dropped once `:` became directional, since a field brought by `:` is
  then a name in the braces and the whole value has a name of its own already. Two names
  for one thing is one too many.
- **(c) `Self` provided, the value named by a name of its own** (decided): `Stateful` is one
  ordinary line, and nothing else is provided.
- **(d) A field of every value** (`v.self`, `v.type`): forbidden by CLAUDE.md, since every
  struct would seem to have a field nobody wrote.

**Consequences.** Since narrowing only narrows, the Jsonnet pitfall does not arise: what a
field worked out from the value's own name can change by is more being known, never a field
replaced. A field that needs itself through that name has no value (`r: { a: r.a + 1 }`), as
`{ a: a + 1 }`. In Rust, `Self` is `Self`, and the value's own name is `self`. `self` written
in a program is a name like any other, and nothing defines it: "nothing called `self` is
here", with a note that a struct's fields are named directly.

**Not built yet: `Self`.** It waits for state (question 45), its first user. **Detail to
settle when building: `Self` under narrowing.** `Stateful: { last: Self | None }` works
only if `Self` there means `Counter`. So `Self` is the set of the definition that refines,
not of the one it is written in. Options: (i) the definition the text is written in
(`Stateful`: then `last` has no `count` and `Stateful` is useless); (ii) the definition the
statement defines, `Counter` in `Counter: Stateful: { … }`, and in a chain `A: B: C: { … }`
the name `A` (recommended: it is Rust's trait `Self`); (iii) the nearest refining one (`B`
for `C`), which makes a chain's meaning depend on how it is grouped. In a narrowing written
in place, `(Stateful: { … })`, `Self` is the set of that expression.

### A name of one's own: `e: …` (built 2026-11-23)

The pattern that names a value, written on the right of a statement before the rest:

```
Element: e: Html: { element: Str,
    text: "<{}{}>{}</{}>",
    with: [element, (attrs_of: { el: e }).attrs,
           [inside for ["body", inside] in e], element],
};

Money: m: { cents: Int,
    display: f"{(m.cents / 100).floor}.{m.cents % 100:02} EUR",
    owed: match m.cents < 0 { true => Money: { cents: 0 - m.cents }, false => m },
};

Budget: b: { limit: Int }: { [k, Int: <= b.limit] for k in r".*_cost" };
```

**What it means.** The right of `:` is a pattern, the set of the values that fit it. `e: S`
fits what is in `S` and names it `e`. So `Element` is the set of every value `e` that is in
the braces, and the braces may say things about `e`: `{ e : e is in S(e) }`. A value made
later by narrowing (`a: { href: "/x" }`) is in `Element` when it meets the braces *with `e`
being that value*. That is the whole rule, and everything below follows from it:

1. **`e` is the value after all narrowing.** `for [k, v] in e` sees what was added later. Nothing is "late bound" by a special rule: a set described by a property of
   its members is asked of each member.
2. **Reading a field.** `e.x` is the field `x` of the value; where the braces write `x`,
   `e.x` and `x` are the same.
3. **Walking.** `for [k, v] in e` walks every field, computed ones and the one being written
   included, numbers first in order, then the others alphabetically (the order a struct is
   always walked in). **A walk reads the names, and a value only when `v` is read.** This
   is "nothing is computed until it is asked for" applied to the walk, for every struct, not
   only `e` (before, a walk worked every field out first). It is what lets an element walk
   itself: its own `with` and `html` are passed over by name.
4. **Cycles.** A field that needs itself through `e` has no value, exactly as `{ a: a + 1 }`:
   `{ a: e.a + 1 }`, and `all: [v for [_, v] in e]`. The struct is then empty and does not
   build where it is needed. Every read ends: a field is worked out once and kept, and a
   field met again while it is being worked out is empty, not worked out again.
5. **`&`.** The two sides of `&` still do not see each other's fields by bare name, and a
   field read as `e.x` is one the definition says the value has: the
   definition is checked as it stands. What is added later is reached by walking. A piece
   that is combined in (`Point: { x: Int32 } & described`, with `described: d & { … walks d
   … }`) walks the whole `Point`: a derive written in the language (question 29's
   follow-up) now has its mechanism.
6. **Copies and rules.** In a copy (`{ ..Element, id: "x" }`) `e` is the copy. In a rule
   written in the same run of `&`s (question 69), `e` is the value whose field the rule is
   asked about (`Budget` above).
7. **Sharing equal structs** (`twins.rs`) is unchanged. `e` is determined by the struct, so
   it adds nothing to the struct's key; a struct that is *given* `e` (`attrs_of & { of: e }`)
   is known by which value that is.
8. **Patterns.** `match x { m & Money => … }` is the same notation in an arm and already
   meant the same thing there.
9. **Rust.** `e` is `self`: `m.cents` is `self.cents`, and a walk of the fields is worked out
   when compiling (the names are always known), so nothing of it is left to run.
10. **What makes the first name a new name:** it is the first operand of a run of `&`s,
    nothing of that spelling is in scope, and something after it reads it. A name in scope is
    that name (`Wide: Room & { … }`), and a name nothing reads is an error as before
    (`Rom & { … }`: "nothing called `Rom` is here: did you mean `Room`?").

**How attributes are told from the element's own fields.** No list kept by hand, and
nothing the compiler knows: `NotAttr: in [..[field for [field, _] in Element], "body",
"key"];`. The fields `Element` itself is written with (its own and `Html`'s) are read by
walking `Element`; `body` and `key` are named because an element is not written with them
(it may have none). A field somebody added is an attribute. Considered and not chosen: a
separate field `attrs: { … }` on every element (heavier to write every element, and the
attributes of HTML *are* the element's fields in this library); the hand-written list of
eight names it replaces (it had to follow every change to `Html`).

**What other languages do, and where they go wrong.**

- *Python, Rust (`self`):* the object a method was called on, passed in. With inheritance
  (Python) `self.f()` runs whatever the subclass put there: the "fragile base class".
- *Jsonnet (`self`, `super`, `$`):* `self` is the object after every later `+`, so a field
  written from `self.x` changes when a mixin **replaces** `x`; a base's invariant can be
  broken from outside. `self` inside a nested object means the nested object, so code
  writes `local outer = self` to reach the outer one.
- *Nix:* `rec { … }` is the opposite: names are fixed where written, so overriding a field
  with `//` does not change the fields worked out from it. Late binding is done by hand with
  a fix-point (`self: { … }`, overlays' `final: prev:`), and a mistake is "infinite
  recursion" with little to say where.
- *CUE:* no `self`; an alias in front of a value (`X={ … }`) names it, and unification only
  narrows. The nearest relative of what is built here.

**Why those pitfalls do not arise here.** `&` only narrows: a field that has a value keeps
it. What a field worked out from `e` can change by is *more being known* (a field added),
never a field replaced, and nothing like `super` exists because there is nothing to
override. The name is chosen by the writer, so a struct inside still reaches the outer
value by its name. A cycle is the existing "a field whose value needs itself has none",
reported at the struct that has it.

**Open, for you.**

- (a) **The rule for "is this a new name" depends on what is in scope.** If the same file
  (not a file that includes it: an included file never sees the includer's names) defines a
  top-level `e`, then `e & Html & { … }` quietly becomes the ordinary `&` with that `e`. It
  happened once while building: a test that pasted `html.graph` and a program with `e: ul
  & …` into one text failed with "goes too deep". Options: keep (the same kind of rule as a
  bare name in a pattern, question 20); give the name a mark of its own (for instance on
  the left, `Element as e: Html & { … }`) so that it can never be an existing name; or refuse
  a top-level name that collides with a value name of the same file. Recommended: the last,
  as a cheap guard, unless you prefer a notation that cannot collide.
  **The spelling is not settled** (analysis `C-colon.md`, undecided: the left of a `:` is
  always a name being made, so this would be written `Element: e: Html & { … }`, with no
  scope test at all). What is built does not depend on the spelling: one function
  (`eval.rs`, `value_name`) decides whether a definition gives its value a name and which;
  everything else (the name in scope, the lazy walk, rules, copies, cycles, sharing) works
  from the name it returns. Changing the spelling changes that function and the parser.
- (b) **Only in front of braces.** `Up: n & Int & > n - 1` (a set of numbers written from
  its own member) is refused with a message that says so. Recommended: leave until wanted.
- (c) **A walk that takes the whole pair** (`for pair in e`) reads every value, so inside
  the value it meets the field being worked out. `[k, v]` reads only what it uses.
  Recommended: keep; making every list member lazy is a larger change to the evaluator.
- (d) **A value that holds a new value like itself without end** (`doubled: m + m` on
  `Money`: every `Money` would hold a `Money` that holds a `Money`) is refused, as it was
  before the name existed. It is the same question as question 8/41's "nothing built in
  finitely many steps". Recommended: keep.
- (e) **Is a walked struct checked for emptiness?** Before, walking a struct first asked
  that every field has a value. Now the walk reads names, and each value where it is read;
  the struct is checked where it is held (a name, a field, a member), as every value is.
  A struct written in place and only walked by name (`[k for [k, _] in { a: never }]`) is
  therefore not refused by the walk. Recommended: keep (it is "nothing is computed until
  asked for").

Built in `crates/graph-compiler/src/book/eval.rs` (`value_name`, `Meaning::This`),
`forc.rs` (`struct_walk`, `Frame::Member`), `rules.rs` (`RuleV::whole`), `strict.rs`. Tests:
`crates/graph-compiler/tests/sections/s03_naming_the_value.rs`,
`crates/graph-html/tests/html_graph.rs`. Book: [Naming the value being
defined](book/src/names/naming-the-value.md), [HTML as values](book/src/page/html-as-values.md).

## 71. Smaller points from making `Html` one set (2026-11-23)

1. **A component's own fields cannot be named `text`, `with`, `html`, `content_type` or
   `display`**: those are `Html`'s. No component of the library or the examples uses them.
   Recommended: keep; a component that wants one calls it something else.
2. **Generated Rust gives an element as its text**, and `patch::parse` reads it back with each
   element known by its `id`; a `key` that is not an `id` is not seen there (the runtime
   `App` sees it). Recommended: keep: an element that must keep its place across changes in
   generated Rust gives an `id`.
3. **A struct exported to Rust that is itself a component** would give `text`, `with` and
   `display` as outputs beside `html`. The examples keep the page a plain struct with a field
   `view` (the top element), read as `view()`. Recommended: keep; or leave a struct's
   `Html` fields out of its outputs, when one is wanted.
4. **What a `body` accepts is read by shape** (`html_text`: `{ content_type: "text/html", html:
   Str }`), not by `Html` itself: asking whether a value is in `Html` works its `html` out
   again from `text` and `with`, which the compiler could not see through for a component
   whose parts arrive while the program runs. A tag, a `Bool` or a struct with another
   `content_type` does not build. But `&` gives a struct the fields of both sides, so a struct
   with neither field (`{ x: 1 }`) is given them, and its text is "not known" rather than
   refused; and a struct a program writes as `{ content_type: "text/html", html: written }`
   is put in as finished HTML (the reactive page does this for Rust, below). Recommended: a
   way to ask whether a field is there (open question 49) would let `html_text` refuse a
   struct without `content_type`.
5. **A list of components as long as a list from Rust** has no Rust form yet (the comments of
   the reactive page): for Rust the page writes each comment's `html` where it is made and
   puts the joined text in as `{ content_type: "text/html", html: written }`. The notebook
   writes it as a list of components. Built on the way: a walk of a list from Rust whose
   members are structs is kept, and worked out where that list is walked in its turn (one
   loop, each member written straight into the buffer); a struct that combines with itself
   given a text, a struct or a written-out list is worked out where it is.
6. **The table of the four escapes is named `REPLACEMENTS`**, not `HTML_REPLACEMENTS`: `esc`
   moved to the prelude, and a field of the prelude's definitions does not name a value of
   the program. Recommended: let the prelude's `esc.html` name it, as a program's field does.


---

## Decided 2026-11-23: everything is a struct (to be built)

The designer decided, after the design in `tmp/analysis/T-types-as-data.md` Part 6:

- **Every value is a struct.** A literal is sugar: `3` is `Rational & { value: ‹leaf› }`,
  `"a"` is `Str & { value: ‹leaf› }`. The leaf is not sugared again, so the regress stops.
- **The leaves** are raw numbers, raw floats (32 and 64 bits), raw text, and **`Bool`**
  (`true` and `false` are leaves themselves). A leaf has no fields; it can be held in a field,
  narrowed by a leaf set, and given to a provided `raw_…` struct (leaf arithmetic, comparison,
  characters). Everything else, `floor`, `abs`, a text's `len`, the operators, is written in
  the prelude on `.value`.
- **The `type` rule** can then be the designer's recursive form, written in the prelude:
  `Sound: { [k, Leaf | (Sound & { type: true })] for k in r".*" };` — a field is a leaf, or a
  struct whose `type` is true and which follows the rule. `Bool` being a leaf stops the regress
  at `type: true`. Whether it replaces Q70's hook is decided when it is built.
- **Q69 changes with it:** a field that only a rule describes is not known to be there, so
  reading it does not build (`get` gives `None`). Otherwise a rule over `r".*"` would make
  every misspelt field wait instead of fail.
- **No core rule depends on how a name is spelt** (CLAUDE.md). The pattern rule added on
  2026-11-23 ("a prelude set before `&` in a pattern is a test") is one and goes, by the `:`
  redesign (`tmp/analysis/C-colon.md`, in progress) or by reverting to "a name before `&` is
  always a new name".

Order of building: after the operator taxonomy and self-binding land (they change the same
prelude and evaluator); numbers first, then texts, then `Bool`, measuring the evaluator at each
step.

## 73. Operator families: names for the operators a value has, and for the laws they keep (built 2026-11-23; naming, `neg` and laws-as-`type` decided the same day)

*Renamed 2026-11-28 (the book's Style page, "Names of sets"): the sets of one operator each are now `Addable`, `Subtractable`, `Multipliable`, `Dividable`, `Modular`, `Negatable`, `Equatable` (the struct case `Equatable` merged into it) and `Comparable`. Below they keep the Rust names they had when this was decided.*

**What this is about.** `a + b` reads the field `add` of the two values (question 47). Until
now nothing named "everything that can be added", and nothing said what `+` promises: that
`(a + b) + c` is `a + (b + c)` for exact numbers and is not for floats, that the whole numbers
are closed under `-` and the numbers from 0 up are not. A struct that adds two values it does
not know yet (`double: { x: _, value: x + x }`) does not build, because "both sides must be
known to have the field", and there was no set to narrow `x` with. The request was: copy
Rust's hierarchy of operator traits, then build a richer one, perhaps with the names
mathematics uses. (The number 73 leaves 71 and 72 to the questions written on the branches
`html-recursive` and `self-binding`.)

**What other languages do.**

- **Rust** has one trait for each operator (`std::ops::Add`, `Sub`, `Mul`, `Div`, `Rem`,
  `Neg`), and four for comparing (`PartialEq`, `Eq`, `PartialOrd`, `Ord`). `Add<Rhs>` has the
  right side as a parameter and the answer as `Output`, so `impl Mul<f64> for Vec2` and
  `impl Mul<Vec2> for f64` are two impls, the second written on a type the crate does not
  own. `Eq` and `Ord` have no method of their own: they are promises (`a == a`; every two
  values are in order) that the compiler does not check. `f64` is `PartialEq` and
  `PartialOrd` only, because of the float that is not a number. The crate `num-traits` adds
  `Zero`, `One`, `Num`, `Signed`, `Bounded`, `CheckedAdd`, `Float`: names for constants and
  for groups of operators, again with no laws.
- **Haskell** has `Num` (`+ - * negate abs signum fromInteger`), `Fractional` (`/`),
  `Integral` (`div mod`), `Eq`, `Ord`, and separately `Semigroup` and `Monoid` (one operation
  `<>` and `mempty`). `Num` is widely regretted: it ties `+` to `*` and `abs`, so a vector
  cannot be a `Num`; the proposals to replace it (the "numeric prelude", `algebra`) split it
  into `Additive`, `Ring`, `Field` and so on. Laws are comments.
- **Lean's Mathlib** has the full tree: `AddSemigroup`, `AddMonoid`, `AddGroup`,
  `AddCommGroup`, `Monoid` (for `*`), `Semiring`, `Ring`, `CommRing`, `Field`,
  `LinearOrder`, `Lattice`, `LinearOrderedField`, `Module`. Each structure holds its
  operations *and proofs of its laws*; an instance does not build without them.
- **Scala's cats-kernel and Spire** have `Eq`, `PartialOrder`, `Order`, `Semigroup`,
  `Monoid`, `Group`, and in Spire `AdditiveMonoid`, `MultiplicativeMonoid`, `Ring`,
  `EuclideanRing`, `Field`, `VectorSpace`. An instance is a value (`Monoid[Int]`), and the
  laws are a library of tests (`cats-laws`, `discipline`) run on generated samples.

**What is built** (all in `prelude.graph`; nothing in the compiler changed, and no program
or generated Rust changes).

1. *One operator each, under Rust's name:* `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg`,
   `PartialEq`, `PartialOrd`. Each is the set of every value with that field:
   `Add: Numeric | { add: Operator };` with `Operator: { left: _, right: _, value: _ };`.
   `3 is Add` and `(Vec2 & { x: 1, y: 2 }) is Add` are `true`; `"a" is Add` is `false`.
   `double: { x: Add, value: x + x }` builds, for a number and for a struct with `add`.
2. *What holds of the operators of a set, under the name mathematics gives it:*
   `Equivalence`, `PartialOrder`, `TotalOrder`, `AddSemigroup`, `AddMonoid`, `AddGroup`,
   `AbelianGroup`, `MulSemigroup`, `MulMonoid`, `Semiring`, `Ring`, `CommutativeRing`,
   `IntegralDomain`, `EuclideanDomain`, `Field`, `OrderedRing`, `OrderedField`, `Module`,
   `VectorSpace`, `Lattice`, `BooleanAlgebra`. Each is a struct: `has` (whether a value is
   one of the set), `zero` and `one`, `samples` (known values to try), and `laws` (the names
   of the laws promised). Each family is another with `&` and more laws:
   `AddMonoid: AddSemigroup & { zero: _, laws: { add_identity: true } };`.
3. *Laws are data and are tried.* `law` is given a law's name, a structure and three values,
   and says whether it holds of them; `holds` tries every law of a structure on every three
   samples, and lists `failures` and `broken`. `lawful: true & (holds & { of: vectors
   }).value;` makes a broken law a program that does not build.
4. *The prelude's own sets:* `rationals` (`OrderedField`, `EuclideanDomain`), `integers`
   (`OrderedRing`, `EuclideanDomain`), `naturals` (`Semiring`, `TotalOrder`), `bools`
   (`BooleanAlgebra`, `TotalOrder`), `texts` (`TotalOrder`). Floats and the sized sets are
   in no family, and the tests show which laws they break.

**The naming choice, and why.** Rust's name where the name says only "the field is there",
which is exactly what a Rust trait says and what can be seen from one value. A name of
mathematics where the name promises a law, which is about a whole set and has to be tried.
So Rust's `Eq` and `Ord`, which are promises with no method, are `Equivalence` and
`TotalOrder` here, and `PartialEq` and `PartialOrd` keep their names. The families for `+`
say `Add` and those for `*` say `Mul` (as Lean's `AddMonoid` does), because they are
different fields and a set may keep the laws of one only. `AbelianGroup` has no prefix:
mathematics writes it with `+`. Other choices: all Rust and `num-traits` names (`Zero`,
`One`, `Num`: short, but `Num` is Haskell's mistake again, and none carries a law); all
names of mathematics (`Magma` for `Add`: no programmer looks for that); Lean's short forms
(`AddCommGroup`, `CommRing`: shorter, less readable aloud).

**Open points, each with a recommendation.**

1. **The two layers and the naming.** *Decided 2026-11-23: confirmed as built.* Rust's
   names for single operators, the names of mathematics for the families of laws.
2. **Numbers are named beside structs** (`Add: Numeric | { add: Operator }`), because a
   number does not fit a struct pattern today. If everything becomes a struct (analysis
   T-types-as-data, Part 6), `Numeric |` goes and nothing else changes; the structures do
   not change at all. Recommended: keep until then.
3. **A minus sign of its own (Rust's `Neg`).** *Decided 2026-11-23 and built: `-x` reads
   the field `neg`,* short for `(x.neg & { of: x }).value`; the field is given one value,
   `of`, where the others are given `left` and `right`. Before, `-x` was `x * -1`, the one
   operator defined by another. Numbers have `neg` (provided, as their other operators:
   `number_operators.neg`), `Neg: Numeric | { neg: { right: _, value: _ } }` is the set,
   and `Quantity` gives one in `units.graph`. `AddGroup` now asks for it: its laws are
   `neg_closed`, `neg_inverse` (`a + -a == zero`), `sub_closed` and `sub_adds_opposite`
   (`a - b == a + -b`). **What changes for programs:** a struct with `mul` and no `neg` no
   longer has a minus (`-v` does not build, and the message says to give `neg`); `v * -1`
   still works; and `neg` is now a name of notation like `add`, so a struct's own data
   field can no longer be called `neg` (one test's field was renamed). Generated Rust is unchanged: a number's `-x` is what it was. Small point
   left: a value known only as "a number or a struct" that is not in `Neg` is still tried
   through `mul`; it is refused when the struct has none.
4. **`and`, `or` and `not` read no field**, so `bools` is the only `Lattice` there can be,
   and sets of flags or a three-valued logic cannot join. Options: (a) keep; (b) they read
   `and`, `or`, `not` fields as `+` reads `add` (Rust's `BitAnd`, `BitOr`, `Not`).
   Recommended: (a) until a program wants it; the `Lattice` laws are written and would not
   change.
5. **What an operator gives (Rust's `Output`).** `x: Add` says `x + x` builds and nothing
   about its answer, so `(x + x) + x` does not build: the answer is not known to have `add`.
   Saying "the answer is in the same set again" needs a name for the value's own set, which
   the self-binding work gives a way to write. Until then a struct over values not known yet
   can use each operator once. This is also why the prelude's `law` could not be written in
   a program today: it relies on the prelude being worked out only where it is given values.
   Recommended: decide together with self-binding.
6. **Texts and lists put one after another keep the laws of a monoid, and are not written
   with `+`** (`f"{a}{b}"`, `[..xs, ..ys]`). So they are in no additive family. Options: (a)
   keep; (b) give `Str` and `List` an `add` (Python, Rust's `String + &str`); it reads well
   and makes `"a" + 1` one more pair to refuse; (c) a family whose operation is a field of
   the structure (`Monoid: { op: { a: _, b: _, value: _ }, identity: _ }`, as Haskell's and
   cats' are), beside the families read from `+`. Recommended: (a) now; (c) if folds over
   "any monoid" are wanted, since it needs no change to what `+` means.
7. **Quantities.** A quantity has no `eq` (decided: converted amounts are rarely equal), so
   no law about quantities can be stated with `==`. With an exact `eq` added
   (`Metres & exact & { amount: 3 }`, in the tests), lengths in metres and kilometres keep
   every law of a `VectorSpace` over the exact numbers. Temperatures do not: with a unit
   that has an offset, `+` breaks `add_associative`, `add_commutative`, `add_identity` and
   `sub_inverse` (`20 °C + 5 K` is not `5 K + 20 °C`). That is not a slip of the laws:
   temperatures on a scale with an offset are points, and only their differences add.
   Options: (a) keep; (b) `add` takes a unit with an offset only on the left, and the right
   side as a difference; (c) refuse `+` of two quantities whose units have offsets, as `mul`
   already does. Also: should a quantity whose amount is exact have `eq`? Recommended: (c),
   and `eq` for exact amounts; both are changes to `units.graph` that programs can see, so
   they wait for you.
8. **Asking for an operator is not requiring it.** `&` gives a struct the fields of both
   sides, so `{ x: 1 } & Add` is a struct with an `add` nobody wrote, whose answer is not
   known. `is Add` is the strict test. This is question 49 again (open or closed structs);
   with its option (c), `Add` would be `{ add: Operator, .._ }` and narrowing would only
   narrow.
9. **Laws in a family's own `type`.** *Decided 2026-11-23: yes; to be built when
   self-binding (question 72) is merged.* The designer asked why `broken` is not the
   `type` field. The target: the root family says its `type` is whether its laws hold, and
   the prelude's rule (question 70) says a `type` is `true`:

   ```
   Equivalence: s & { has: { x: _, value: _ }, samples: List,
       laws: { eq_reflexive: true, eq_symmetric: true, eq_transitive: true },
       type: (holds & { of: s }).value,
   };
   ```

   `s` names the whole value, with every law a family further down adds and every field a
   program gives later (what self-binding's tests call "the name sees what narrowing adds
   later"), so the one line at the root serves every family, and
   `Field: IntegralDomain & { laws: { … } }` stays as it is. Narrowing with a family is then
   the check: `vectors: VectorSpace & { … }` builds only when the laws hold of its samples,
   and the `lawful: true & …` line goes. `broken` and `failures` stay as fields of `holds`,
   and their job becomes saying *why* in the error. Points to settle when building it:
   - **How the error comes to show `broken` without a special case.** Recommended: a
     general rule for the message of a `type` that is not `true`: when the `type` was read
     from a field of a struct (`(holds & { … }).value`), the message shows that struct's
     other fields that are known (`broken: ["div_closed"]`), cut to a line. No name is
     special; any program's own checker gets the same.
   - **A family before it is given samples** (`Ring` itself, `scalars: Ring`) has a `type`
     that is not known yet; it must wait and not be refused. That is today's rule for a
     computed field of a struct not given its inputs.
   - **Asking what a set is not** (`Field & { ..integers }`, today read with `.broken`)
     would no longer build. The tests of "a float is in no family" then read `holds` of a
     plain struct that is in no family: `holds & { of: { ..integers, laws: Field.laws } }`,
     which needs `..` not to copy `type` (question 5) or the copy written out.
   - **Cost.** Every structure a program writes tries its laws when compiled: a fraction of
     a second for numbers, about 3 s for a `VectorSpace` of structs with 3 samples in a debug
     build. Measure; if it is too much, try laws of one value on each sample once and not
     on every three.
   - Until it is built, a program writes `lawful: true & (holds & { of: vectors }).value;`.
10. **Exact meets float (question 53).** The operators of numbers are still one arm
    (`[x & Numeric, y & Numeric] => x + y`), answered by the compiler. The families say
    plainly that an exact number and a float live under different laws; splitting the arm by
    kind (so that the rounding in `Int64 + Float64` is a line of the prelude) is Part 6's
    last open point and is not done here.
11. **Rust.** No Rust is made for any of this. A struct exported with a field in `Add`
    would, as a Rust programmer writes it, be generic: `fn double<T: Add<Output = T> +
    Copy>(x: T) -> T`. The seven sets map one to one onto `std::ops` and `std::cmp`; the
    families map onto nothing in `std` (onto `num-traits` at most). Not built; today such a
    field is a union of a number and a struct, which has no Rust form. Recommended: build
    the mapping for the eight sets only when a case study wants it, and after point 5.
12. **Two limits of the compiler found on the way** (Limits page): a field narrowed to
    `PartialEq` or `PartialOrd` that is compared before its value is known does not build
    (a value that may be a number, a text, a Bool, a list or a struct is not compared yet);
    and a struct held in a field is worked out with the sides it was written with, so a law
    cannot be a struct kept in `laws` (arithmetic on a side not known does not build). That
    is why a structure lists its laws by name and `law` chooses by name.
13. **Thirty-seven more names in the prelude.** A program's own name hides the prelude's, so
    nothing breaks, but every program sees them. Options: (a) keep; (b) the eight operator
    sets stay in the prelude and the families move to a file to include (`algebra.graph`,
    beside `units.graph`). Recommended: (b) if the list in the notebook gets in the way.

## 74. Choosing members in a `for`: patterns only (decided 2026-11-23)

**What it was about.** A `for` had two ways to leave members out: the pattern between `for`
and `in` (`[x for x & > 1 in xs]`, `[a for [a, "x"] in pairs]`), and conditions after the
`in` parts, written as statements of a struct (`[x for x in xs, x % 2: 0]`,
`[inside for [field, inside] in e, field == "body": true]`). Two ways to say one thing: a
reader had to look in two places to see what is kept, and the condition form read the
walked names a second time.

**Decided (the designer): one obvious way, patterns on the walked member.** The condition
form is removed. The parser refuses it, and its help writes the same test as a pattern:

```text
error[E-SYNTAX]: a `for` keeps the members its pattern fits, and takes no condition after its `in` parts
  = help: write the test as the pattern of what is walked: `for x & % 2 == 0 in xs`
```

The forms that replace it are all patterns the language already had:

| Was | Now |
| --- | --- |
| `[x for x in xs, x % 2: 0]` | `[x for x & % 2 == 0 in xs]` (a test with its subject left out) |
| `[p for p in parts, p.len > 2: true]` | `[p for p & .len > 2 in parts]` |
| `[one for one in items, one.id == gone.id: false]` | `[one for one & .id != gone.id in items]` (a pattern reads an outer name) |
| `[1 for one in items, one.done: false]` | `[1 for { done: false } in items]` |
| `[inside for [field, inside] in e, field == "body": true]` | `[inside for ["body", inside] in e]` |
| `[p for [k, p] in from, k == at: true]` | `[p for [== at, p] in from]` |
| `[x for x in xs, y in ys, x < y: true]` | `[x for x in xs, y & > x in ys]` (a later pattern reads an earlier walked name) |
| `[k for k in s, C(k): false].len == 0` ("every") | `[C(k) for k in s] is [true; _]` |

**Every existing condition could be rewritten** (prelude, `html.graph`, the htmx demo, the
examples, the book, the tests). Two kinds have no pattern of their own and go through a list
that holds the test's result, which is a pattern on the walked item all the same:

- **A test that reads several walked names and is not a comparison with one of them.** The
  prelude's `holds`: `(law & { name, over: of, a, b, c }).value: false` reads four. It is now
  `tries: [[name, a, b, c, (law & { … }).value] for …]` and
  `failures: [[name, a, b, c] for [name, a, b, c, false] in tries]`.
- **"Not in a set".** There is no complement pattern (`not` is for Bools), so
  `k is notation: false` (the prelude's `data`) is
  `names: [k for [k, false] in [[k, k is notation] for [k, _] in of]]` and then
  `[[k, w] for [k & in names, w] in of]`. A short list of texts can be written out instead
  (`k & != "given" & != "size"`). **Open, for you:** whether "not in `S`" wants a pattern of
  its own (a complement `not S`, or the section `is S == false` with its subject left out).
  Neither is built; nothing waits on it. (`not in xs` already parses, as `not` of the set
  `in xs`, which is empty: `not` is for Bools. Question 49's `Closed` did not need it: a rule's
  names may be `Str: != "x": != "y"`, and `Closed` answers `never` by a `match` on the name.)

**What other languages do.** Python and Haskell comprehensions take guards after the
generators (`[x for x in xs if x % 2 == 0]`, `[x | x <- xs, even x]`), and Haskell also
skips members whose pattern does not fit (`[x | Just x <- ms]`): two ways, as this language
had. Rust's iterators separate them (`filter`, `filter_map`, and `let … else` in a loop).
Erlang and Elixir comprehensions have both as well (filters and generator patterns). Keeping
only patterns is closer to a `match` arm, which has no guard here either.

**Consequences.** A `for` and a `match` arm choose by the same thing. The `For` of the syntax
tree has `in` parts only (`Clause` is `pattern in list`), and the evaluator, the code that
runs as the program runs, and the code generator lost their condition cases; a filter as the
program runs is the pattern's test (`Fit::Test`), as `[i.x for i & { w: > 2 } in items]`
already was. A rule (`{ [k, T] for k in S }`) is unchanged: its walk's pattern is a name.

Built: `crates/graph-syntax/src/book/parse.rs` (`for_rest`, `filter_help`), `ast.rs`
(`Clause`). Tests: `crates/graph-syntax/tests/book_parse.rs` (`walks`),
`crates/graph-compiler/tests/sections/s07_for.rs`, `crates/cargo-graph/tests/error_corpus.rs`
("condition after a for"). Book: [Walking with for](book/src/for/README.md).

## 75. Patterns are unification: one rule for every name (decided 2026-11-23)

**What it was about.** A name in a pattern had three rules, by where it stood. A bare name
in an arm or a `for` followed Rust's rule: a name of the top level (the file, an included
file, the library) was a test, any other a new name, even one a field or an outer pattern
already had (question 20). The name before `&` was always new (`m & Money`), unless it was a
set of the prelude, which was a test (`Int8 & > 200`). And a new name that hid another and
was not used was refused (question 40). Three rules, and the second had an exception.

**Decided (the designer): one rule, everywhere a pattern stands** (an arm, between `for` and
`in`, after `is`, nested in lists and structs). A name is **read** if anything in scope says
something about it: a statement of the file or of an included file, a name of the library or
of the language, a field of the braces around, a name an outer pattern made, a field walked.
Then the part looked at must be in that name's value (it constrains, like a set: `None`,
`Int`, an outer `x`). Otherwise the name is **new**: it is the part, narrowed by whatever else
the pattern says about it. A name said twice in one pattern must match equal parts
(`[x, x]`). `n & Int` says of a new `n` what the statement `n: Int` says of a name: `n` is
this part and it is in `Int`. On the left of a statement the names are the scope's own
(the statement says something about them), so a statement narrows them, as before.

```graph
limit: 10;
a: match 10 { limit => "the limit", _ => "another" };      // `limit` is read
b: match [2, 2] { [x, x] => "a pair of equals", _ => "not" };
c: { k: Int32, v: match 4 { k => "k", _ => "not k" } };    // `k` is the field
d: match 7 { n & Int => n + 1 };                            // `n` is new
```

**What it replaced.** The rule "the name before `&` is always new", the rule "a prelude set
before `&` is a test", the refusal of an unused name that hides another (a name cannot hide
anything now: one in scope is read), and the warning `W-PATTERN-CONSTANT`. `^name` stays: the
name one scope out.

**New notation that came with it.**

- **A struct is walked as its fields**, `for k: v in s`: `k` is the field's name and `v` its
  value, each a pattern by the one rule. `for k: Int in point` keeps the fields whose value
  is an `Int` (`Int` is read); `for "body": v in e` keeps one field. A struct is walked only
  this way and a list only as its members: `for p in point` and `for a: b in pairs` are
  refused (`E-WALK`).
- **A `for` in braces writes fields as a field is written**: `{ k: v * 2 for k: v in point }`,
  rules `{ k: Int for k in r".*_i" }`, `Deep: { k: (Int & > 5) | Deep for k in Str }`. With
  `for` the name before `:` is read (the walked name); without `for`, `{ k: … }` is the field
  `k`. The pair form `{ [k, v] for … }` is refused with that help. `[a, b]` still takes lists
  apart.

**Lints** (warnings, not meaning; shown by `cargo graph lint`, the REPL, the notebook and
`graph!`):

1. `W-PATTERN-NEW-NAME`: an arm that is only a new name the arm never reads, one slip from a tag or a set in scope ("this makes a new name
   `Nnoe`, which fits anything: nothing in scope is called `Nnoe`", help "did you
   mean `None`?"). Told by the names around, not by capitals: no rule, not even a
   lint, looks at how a name is spelt (`CLAUDE.md`); names of three letters or fewer are
   left alone, since every short name is a slip of another.
2. `W-ARM-NEVER`: the arm that names the rest of a `match` is never taken, because in every
   place the `match` was worked out another arm fit every value it was given. Only the
   arms of the program's own file are judged (a library's `match` serves other uses).
3. `W-PATTERN-READS`: a name read only because an included file says something about it
   ("`item` here tests against `item` from `html.graph`"), or a name of the file itself
   whose value is one value, not a set or a tag (`xs: [name for name in [1, 2]]; name:
   xs.len;`, or the name being defined). The library's names are the language's words, and
   are meant; a set or a tag of the file is what a pattern tests against, and is meant;
   `== name` tests against one value on purpose. Added 2026-11-25 with:
4. `E-PATTERN-NEVER` (an error, not a lint): a pattern that can never match whatever it is
   given, seen from the pattern alone where what it reads is the same in every place
   (`match one { number: Numeric => number, … }` with `number` a struct). Between `for` and
   `in`, after `is` and nested alike. A frozen list of the names every program sees
   (`library_tests.rs`) makes adding a prelude name a deliberate step.

The notebook draws a name of a pattern as new (dotted underline) or read (the colour of a
set), from the names of the cells; it does not know the library's names, fields or outer
patterns' names, which are left to the compiler's warnings.

**What other languages do.** Prolog and miniKanren unify: a variable already bound
constrains, a fresh one binds, a repeated one must match. Erlang and Elixir do the same in
patterns (Elixir writes `^x` to read a bound `x`; Erlang reads it bare). Rust and Haskell
bind fresh names always (Rust looks up constants and enum variants first, by spelling) and
refuse a repeated name. OCaml refuses a repeated name too. Elm and F# bind fresh always.

**Consequences.** A pattern means the same in every position. The price is that what is in
scope decides: a name meant to be new must be one nothing else has (the lints catch the
common slips), and a name of the program, an included file or the library is read in every
pattern (a statement named `v` makes `for k: v in s` keep only fields equal to `v`; found
twice in the tests while building, and renamed). Every `[k, v]` walk of a struct and every
`{ [k, v] for … }` was rewritten (82 walks, 103 outputs, by a script; the walks of lists of
pairs were kept). Generated Rust: the notation is the parser's; the evaluator reads the same
pair it read before.

**Open, for you: a pattern inside a hole of `f"…"`.** `f"…"` is short for
`format & { text: …, with: [ … ] }`, and a hole's expressions are moved out of those braces
(`{text}` reads the `text` around, as `^text`). A name of a pattern in a hole has no such
form: `f"{[text for text in xs]}"` reads the `format` struct's own `text` (the template) and
keeps nothing. Options: (a) leave it (rare; the lint cannot see it, since `text` is a field
there); (b) write `f"…"` so that a hole is not inside the braces (the holes worked out
first, `with` given from outside); (c) refuse a pattern name `text` or `with` in a hole.
Recommended: (b), when `format` is next changed.

Built: `matching.rs` (`pattern_reads`, `walk`, the lints), `forc.rs` (`walk_kind`, the walk
of fields), `parse.rs` (`for_rest`, `struct_body`), `ast.rs` (`Clause::fields`,
`For::fields`), `page.html` (the highlighter). Tests:
`crates/graph-compiler/tests/sections/s03_name_patterns.rs`, `s07_members.rs`,
`crates/cargo-graph/tests/error_corpus.rs`. Book: [Taking apart](book/src/data/taking-apart.md),
[Match](book/src/match/README.md), [Structs](book/src/for/structs.md),
[Rules](book/src/for/rules.md).

## 76. `:` is the only narrowing operator (decided 2026-11-23; `&` and `->` removed)

**What it was about.** Narrowing had three spellings: `x: Int32` in a statement, `Room & { w:
3 }` in an expression, and `answer + 1 -> after` for a statement written the other way
round. Analysis `S-self.md`, Part I, showed one operator suffices if a chain is read left to
right and where it stands says whose thing it narrows.

**Decided (the designer).** `:` is the only narrowing operator, read left to right:

```graph
x: Int32: >= 0;                                  // a statement: narrows `x`, twice
kitchen: Room: { w: 3, h: 4 };
total: (join: { parts: xs, by: ", " }).text;     // elsewhere: narrows only its own value
small: [Int32: >= 0; _];
word: match v { n: Int: > 5 => "big", _ => "small" };   // a pattern: narrows the part
Shape: Circle | (Square: { side: > 0 });         // `:` is looser than `|`
```

- **Where a chain stands says whose thing it is.** As a statement of a file or a field in
  braces it narrows the name it starts with; in a pattern, the part looked at; anywhere else
  (parentheses, a list's member, an arm's result) only its own value.
- **Precedence.** `:` is the loosest operator, looser than `|`, so a narrowed alternative is
  in parentheses: `(Int: >= 0) | Str`.
- **`for x: P in xs`** narrows each member by `P`; over a struct the same text is a field,
  `k` its name and `P` its value (question 75). What is walked says which: a list's members
  have no names. (A list of pairs is taken apart with `[a, b]`, as before.)
- **Style** (the style page): no space before `:`, one after: `x: Int32: >= 0`.
- **Refused, with the `:` form as help**: `&` ("`&` is not part of the language: `:` narrows",
  help "write `Room: { w: 3 }`"), `->` (help "write `after: answer + 1`"), `&&`.

**How it was built**, staged: (1) the parser read `:` chains wherever `&` was allowed (the
syntax tree is unchanged: a chain is the same node `&` made, so the evaluator, the rules and
the code generator did not change); (2) `tools/colon_migration.py` rewrote the corpus;
(3) the parser refuses `&` and `->`. The set printer writes `:` and puts a chain in
parentheses where it is an alternative of `|` (`(Int: > 5) | Deep`).

**The rewrite.** 3,477 `&` across the prelude, `html.graph`, `units.graph`, the examples, the
book, the READMEs and the Rust tests' programs (whole string literals in tests and examples,
the code in backticks elsewhere, `graph!` bodies), and 43 more in the Rust sources that build
the language's text (`left.rs`, `view.rs`, the notebook's library and `app.rs`); 22 groups
put in parentheses beside a `|` or before a separating `:`. By hand: three `&` inside holes
of `f"…"`, a `for` whose name pattern held an `&` beside `in`, two statements written with
`->` in the book and two in tests, and the prose that spoke of `&` as an operator.

**What other languages do.** CUE writes unification with `&` and declarations with `:`
(`x: int & >=0`), as this language did. TypeScript and Python annotate with `:` and
intersect with `&`. Here they are one operation, so one sign.

**Open, for you.** (a) The `e: Html: { … }` naming of question 72 reads the same as before:
the first name of a chain that nothing in scope has. The set of the refining definition is
the provided `Self` (question 72); there is no `self`. (b) A narrowing inside a hole of `f"…"` takes
parentheses, since `:` there starts Rust's format spec: `f"{(x: Int).abs}"`.

Built: `crates/graph-syntax/src/book/parse.rs` (`expr`, `head`, `both`, `statement_after`),
`show.rs` (both crates), `tools/colon_migration.py`. Tests: `book_parse.rs` (chains,
precedence, the refusals), the error corpus.

---

## The Runner panel (2026-11-24)

The notebook's panel that shows a program's inputs and outputs and supplies the inputs (the
design is `analysis/data-flow-design.md` of the job folder). Most of its questions were
decided by you on 2026-11-24; they are recorded here as decided, and the ones still open
follow.

### Decided 2026-11-24

- **Name: "Runner".** The panel is called Runner. The generated Rust is in it, collapsed.
- **Editors are strict.** An editor never sends a value outside the input's set: a picker
  where the set can be listed (a few values, a range of few numbers, the members of another
  input: `author: in users`), bounded number boxes, a text box with its pattern; a part of the
  set no widget can show (a condition such as `% 2 == 0`, a struct's condition across its
  fields) is marked "checked live", and the value is checked by the evaluator while it is
  typed and not sent until it is in the set (the field shows the language's reason, and the
  last good value stays in use). To try a value outside a set, widen the input (`Int32` in
  place of `Int`) and handle it with `match`. Rust's door refusals remain only for values from
  real Rust callers. Built: `flow` job (`crates/graph-web/src/flow.rs`), `Ui::Checked`,
  `Ui::From`, `Ui::Decided` (crate graph-ui).
- **Controls** are in the panel and at the cell that declares each input; the cells that
  only read an input show it as a chip; the notebook's runner box becomes a one-line strip.
- **The kind of runner is not said in the program.** It is inferred from compiler facts (narrowing
  `Stateful`; being in the prelude's `run.update`), may be picked in the panel, and is stored in
  the notebook's metadata, never in the `.graph` file.
- **One kind per notebook**; the other exported structs run plain beside it.
- **A Custom runner is never overwritten.** When the program changes, the panel says that the
  generated cell it was made from changed, with a diff, and offers to take the generated one.
  No merge.
- **A page that keeps state runs through the notebook (`live.rs`)**; its Rust is shown
  read-only until components with handlers have a Rust form.
- **The kinds live in graph-codegen** (`graph_codegen::runner`), each with a hand-written
  target first (`tests/targets/runners/`).
- **The page keeps the input values** (and localStorage), not the session, for now.
- **The plain cell is always built**, so the check that Rust and the evaluator agree runs
  for every notebook.

### 80. A list that reads its own first member: `[{ user: comments[0].user, … }; _]`

**What it is.** "Every comment is by the same user" can be said two ways. With another
input:

```graph
author: Int;
comments: [{ user: author, text: Str }; _];
```

This works: given `author: 3`, a comment with `user: 4` is refused, and the Runner shows
each row's user read-only ("decided by `author`"). Or with the list itself, without a name
for the user:

```graph
comments: [{ user: comments[0].user, text: Str }; _];
```

Today this second form refuses every list, even one where every user is the same:
`comments: [{ user: 3, text: "a" }, { user: 3, text: "b" }]` is `E-NEVER: .first reads a
value that mentions itself`.

**What the book says.** "A name that mentions itself holds what can be built in finitely
many steps", and "a list may read itself by position: each member is worked out from the
ones before it" (Sets, and names that mention themselves). The first member's `user` is
`comments[0].user`, which is itself: it has nowhere to start, like `a: b; b: a;`, so by that
rule the set builds nothing (`never`). But a value is given to it by another statement, and
"patterns are unification" (question 75) suggests a name narrowed by a value should be
checked with that value in place: the given list, put where `comments` is, meets the
statement.

**Other languages.** Datalog and logic languages accept such a fact when the given value
satisfies it (it is a constraint, not a definition); spreadsheets refuse a cell that reads
itself (a circular reference); JSON Schema has no way to say it (it needs `const` on a
pointer, which it does not have).

**Options.**
- (a) As today: the set has nowhere to start, so it is `never`, and so is every value given
  to it. The way to say "the same user" is the first form. Simple, and the rule of the book
  as it is.
- (b) A self-mention is checked against a value given: `comments: [{ user: 3, … }, { user:
  3, … }]` is in the set because it meets the statement with itself put in place. The set
  alone (nothing given) still has no member to list, so an editor cannot start a row
  without the first user. This makes a fixpoint check part of narrowing.
- (c) A member may read the ones before it but not itself: `comments[0].user` in member 0
  is the member's own field, so member 0's user is free (any `Int`) and the later ones must
  equal it. This is "each member is worked out from the ones before it" read literally.

**Consequences.** (a) needs nothing; the Runner shows form 2's rows as typed values that are
always refused. (b) and (c) let the Runner offer "the first row decides the others": the
first row's user editable, the others read-only (the editor already marks
`decided_by: "comments[0].user"` from the statement). (c) is the smaller change: it is only
the rule for where a list's self-reading starts.

**Recommendation.** (a) for now, with the book saying that form 1 is how to write it; (c)
if lists that read their earlier members are wanted elsewhere.

### 81. A list's members given with fewer fields than its member set (decided 2026-11-24: a bug against the book, fixed)

`cs: [{ user: author, text: Str }; _]; cs: [{ text: "a" }];` was refused, while the same
list narrowed by `[P]`, `[P, P]` or the named `Cs: [] | [P, ..Cs]` gave `[{ text: "a",
user: 3 }]`. The book already decides it: "`:` works position by position, because it works
field by field" (data/lists.md); `[p; _]` is the set `R: [] | [p, ..R]` (the same page's
table); "the rules that hold for `[p, p, p]` hold for `[p; 3]`" (data/again-and-again.md);
and "Fields may be given a few at a time" (set-operations/combining.md). So a list narrowed
by a set of lists, whatever count it is written with (`[P; _]`, `[P; <= 3]`, `[P; n]`, a
repeating group, `[P, ..[P; _]]`), has each member narrowed by the set of its position, as
CUE does (option (a) above). The evaluator tested membership there instead; it now narrows
(`narrow_list` in `crates/graph-compiler/src/book/listsets.rs`), and a member that
disagrees (`user: 4`) is refused at that member (`` `cs[0].user` has no value ``) by every
form alike. `is` stays membership: `[{ text: "a" }] is [P; _]` is false. A rest that has
nothing in common with the list given, or a member with no value, now makes the statement
not build where it is written ("Where one is empty, the program does not build, at that
place", set-operations/narrowing.md). The Runner no longer writes decided fields back into
each row.

### 82. Where a Messages runner's model starts

**What it is.** The Messages runner gives a struct in the prelude's `run.update` (`{ was: _,
message: _, now: _ }`) one message a run and keeps its `now` as the next `was`. Before the
first message there is no `now`: something must say where the model starts. TodoMVC's
`todomvc: Reducer: { start: { todos: [], … }, update: step, … }` says it in the HTML
library's `Reducer`; a bare `step` exported on its own does not.

**Built now.** The runner takes `was` as an input read at the first message only (as the
Steps runner reads a kept field's input at the first step); the panel's editor for it starts
where the set starts (`0` for `Count: 0..=999`).

**Options.** (a) As built: an input, and the panel starts it at the set's start. (b) Find a
`Reducer` whose `update` is the exported struct and start at its `start` (a fact the
compiler would have to give: which values' `update` field is this struct). (c) Let the
program say it with the struct (`step: { …, start: … }`), which would make `start` part of
the `run.update` contract.

**Other languages.** Elm's `init` and Redux's initial state are given beside the update, by
the program; a debugger (Redux DevTools) lets you edit the state before replaying.

**Recommendation.** (a) now; (b) once the compiler can say which `Reducer` holds a struct,
with the editor starting at that `start`.

### 83. Kinds read the prelude's `run` by its name

The Messages kind fits a struct for which `name is run.update` is `true`, asked of the
evaluator. A program that defines its own `run` hides the prelude's (book: Where a name is
looked for), and the question then asks about the program's `run`. Options: (a) as now (the
program's `run` is what `run` means in it); (b) ask for the prelude's definition however the
program names things. Recommendation: (b), when the compiler gives a way to name the
prelude's own definitions; it changes nothing for programs that do not define `run`.
## 77. Names of structs written in braces, in the Rust a program is made into (proposed default, built 2026-11-24)

**What it is.** A struct written in braces where a value of it is kept, rather than named by
a definition, needs a Rust type when the program is made into Rust:

```
Thread: { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
export Thread;
```

Rust gives `Thread` its `comments` as a `Vec` of some struct with a `user: i32` and a
`text: String`. The program names `Thread`, but not the struct of a comment, so the compiler
must choose a name for it. (With `Comment: { user: Int32, text: Str };` written and
`comments: [Comment; _]`, the name is the program's: `Comment`.)

**What other languages do.** Rust itself has no anonymous structs; code generators name them.
`serde`/`typify` (JSON Schema to Rust) name an inline object after the property that holds it
(`comments` → `Comment`, or `ThreadCommentsItem`); `prost` (protobuf) names a nested message
by its path (`thread::Comment`); TypeScript's `quicktype` singularises an array property's
name (`comments` → `Comment`) and adds the parent's name only when two differ.

**Options.**

1. *The field's name, made singular for a list's member* (`comments` → `Comment`, `entries` →
   `Entry`), with the name of the struct it is in put before it only when another struct of
   that name with other fields exists (`ThreadComment`). Two such structs with the same fields
   of the same Rust types are one type: what narrows each (`user: in ids`, `user: Users`) is
   tested where the value is given, not kept in the type. Short names, as a person writes;
   a name can change when another struct of that name is added elsewhere.
2. *The path, always* (`ThreadComments`, `ThreadCommentsItem`). Never changes when the
   program grows; long, and two identical shapes are two types Rust cannot mix.
3. *Refuse, and ask the program to name the struct.* No guessing; every program with a
   struct in braces inside a list must be changed before it is made into Rust.

**Consequences.** Option 1 reads as hand-written Rust and lets Rust code pass one `Comment` to
several exported structs; the price is that the name of one struct may depend on the others.
The singular is made by plain English rules (`-ies` → `-y`, `-ses`/`-xes`/`-ches`/`-shes`/`-zes`
lose `-es`, else a final `s` goes); a name the rules get wrong (`news` → `New`) is fixed by
naming the struct in the program.

**Recommendation.** Option 1, as built (`lower.rs`, `braces_store`, `singular`): the program
can always name the struct to choose the name itself. The designer may revise it.

## 78. What an exported struct takes and gives (decided 2026-11-24, built)

**What it is.** An exported struct becomes a Rust type that runs it: Rust gives it inputs and
reads outputs. Which fields are which was implicit. A computed field that holds a struct was
flattened into one output per leaf, and a struct reading names of the file was refused:

```
Foo: { n: Int32, a: n * 2, junk: n + 100 };
Out: { n: Int32, f: Foo: { n }, a: f.a };
export Out;            // gave OutOutputs { f_a, f_junk, a }

n: Int32;  m: Int32;
foo: { a: n * 2, junk: n + 100 };
baz: { r: m - 1, other: f"{m}" };
Out: { a: foo.a, b: baz.r };
export Out;            // refused ("a value the evaluator leaves as a symbol")
```

**What other languages do.** An Elm port, a Rust `#[wasm_bindgen]` struct or a protobuf
message lists its fields; nothing is exported because a function happens to read it. Spreadsheet
"named outputs" are the cells named, not the cells they depend on. Svelte/React components
list their props (inputs) and what they render (outputs) in one place.

**Options.** For outputs: (a) every computed field, nested ones flattened by path (as it
was); (b) exactly the fields the struct lists, a field that holds a struct one output of a
Rust struct type. For inputs: (A) derived from what the outputs read, wherever it is
declared; (B) the struct lists every input it needs, and a needed input it does not list, or
a listed one nothing reads, is an error; (C) derived unless some are listed.

**Decided (the designer, 2026-11-24): (b) and (B).** *Inputs revised the same day to (A):*
"you export a struct or inline define with name, just like today, but the inputs are implied
based on that, the top level unconstrained sources of that value". An export's inputs are its
own fields nothing decides and the names of the file nothing decides that its fields read
(`n` through `foo.a`, a struct of the file `bar` through `bar.a`, given as `bar_k`); listing them
(`{ n }`) is allowed, never required, and a listed field nothing reads is simply an input.
`E-UNLISTED` and `E-UNUSED-INPUT` are gone; the error for one name read two ways (an own
field `n` and the file's `n` through another definition, `E-TWO-NAMES`) stays. What follows is
the decision as it was first made; read "lists every input it needs" as "may list".

- What Rust reads is exactly the fields the struct lists that the program works out, one
  `…Outputs` per export. A field that holds a struct is one output whose Rust type is a
  plain struct named by its definition (`Foo`; one not of a definition is named by the
  export and the path, `OutF`), of the fields of it worked out as the program runs. Its
  known fields stay constants of the running struct with getters (`Pace::SPEED_UNIT`), and
  a field Rust gives is not given back. A step no listed field needs is not made: above,
  `junk` costs something only because `f` is listed.
- An exported struct lists every input it needs: a field nothing decides (`n: Int32`), or
  `{ n }`, short for `n: ^n`, for a name of the file. A name of the file that it reads as a
  value (through any other name) is its field of that name, one value. Not listing one is an
  error naming it and the field that needs it (`` `Out` reads `m` (through `b`), which it
  does not list: add `m` ``); listing one nothing reads is an error too. Each carries the
  edit that mends it (`Error::fix`: the text to insert and where, or the field to remove),
  which the REPL can offer as one click. A struct of the file with a field nothing decides
  (`foo: { n: Int32, a: n * 2 }`) is listed whole, `{ foo }`: Rust gives `foo.n` and reads
  `foo` back.
- Two exports that read the same input or the same definition are two Rust structs, each
  with its own inputs and state; what they share is written once: a struct type both output,
  and a step whose `fn` is the same in both (`targets/overlap.rs`).

**Proposed defaults built with it (the designer may revise them).**

1. *An input inside a listed struct is named by its path joined with `_`*: `foo.n` is
   `OutInputs::foo_n` and `set_foo_n`, as `distance.amount` is `distance_amount` in `pace`.
   The alternative, a nested `OutInputs { foo: FooInputs { n } }`, reads better when a struct
   has many inputs, but costs a type per listed struct and a path at each setter.
2. *A struct output's Rust type holds only its fields worked out as the program runs.* A
   field Rust gave is left out (Rust has it), a known one is a constant. The alternative,
   every field, gives Rust one type per definition whatever is known, at the cost of copying
   constants and inputs into every value.
3. ~~*A struct output that holds a `String` is built where it is read*~~ Superseded
   (question 80): a field that holds a struct is kept whole and lent, `fn p(self) -> &'a Pair`,
   whatever its fields are.

## 79. How a struct says it is exported: `export App: { … };` (decided 2026-11-24, built), and data the postlude reads in place of the keyword (decided 2026-11-27/28; built 2026-11-28, branch `build-settings`: `export` is gone)

**Built (branch `build-settings`, 2026-11-28).** `export` is gone: the parser refuses it with
what to write and a fix. What Rust sees is `x.build.visible: true;` (or `build: { visible:
true }` in the definition's braces); the Rust type that keeps a set's values is
`X.build.rust: "rust::Path";` (the prelude: `Int32.build.rust: "i32";`, `F64.build.rust:
"f64";`, `List.build.rust: "graph_std::VecList<_>";`); `memoize` is `Memoized | Recomputed |
LRU: { capacity }`; `parallel` is `Parallel | Sequential` (question 116). The postlude reads
each (`postlude.visible`, `postlude.rust`, `postlude.keeping`, `postlude.parallel`), given a
definition's settings (`settings.rs`). A path at the top of a file through `build` is said
about the name, never its values (question 117 (a) for every name: see there), so a file may
say what Rust sees of a name of a file it includes, and `graph!`, `cargo graph lint` and
`cargo graph run` read the same settings. Every program, test, example, notebook and page of
the repository says `build`. IMPLEMENTATION_LOG, "`export` goes: `build` settings".

**What it is.** A struct written only to be exported is written twice: once to define it and
once to export it.

```
App: { db, page: render: { db } };
export App;
```

**What other languages do.** Rust writes `pub struct`; JavaScript `export function f` and
`export const x = …`; Python and Elm list exports apart (`__all__`, `module X exposing (..)`).

**Options.** (1) Keep the two statements. (2) `export App: { … };` as a shorthand for the
two, `export App;` unchanged. (3) Make every name of the file exported unless marked.

**Consequences.** Option 2 adds no meaning, only a spelling: the parser makes the two items,
and everything after it (errors, the listing of inputs, the REPL) sees a definition and an
export. Option 3 would make every name a Rust item, against "pay for what you use".

**Decided (the designer, 2026-11-24): option 2.** `export App: { … };` is exactly
`App: { … }; export App;`. `export Name = rust::Path;`, which chooses the Rust type that
keeps a set's values, is a different item and unchanged.

### Proposed: no `export` keyword; each struct says how it is built, as data

**What it is.** The compiler mode is data the postlude reads (`mode: Release;` in main,
syntax question C). The same could hold for everything the `export` keyword and its
`= rust::Path` form say today, and for one more choice that has no spelling yet:

- **whether Rust sees the struct** (`export App;`);
- **the Rust type that keeps a set's values** (`export Int32 = i32;`);
- **how its outputs are worked out**: memoized (each step kept once worked out, with the
  dependency tracking that costs; question 81) or recomputed at each read. In Leptos and
  other signals libraries, recomputing a cheap step is often faster than tracking it.

The designer's sketch: a struct says `calc: Memoize | Recompute`, `store: RustType` and
`export: Bool`, and the postlude reads them.

```graph
// as fields of the struct (the sketch)
App: { db: Db, page: (render: { db }).value, export: true, calc: Recompute };
Int32: Int: >= -2147483648: <= 2147483647;
Int32: { store: "i32" };      // a set of numbers has no fields, so this does not fit
```

**The caution.** Plain field names on every struct are a problem twice over:

- **They collide with users' fields.** A shop has a `store`; a report has an `export`; a
  calculator has a `calc`. Such a program's own field would be read by the postlude as an
  instruction, or the program must rename it.
- **They become fields every struct seems to have**, which CLAUDE.md forbids ("No field is
  magic"). A walk (`for [k, v] in app`), `data`, `by_fields`, a `repr` derive and the Rust
  outputs would all meet `export` and `calc` beside the data; a struct closed with `Closed`
  would have to allow them. And a set that is not a struct (`Int32`) has no fields to say
  `store` with.

**What other languages do.**

- *Rust*: `pub` and attributes (`#[derive]`, `#[repr(C)]`, `#[inline]`): said beside the
  item, in a syntax of their own, never as fields of the value.
- *Java, C#, Python*: annotations and decorators: data about a declaration, kept apart from
  its members, read by tools and the compiler.
- *Leptos, Solid*: `create_memo` versus a plain closure: the choice to memoize is written
  where the value is made.
- *Cargo, CUE tooling*: build settings in a manifest beside the code (`Cargo.toml`,
  `cue.mod`), keyed by name.

**Options and their consequences.**

- **(a) Keep the keyword** (built): `export App;`, `export App: { … };`, `export Int32 =
  i32;`. No collision; the language has a statement kind only the compiler reads, and
  `calc` has no place yet.
- **(b) Plain fields on the struct** (the sketch): beside the definition, but three names
  collide with users' fields and appear in every walk; sets that are not structs cannot use
  them.
- **(c) One field name grouping them**, read by the postlude as `main.mode` is: `App: { …,
  build: { export: true, calc: Recompute } }`. One collision instead of three, and one name
  to leave out of walks, but it is still a field every struct may seem to have, and still
  not available to `Int32`.
- **(d) One name per file, outside the structs**, keyed by the definition: `build: { App:
  { export: true, calc: Recompute }, Int32: { store: "i32" } };`. Several statements about
  `build` are pieces of one definition (they combine), so each piece can be written beside
  the definition it is about. No struct gains a field, sets that are not structs are covered,
  and the postlude reads each file's `build` as it reads `main.mode`. Cost: the name of the
  definition is written twice, and `build` is one more name every program sees (syntax
  question K: the "arm can never match" error guards it).

**Recommendation: (d)**, as the trade that keeps "no field is magic" and covers every set;
**(c)** if the designer prefers the setting written inside the braces it is about. `export
App: { … };` stays as a shorthand for the definition plus its `build` piece until the
postlude is written. The value of `store` needs its own form: a text naming a Rust path, or a
prelude struct (`Rust: { path: "i32" }`) the postlude reads.

### Designer, 2026-11-27: a property on every struct, read by the postlude; the first is `memoize`

"I'd like the graphlang.graph to have a property on all structs for users customizing elements
of the emitted implementation. The first to consider is memoization.
`memoize: Memoize | Recompute | LRU {depth: PositiveInt}`" and "You can even write your whole
app, and then later, refine your types to include these memoize as like a profile driven
optimizer would emit, regular, easily read graphlang."

So option (b) of this question, written in `graphlang.graph` as a rule every struct gets (as the
prelude's rule gives every struct `type`), not by the compiler. To settle while designing (the
optimizer agent, DESIGN_OPTIMIZER.md):
- **Not narrowed means the compiler chooses.** An un-narrowed field is its whole set, so
  `memoize` left alone is `Memoize | Recompute | LRU`, and a pass picks; narrowing it is the
  user's (or a profiler's) choice. No default value.
- **Refining later, as plain graphlang:** statements about one name combine, so a separate file
  (`tuning.graph`, written by hand or by a profiler) can say `fib: { memoize: LRU: { depth: 1000 } };`
  without touching the app.
- **Meaning never changes,** only cost: tests check the Rust agrees under every choice.
- **Two kinds of keeping:** a field of one value kept once worked out (today's `OnceCell`), and
  answers kept across many values of one definition keyed by their givens (a memo table, which
  `LRU` bounds). Which `Memoize` means, or both.
- **The walk and user fields:** `memoize` must not show up as data in walks, `data`, `repr` or
  the Rust outputs, and a user's own field called `memoize` must not be misread; say how.
- **Names:** `depth` is the designer's; LRU caches usually say `capacity`. `PositiveInt` is not
  in the prelude yet (`Int: > 0`).
- **Names in `build` (designer, 2026-11-28):** `rust` is the Rust type that holds a set's values
  (`Int32.build.rust: "i32"`, `Cents.build.rust: "i64"`; replaces `export Int32 = i32`; the
  evaluator may compute with that primitive where the set is exactly its set, see CLAUDE.md),
  `visible: true` is visibility to Rust (replacing the earlier `build.rust: Visible`), `memoize`
  is independent of types: any definition's results kept per value or in an LRU table keyed by its
  given fields (`fib.build.memoize: LRU: { capacity: 1000 }`), `parallel` as designed.
- **Decided (designer, same day): `export` goes; the group is called `build`.** "yes do this, get
  rid of export, do visibility as a setting, and yes build is good". Every implementation setting
  sits under one field `build` (not `optim`): `memoize`, `parallel`, the Rust type that keeps a
  set's values (today `export Int32 = i32`), and **visibility to Rust** (today `export App`),
  each un-narrowed by default (a pass chooses; for visibility, nothing is visible unless said),
  narrowed in place or from a tuning file (`trip.build.rust: Visible;`). A program on events needs
  none of it: its inputs (lists nobody narrows) and the outside things it sends to define `App`,
  `In` and `Out`. Queued after the optimizer branch (`opt-passes`) lands `graphlang.graph`, whose
  postlude reads `build`.
- **Grouped (designer, same day, before the name was settled):** "maybe they're all in a 'optim' substruct so they're easier to
  sequester in one place": every implementation setting sits under one field, `optim`
  (`fib: { optim: { memoize: LRU: { depth: 1000 }, parallel: Sequential } };`), which is
  option (c) above: one name to leave out of walks, `data`, `repr` and the Rust outputs, and
  one name a user's own field could collide with.

## 80. The Rust API of a struct Rust runs: sets as types, one type per set, inputs changed together, outputs lent (decided 2026-11-24, built; `settle` replaced by question 81)

**What it is.** Rust gives a struct its inputs and reads its outputs (question 78). How the
values cross is a choice: what type an input is, where a value outside its set is refused,
whether several inputs can change in one step, and whether outputs are copied or lent.

```
Count: Int32: >= 0: <= 999;
Age:   Count;
Small: Count: < 10;
Span:  { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };
Ages:  { a: Age, b: Small, total: a + b };
export Span; export Ages;
```

As built before, `SpanInputs { lo: i32, hi: i32 }`: `new` and each setter tested `0..=999` and
`lo <= hi`; a setter was tested alone, so `(2, 9)` could not become `(20, 30)` in either order
(question 56); a struct output was built afresh at each read (`fn speed(self) -> Quantity`).

**What other languages do.** "Parse, don't validate" (Haskell, Rust's `NonZeroU32`,
`std::num::NonZero`, the `nutype` crate): a narrow set is a type only its constructor makes, and
code that holds one has nothing left to test. Rust's builder and "transaction" patterns change
several fields and test once (`std::process::Command`, database transactions). Rust getters lend
(`fn name(&self) -> &str`, `Vec::as_slice`), and return small `Copy` values by value.

**Options.** (a) As built. (b) A set narrower than its Rust type is a Rust type (a struct of one
private field, `Count::new(v) -> Result<Count, Refusal>`, `get`); the same set is one type, and
every other name for it a `pub type` alias; the struct tests only what no single value can know;
`update(|i| …)` changes several inputs and tests them together; struct outputs are kept whole and
lent. (c) (b) without the types: the struct keeps testing every set.

**Decided (the designer, 2026-11-24): (b).**

- *Typed sets.* An input whose set says more than its Rust type is of the set's type: `Count(i32)`,
  made only by `Count::new`, which refuses a value not in the set with a `Refusal` naming the
  set. A set that is every value of its Rust type has no wrapper (`Int32` is `i32`). Named by the
  program's name for the set when it has one, else by the field (`Cents`), with the struct's name
  before it if another type has that name. Exported sets (`export Percent;`) are these types too.
  graph-ui's `Interface` reads such a type through its `new`, so an editor's value outside the
  set is refused when it is read.
- *One type per set.* Two names of the same set, by what the compiler knows of the sets (not
  their spelling), are one type: `Age: Count;` is `pub type Age = Count;`. `Small: Count: < 10`
  is another set, another type with its own test. A type several exports read is written once,
  outside their modules, so values pass between them as they are.
- *What the struct tests.* Its conditions only: a `type` or condition relating inputs
  (`lo <= hi`), a field that would have no value (`small: Int8: n`), a member set reading another
  input (`user: in ids`). With none, `new` returns the struct and the setters return nothing.
- *`update`.* `g.update(|i| { i.lo = …; i.hi = …; })` gives `f` the inputs the next settle reads
  (`to_inputs`), tests every condition on what `f` leaves, and then gives each input to what its
  setter does: only what an input that differs reaches is worked out again. Refused, nothing
  changes (the inputs, staleness, the outputs of the last settle). The struct cannot see which
  fields `f` changed, so each setter compares the value with the one it has, as setters always
  did: a `Copy` input costs a compare, a list or text one clone for the working copy and one
  compare. The struct keeps each input as given, beside what it reads of it (`monitor` keeps the
  window and its mean), so that `to_inputs` can give it back. `set_x(v)` is `update(|i| i.x = v)`,
  testing only the conditions that read `x`. A kept field changed by `update` is given anew: the
  next settle reads it.
- *`settle`* stays the instant (question 56): it works out what the inputs given since the last
  one reach, and moves the kept fields. Several updates before a settle are worked out once.
- *Outputs lent.* A field that holds a struct is kept whole and lent, `fn speed(self) -> &'a
  Quantity`; a text `&'a str`; numbers, Bools, tags and the types of sets of numbers by value.
  Known fields stay constants.
- *`Refusal`* (graph-runtime) replaces `Mismatch`: the set or struct that refuses, the inputs
  the failing test reads (none for a set's own type), why, and where the test is written.

**Not built yet.** A struct type given as an input or as a member of a list (`Comment`) whose own
fields narrow it: today the list or struct is one value of the set's type (`FixedComments`, a
`Vec` of `Comment` whose `user`s are 3, 5 or 8), not a `Comment` with a `user: Users`. A struct
type with a `type` of its own, given by Rust, would get a `new` testing it and private fields.

## 81. Demand-driven outputs: nothing is worked out until it is read (decided 2026-11-24, built)

**What it is.** When does a struct Rust runs work its outputs out? Question 80 kept `settle`:
setters and `update` marked what an input reaches, and `settle` worked out every output that
was marked, each with a `…_changed()` flag.

```
Two: { a: Int32, b: Int32, big: slow(a), small: fast(b), both: big + small };
```

With `settle`, reading `small` after a change of `b` also works out `both` (and `big` if `a`
changed), whether or not anyone reads them.

**What other languages do.** Salsa (rust-analyzer), Adapton and Jane Street's Incremental
work out a query when it is asked, keep the answer, and forget what an input change reaches;
Excel recalculates eagerly; Rust's `OnceCell` / `LazyCell` are the plain form of "worked out
on first read, kept".

**Options.** (a) `settle`, eager over what changed (as built in question 80). (b)
Demand-driven: a getter works out its value on first read, only the steps it needs, and keeps
it; `update` forgets only the steps an input that changed reaches. (c) Recompute on every
read, no cache.

**Decided (the designer, 2026-11-24): (b).** "it will be demand driven full lazy on the rust
side. When requesting a value from the outputs in rust, the minimum is recomputed."

- The struct keeps its inputs once (`inputs: XInputs`, read with `inputs()`), and one
  `core::cell::OnceCell` per step a getter may need. Getters are on the struct, `&self`: a
  number, Bool, tag or a `Copy` type of a set by value, a struct, text or list by reference.
  A step reads the steps it needs through their getters, so reading one output works out
  exactly the steps it needs (`crates/graph/tests/demand.rs` counts them).
- `update(|i| …)` is the one way inputs change: the closure changes any of them at once, the
  struct's conditions are tested on what it leaves, refused nothing changes, and for each
  input that differs from the copy taken before the closure ran the cells it reaches
  (directly or through other steps, from the static dependency graph) are taken, as straight
  code. Setters stay as one-line shortcuts, `set_x(v)` is `update(|i| i.x = v)`.
- A `Stateful` struct (question 45) moves to its next pass with `step()`: the fields read
  through `last` are given back, through `update`. There is no other instant.
- No `settle`, no `…Settled` view, no `is_stale`, no `…_changed()`: a reader that wants to
  know whether an output changed keeps the value it read and compares (graph-html's page diff
  compares the old and new page already; the reactive-page example does so).
- `OnceCell` makes the struct `!Sync` (it is `Send` when its values are). A `Sync` variant
  would keep each step in a `std::sync::OnceLock`, with the same code; not built.
- A struct whose steps may trap (a recursion as the program runs) or call templates is still
  written settled (`settle`, its view): its getters would need `&mut self` for the templates'
  memo. Rare; the Graph trait covers both (`outputs(&mut self)`).

## Decided 2026-11-24: a literal is sugar for narrowing a literal maker (built)

**What it is.** The designer: "add the custom literals and literal sugar so that primitives
can also be structs with a certain style … and then you can literally parse it like a
compiler to make compiler additions using pure data", and "`MyNumberType: {..Literal,
tag: "df"}` means `1.0df` makes a custom literal"; "this feels much more 'global' than
op". Book page: [Literals](book/src/operators/literals.md).

**Decided.**

- **A literal is sugar,** like `a + b` (`((a.add | b.add): { left: a, right: b }).value`)
  and `f"…"` (`(format: t"…").value`): `1.5` is `(numeral: { text: "1.5" }).value`, and
  `5km` is `(km: { text: "5" }).value` for the maker whose `suffix` is `"km"`. The data
  given is what was written, as text; a minus sign written straight before the digits is
  part of it (`-128` is `{ text: "-128" }`).
- **The base case is in the language.** The prelude's `numeral` reads the digits, `_`, the
  `.` and the minus sign. It writes no number itself (every number written out is made by
  it): a digit's value is how many digits come before it, the length of a text, and ten
  is `"0123456789".len`. Literals are known when compiling, so each folds to a constant;
  the evaluator keeps the value of each maker and text once worked out (`literals.rs`)
  and never answers a literal natively. Generated Rust is unchanged: the constants it was.
- **A suffix is data, scoped like a name.** A maker is a definition at the top of a file
  whose braces (in the chain of `:`s on its right) write `suffix: "…"` as a text. Its name
  plays no part. `Literal: { suffix: Str, text: Str, number: (numeral: { text }).value,
  value: _ };` in the prelude is the shape, copied as the designer sketched it:
  `in_kilometres: { ..Literal, suffix: "km", value: Kilometres: { amount: number } };`
  (a copy, not `Literal: { … }`, because a field a narrowing adds cannot be read by its
  bare name in the braces, while a copied one can). A suffix is seen in the maker's file and the files
  that include it; a file's own maker hides an included one in that file only; two
  included files with makers of one suffix make the literal an error naming both
  (`E-SUFFIX`); a suffix no maker has is an error at the literal (`E-SUFFIX`). `suffix`
  joins the names of notation (`notation`, `NOTATION`): a field of that name is behaviour.
- **Plain literals always mean the prelude's `numeral`,** looked for in the library's own
  scope: a program's own `numeral` does not change what `1.5` is, for that program or any
  other.
- **The grammar stays fixed:** the parser recognises the shapes (`ast::NumberLit`, the text
  and the suffix) and never reads the program to do it.

**Sub-points settled with plain defaults (each can be revised):**

1. *Exponents and other bases.* `1e5`, `2.5E-3` and `0x1F`, `0o17`, `0b101` are refused
   by the parser, as before ("not a number the language knows"). So a suffix never starts
   with `e` and a digit (Rust's lexer reads that as an exponent; `5em` is the suffix `em`).
   Rust and C++ read `1e5` as a float; an exact reading (`100000`) would be the natural one
   here, written in `numeral`, if wanted later.
2. *Texts take no suffix.* `"select"sql` is refused with a message. A text written out is
   the leaf the data of every literal is written in, so it is not sugar for anything (the
   regress stops there, as the "everything is a struct" decision says). **Recommended for
   later:** a *prefix* before a text, as `f"…"` and `t"…"` are, rather than a suffix after
   it: `sql"select * from t where id = {id}"` would be the maker whose `prefix` is `"sql"`
   given what `t"…"` gives (`{ text: "select * from t where id = {}", with: [id] }`). That
   is Scala's string interpolators (`sql"…"`, `json"…"`), keeps the holes, and makes `f`
   the prelude's prefix maker (`format`) instead of a word of the parser. Not built: it
   changes how `f"…"` is found, so it waits for you.
3. *Numbers of the everything-is-a-struct decision.* Not built, and not needed: a maker's
   `value` is whatever the maker says, so `numeral` gives the number values the compiler
   has today, and `5km` gives a `Kilometres` struct.

**Why `numeral` and not `number`.** Patterns unify with the names in scope (question 75),
so a library name is also a test in every pattern that writes it as a bare name. Named
`number`, the maker turned the prelude's own `match one { number: Numeric => number, … }`
(in `Html` and `html_part`) from "call the number `number`" into "is it the maker", and the
HTML library stopped building. `numeral` (a text that names a number) is rarely a name a
pattern makes. The same holds of every name the prelude adds: this is a cost of question
75's rule worth knowing, not a special case of literals.

**Cost** (release build, best of 5, before and after): TodoMVC notebook 2.308 s and
2.334 s; the reactive page 0.293 s and 0.299 s; `html.graph` 0.125 s and 0.126 s; the units
library as it was 0.113 s and 0.114 s; the tour's match 0.039 s both. Each literal text is
worked out once, so numbers written out cost about 1 %. What costs is a maker: its
definition is checked with a text not known, and working `numeral` out over such a text
takes about 16 ms, so the units library with its four makers is 0.177 s (the units, trip
and sensor notebooks 0.039 s to 0.077 s). Open point: check a maker's definition once per
shape (the four differ only in `suffix` and the quantity), or let `Literal`'s `numeral`
wait until a text is given; recommended: the first, in the evaluator, if it matters.

**Limits.** A maker's suffix is read where it is written as a text in its own braces; a
maker that gets its `suffix` only by `..` copying another struct is not found. Errors in a
maker's working point at the literal, with a `because` line naming the maker.

## 90. Are the arms of a `match` tried in order? (decided 2026-11-25: yes, the first that fits wins; built)

**What it is.** A value may fit two arms of a `match`: `match n { > 0 => 1, > 3 => 2, _ => 0
}` with `n` 5, or `match shape { Circle => …, Square => … }` with open structs and a shape
that has both an `r` and a `side`. The book said the arms are not tried in order and a value
must not fit two: the compiler refused a `match` whose arms it could not prove apart, so
open structs needed a field that tells them apart, or `Closed`.

**What other languages do.** Rust, Haskell, OCaml, Elm, Scala, Swift: arms are tried top to
bottom, the first that fits wins, and an arm that earlier arms always take first is
reported ("unreachable pattern"). Prolog clauses are ordered too. Only languages built on
unification without order (CUE's disjunctions) ask alternatives to be told apart.

**Options.** (a) Arms apart (what the book said): the order never matters, but open structs
need a telling-apart field, and a proof the prover may not find refuses a correct
program. (b) The first that fits wins (decided by the designer): what every functional
language does; overlap is allowed and has one meaning; an arm the ones above always take is
a warning.

**Decided and built.** (b). Inside arm *k* the value is known to be in arm *k*'s set and in
none of the sets of the arms above it (`matching.rs`, `take_nth`, with `excluded`). An arm
that is only `_` or a new name fits every value, wherever it is written. `W-ARM-NEVER`
names an arm covered by the arms above it, in every place the `match` is worked out on a set
(a value known while compiling is not judged). Coverage is unchanged: the arms must cover
everything the value is known to be. The Rust is a plain ordered `match` (`4.. => 2, 1.. =>
1, _ => 0` for `> 3`, `> 0`, `_`), and `Circle | Square` with no telling-apart field is an
`enum` of the two structs with a `match` on it. Tests:
`crates/graph-compiler/tests/sections/s05_match.rs`. Book: [Match](book/src/match/README.md),
[Arms over structs](book/src/match/arms-over-structs.md).

**Left.** A struct written in the program and given where a choice of open structs is
expected (`v: Circle | Square` given `{ side: 1 }`) is, while compiling, a `Circle` whose `r`
is not known or a `Square`: a `match` whose first arm is `Circle` then waits for a value
that arrives while the program runs, where a value Rust gives is one or the other by its
type.

## 84. The operator table as data: a prelude struct the parser reads? (decided 2026-11-25: option 2, with the Rust parser kept and checked against the tables; built 2026-11-28)

**What it is.** `a + b` is short for narrowing `add`, `a * b` for `mul` (the decision
above, and [Operators](book/src/operators/README.md)). Which token reads which field, how
tightly each binds and which way a chain of them groups are written in the parser
(`graph-syntax`), not in the language: `*` binds tighter than `+`, `a - b - c` is
`(a - b) - c`. The designer's direction ("compiler additions using pure data") raises the
next level: write that table in the prelude, as data, and have the parser read it.

```
operators: [
    { token: "+", field: "add", binds: 6, groups: "left" },
    { token: "*", field: "mul", binds: 7, groups: "left" },
    { token: "==", field: "eq", binds: 4, groups: "none" },
    …
];
```

**What other languages do.** Haskell (`infixl 6 +`) and Swift (`precedencegroup
AdditionPrecedence { associativity: left; higherThan: …}`) declare fixity in the library,
and the parser reads it after names are known (Haskell parses operators flat and
re-associates them once fixities are known). Rust, C, Python and Go fix the table in the
grammar. Agda and Lean 4 let notation and its precedence be declared in libraries.

**Options.**

1. *Keep the table in the parser* (today). The grammar never depends on the program; a
   program can be parsed with no prelude at hand (the REPL, the notebook, highlighting,
   error recovery); the book states the table once.
2. *The table is a prelude struct, read by the parser before any program.* The prelude is
   fixed, so the grammar still does not depend on the program; the table becomes something
   a reader can find and `show`. The parser then needs the prelude parsed and that struct
   worked out first (a two-stage start), and the prelude cannot use operators until the
   table is read (it is written without them, as `numeral` is written without numbers).
3. *As 2, and programs may change it.* That is question 85.

**Consequences.** Option 2 changes nothing a program can write; it moves a fact from Rust
into the language, which is the "no magic" direction. Its cost is the start-up order and a
parser that is given a table rather than knowing one, which makes error messages about
operators harder to keep good.

**Recommendation.** 1 for now; 2 when the prelude is read before parsing for another reason.
Nothing waits on it.

**Decided (2026-11-25), built 2026-11-28 (branch `op-tables`).** The tables are in the
prelude, `operators` (`binary`, `prefix`, `postfix`, `surround`, `symbols`; each entry a
`Fixity` with `field`, `rank: UInt8` and `associativity`, DESIGN_TYPES §7). Until the parser
is written in the language (`parse.graph`), the Rust parser stays, climbing by its own copy of
the tables (`graph_syntax::book::operators`), and a compiler test checks the two agree entry
for entry. So no start-up order is needed yet: the prelude is not read before parsing.

## 85. May a program add operators or notation of its own?

**What it is.** With literals as data (decided above), a program can add a new *literal*
(`5km`) without touching the parser. The next step would be a program adding a new
*operator* (`a <+> b`, `v ⋅ w`) or new notation (a `sql { … }` block).

**What other languages do.** Haskell, Swift, Scala, OCaml and F# let a library define new
operator symbols with a precedence; Haskell code is known for operator soup (`<$>`, `<*>`,
`>>=`, `.:`). Lean 4 and Racket let libraries add whole syntax (`notation`, `macro`,
`syntax`), which makes a file unreadable without its imports, and tools (highlighting,
formatting) need to run the library to parse. Rust allows none: a fixed set of operators,
each a trait (`std::ops`), and macros (`sql!{…}`) for anything else, marked by `!` so a
reader sees where the grammar is not the usual one. C++ allows overloading the fixed set,
and user-defined literals (`5_km`) but no new operators.

**Options.**

1. *No:* the operators are fixed (question 84, option 1 or 2); a program adds behaviour to
   them through fields (`add`) and new literals through makers. What a file means can be
   parsed without reading any other file.
2. *New operator symbols from a fixed set of characters,* each declared as data in the file
   that defines it (`operator: { token: "<+>", field: "combine", binds: 6 }`), scoped like
   suffixes. The parser must then read declarations first, so a file is parsed in two
   steps, and a symbol means different things in different files.
3. *New syntax* (blocks, keywords). Racket's power and Racket's cost.

**Consequences.** Every option beyond 1 makes the grammar depend on the program, which the
literal design was careful not to do; tools that read one file (the notebook's
highlighting, the formatter, the book's own parse test) would need the files it includes.

**Recommendation.** 1. Rust's trade: a fixed, readable set of operators, with fields for
meaning and literal makers for new values written out. Revisit if a case study needs an
operator the set does not have.

## 86. `*` alone as "anything", and `Any` written as a struct

**What it is.** `_` is "anything" (the set of every value) and a pattern that keeps no
name. Two proposals from the designer:

- **`*` in place of `_`,** told apart from multiplication by where it stands, as a minus
  sign is told apart from subtraction: `x: *;`, `{ a: Int32, b: * }`, `match p { [*, 0] =>
  … }`, and `[..*]` for "a list of anything".
- **`Any` as a definition in the prelude,** `Any: { k: Any for k in Str };` (a struct
  whose every field, of any name, is again `Any`), with `_` as sugar for it and `..Any` in
  braces for "and any other fields": `{ id: Int32, ..Any }`.

**What other languages do.** `_` is the wildcard in Rust, Haskell, OCaml, Scala, Swift,
Python's `match` and C#. `*` is "anything" in globs, SQL's `select *`, Kotlin's star
projection (`List<*>`) and Python's `*rest`. TypeScript has `any` and `unknown` as types;
`{ [k: string]: unknown }` is its "any object", and an open object type
(`{ id: number; [k: string]: unknown }`) is its `{ id: Int32, ..Any }`. JSON Schema writes
`additionalProperties: true`.

**Options for `*`.**

1. *Keep `_`* only. One spelling, the one most languages use; `*` stays multiplication.
2. *`*` as well as `_`.* Two ways to say one thing (against "one obvious way", question 74).
3. *`*` instead of `_`.* `*` reads as "any" to people who know globs and SQL; but `[*, 0]`
   next to `[x * 2, 0]`, and `{ b: * }` next to `{ b: a * 2 }`, ask the reader to tell
   the two apart by position, and `_` already means "no name" in patterns, which `*` does
   not say.

**Options for `Any`.**

1. *Keep `_` as a word of the parser* for "anything".
2. *`Any: { k: Any for k in Str };` in the prelude, `_` short for `Any`.* `_` becomes
   ordinary: a definition a reader can look up. But that `Any` is every *struct*, not every
   value: numbers, texts, Bools, lists and tags are not structs today. It is "anything"
   only once everything is a struct (the decision of 2026-11-23, not built), and even then
   its definition mentions itself without end, which the compiler must take as a set
   (section 8) rather than work out.
3. *`..Any` only,* for "and any other fields" in a struct pattern, without changing `_`.
   This is question 49 (does a struct say all of its fields?): `{ id: Int32, ..Any }` is
   its "open struct" spelling. It reads well, and needs `Any` to be a struct of every field.

**Consequences.** `*` in place of `_` changes every program and the book for a spelling,
and makes `*` mean two things. `Any` as a prelude struct is the "no magic" direction, but
only true once everything is a struct; before that it would make `_` mean less than it does.

**Recommendation.** Keep `_` (option 1 of both), and take `..Any` up with question 49 and
when everything is a struct: then `_` can become sugar for `Any`, as `1.5` became sugar for
`numeral`.

(Question 49 is decided, 2026-11-24: structs stay open, so "and any other fields" needs no
spelling; `..Any` is not taken for it. A struct with no other fields is narrowed by the
prelude's `Closed`.)

## 87. Reading a field by a name held in a value: `s[k]` (decided 2026-11-24 with plain defaults, built)

**The designer's decision:** "we should be able to read fields by computed names, that's a
basic dynamic feature." What was left to settle was how it is written, what it means for each
kind of name, and what reading a name that is not there gives. The defaults below are built;
each can be changed in one place if you choose otherwise. Book: [Reading a field by its
name](book/src/data/reading-a-field-by-its-name.md).

**What it is.** `s.x` reads a field whose name is written in the program. A program that
holds the name in a value (walked from a table, given by Rust, worked out) had no way to read
the field except the library's `get`, which always answers "the field or `None`", even
where the name is certainly there. The motivating program, a syntax table:

```
binary_ops: { k: v for [k, v] in [["+", "add"], ["*", "mul"]] };
binary: { op: { ..Binary, value: ((left[f] | right[f]): { left, right }).value }
          for op: f in binary_ops };
```

**1. Spelling: `x[k]`, the brackets of a position.** One rule: *`x[k]` reads the member of
`x` that `k` names.* A text names a field (`s["x"]` is `s.x`, on any value that has fields: a
number's `add`, a list's `len`); a whole number names a position of a list, and the field of
that name of a struct whose names are numbers. Which one a number reads on a value is what
`for` already tells apart (a list is walked as its members, a struct as its fields), so no new
distinction is made. Considered and not taken: saying that positions *are* a list's field
names (`0`, `1`, …) and so a single "field named k" rule. A list's fields are `first`, `rest`,
`len` and the library's; walking a list does not give positions as names; and a list would
then have fields no walk shows. Also not taken: a new mark (`s.(k)` as OCaml-like, `s.[k]`),
which would be a second spelling for what brackets already mean.

**2. What it means for each kind of name.**

| `k` | `s[k]` | Rust |
| --- | --- | --- |
| a known text | exactly `s.k`, with its errors | the field |
| one of some names, `"a" \| "b"` | the union of those fields; each read must build | `match k.as_str() { "a" => …, _ => … }` |
| any text (`Str`) | must be known to be one of `s`'s names (narrowed by a `match`, `n: ("a" \| "b") => s[n]`), or it does not build | the same `match` |
| a map's name not known when compiling | does not build; help: `get` | `get` is one `HashMap::get` |

**3. A name that is not there.** *It must be known to be there, as `s.x` and `xs[i]` must*:
where the compiler cannot see that every name `k` may be is a field, the program does not build
(`E-NO-FIELD`, naming the field, "the name may be `"q"`", and the help: narrow with a `match`,
or use `get`). `get` stays as it is and is the read that asks: the field, or `None`. The
two are one idea with two answers for "not there", not two ways of doing one thing: `s[k]` says
the name is there, `get` asks.

What other languages do: Python's `d[k]` raises `KeyError` and `d.get(k)` gives `None`; Rust's
`map[&k]` panics and `map.get(&k)` gives `Option`; JavaScript's `o[k]` gives `undefined`;
TypeScript types `o[k]` by `keyof`, and with `k: string` either refuses or (with
`noUncheckedIndexedAccess`) adds `undefined`; CUE's `s[k]` is an error when the field is
absent. The default here is Rust's and Python's pair, with the panic or exception moved to
the compiler, which this language can do because it sees the names.

Options for "not there" and their consequences:
- **(a) Refused unless known (built).** Agrees with `.name` and with positions ("A position can
  be read only when the list is known to have it"); no run-time failure; static = dynamic
  without a new tag. Cost: on a map from Rust, `m[k]` with `k: Str` never builds; it is
  `(get: { from: m, at: k }).value`, which is longer.
- **(b) `None` where it is decided as the program runs.** `m[k]` on a map would be
  `get`, and `s[k]` with `k: Str` on a struct with known fields would be its fields or
  `None` (a `match` with `_ => None` in Rust). Shorter for maps; but then positions of a
  list whose length arrives would for consistency also give `None`, which changes lists,
  or lists and fields differ (a special case).
- **(c) `never` as the program runs, refused at Rust's door.** A struct reading `m[k]` would
  refuse, in `new`, inputs whose map lacks `k`. Matches question 54's way 2, but it puts a test
  of data at the door that most programs would rather match on.

Recommended and built: (a). If you prefer (b) for maps only, it is one arm in
`graph-compiler/src/book/named.rs` (a map's name not known: `map_get`), but the book would then
have to say why lists differ.

**4. Static = dynamic.** The compiler's set for `s[k]` is the union of the fields `k` may name,
each chosen exactly when `k` is its name: the same as what the evaluator gives for any one
`k`. Closed (`Closed`) and open structs behave the same, since a value has the fields it is known
to have; a name it is not known to have is refused in both.

**What was built.** `named.rs` (the evaluator: a known name is `get_field`; a set of names that
can be listed is a choice on `k`, each field read as `.name` reads it; any text needs a proof
that it is one of the names; a name chosen by a run-time choice reads each side); the error
names the value as `.name`'s does; the generator writes a chain of `x == "a"` choices on one
text as a `match` on `x.as_str()` (any `match` on a text gains this), and a `get` from a map
outside a clause as one `get` in place of `contains_key` and `get().expect()`. Target
`fields_by_name.rs` (hand-written), conformance tests `s04_fields_by_name.rs`, the Rust
agreement test `crates/graph/tests/fields_by_name_rust.rs`.

**Settled since (2026-11-25).**
- Fields named by numbers (`{ i: n for [i, n] in pairs }`) are shown, walked, read by
  `s[k]` (a number known or not when compiling) and by `get`, and have a Rust form: a field
  `0` of a known struct is `_0` in Rust (`crates/graph/tests/fields_by_name_rust.rs`).
- `[v for "x": v in point]` is `[3]`. It was `[]` where the program itself was called `v`
  (`v: [v for "x": v in point]`): the pattern read the name being defined, as patterns
  read every name in scope; that now warns (`W-PATTERN-READS`).
## 88. A condition across a list's members: `Unique`, "no member twice" (decided 2026-11-25: option B, built)

**Built (2026-11-25).** `is_unique` is a field of every list, written in the prelude (`Cons`):
`match [m for m: == first in rest] { [] => rest.is_unique, _ => false }`, and `true` for
`Empty`. Equality is the language's `==`, so a list of structs needs their `eq` (`..by_fields`
compares field by field); a struct with no `eq` has no `is_unique`. A list with no repeat is
said as a condition of the struct that holds it, the way any condition across fields is:

```
Users: { ids: [UserId; _], ids.is_unique: true };   // or `type: ids.is_unique`
```

`Users: { ids: [3, 1, 3] }` is refused, naming `ids.is_unique`. No short form on the list's
own set (`ids: [UserId; _]: Unique`) was added: it needs option A below (inside `xs: { … }`
the name `xs` is the struct being written, and lists do not carry `type`).

- Cost when compiling: each member is compared with those after it. 1000 whole numbers take
  1.5 M steps (0.3 s in a debug build); 300 structs with `..by_fields` take 17 M steps (of
  the 20 M budget), almost all of it `by_fields`' own `eq` (about 400 steps a comparison).
  The first spelling tried, `match rest { [.._, == first, .._] => false, … }`, was ten times
  slower: a pattern with two `..` tries every split and makes a list for each.
- Rust: a list Rust gives is asked as the program runs (`ListOp::IsUnique`): a `HashSet` that
  stops at the first repeat for members that are `Hash` (whole numbers, texts, Bools, tags,
  lists of them), a sort by `total_cmp` and a scan with `==` for floats (members `==` to each
  other are then side by side: `-0.0` and `0.0`; `NaN` is `==` to nothing), and each pair
  compared otherwise. As a condition it is tested in `new` and `update`, reading the list
  borrowed (`crates/graph-codegen/tests/targets/unique.rs`; `crates/graph/tests/unique_rust.rs`
  checks Rust and the evaluator agree). A list of known length whose members arrive
  (`[a, b, c].is_unique`) is asked the same way.
- Not built: `is_unique` of a list of structs that arrives while the program runs (Rust's
  derived `==` is not known to be the members' own `eq`).
- The Runner panel's list editor marks a member given twice only for sets and maps. For a
  list it would need to know, from `/api/flow`, that the program asks for no repeat; what
  reaches it now is the list's own set (`[Int32; _]`) and the refusal of the value given,
  at the whole list. Marking the member would need either flow to look for `is_unique` by
  name in the program (a special case, not built) or a set of lists that says "no repeat"
  itself (option A), which `InputShape` could then carry as it carries a set's members.

**What it is.** A set of lists whose members are all different (ids, say) cannot be written
today. The natural spelling is a prelude set that a list is narrowed by, `ids: [UserId; _]:
Unique;`, written the way a struct type checks itself, with a `type` field:

```
Unique: xs: { type: match ({ x.repr: x for x in xs }) { NotUnique => false, _ => true } };
```

It does not work, for two reasons found when trying it (2026-11-24):

- `xs` in `xs: { … }` names the struct being written, not the value it narrows: inside the
  braces `xs` has the one field `type`, so `for x in xs` is `E-WALK` ("a struct is walked
  as its fields"), and `xs.len` is `E-NO-FIELD`.
- A list is not given the default rule's `type`: `(["a", "b"]) is xs: [_; _]: { type: … }`
  is `false` for every list, since a struct pattern asks that its fields be there and a list
  has no `type`. So `[Str; _]: Unique: ["a", "b"]` is refused like `["a", "a"]`.

Spellings with `match` and `never` (`Unique: xs: [_; _]: match … { NotUnique => never, _ =>
_ }`) are refused too: a value's name is read only inside the braces that follow it.

(`repr` does tell members apart for numbers, texts and lists, `("a").repr` is `"\"a\""`; a
struct of yours has no `repr` unless it writes one, so `x.repr` would refuse a list of
plain structs. Keying by the member itself is not possible either: a field name is a text.)

**What other languages do.** Most say it with a type that cannot hold a repeat (a set, a
map keyed by the id) rather than a list with a check; refinement types (Liquid Haskell, F*)
and JSON Schema's `uniqueItems` state it as a predicate on the whole list. In Rust it is a
`HashSet`, or a check at the door (`set.len() == vec.len()`).

**Options.** (A) Let a name written before a chain (`xs: [_; _]: { … }`) mean the whole
value being narrowed, so its `type` sees the list, and give lists the default rule (a list
then has a `type` field when it is narrowed by a struct with one). (B) A condition written
as a section over the whole value (`.is_unique`, a prelude field of every list worked out
with the comprehension above), used as `[UserId; _]: .is_unique == true`. (C) Say
uniqueness only by shape: a struct whose field names are the ids (`{ k: Name for k in UserId }`
or a map made from pairs), as the reactive page now does for its users.

**Consequences.** (A) changes what a value's name means in every chain and needs lists to
carry the default rule (a cost for every list). (B) needs a prelude field of lists and
sections over a whole value; Rust's door check is a `HashSet` length compare. (C) works for
a key with a value; it cannot say "a list of ids with no repeat" when there is nothing to
key. (`in` over the names of such a struct, to pick one of the ids, is built as
`in [k for k: _ in users]`: question 89.)

**Recommendation.** (B): it adds one field written in the prelude, no new meaning for names,
and the editor can refuse a repeat as it is typed (the list editor already marks a set's
member given twice).

---

## 89. An input `in` a list that other inputs decide (built 2026-11-25 with the defaults below; one point open)

**What it is.** A set made with `in` from a list that is only known once other inputs are
given. The reactive page's users are a map from id to name, and the user looked at and each
comment's author must be one of the ids there are, not any well-formed id:

```graph
users:    { who: name for [who, name] in [[UserId, Str]; _] }: {};
selected: in [who for who: _ in users];
comments: [{ author: in [who for who: _ in users], words: Str }; _];
Pick:     { ids: [Int32; _], sel: in ids, twice: sel * 2 };    // the same in a struct Rust runs
```

Before, `in` on a list not known yet was refused at the top of a file (`ids: [Str; _]` written
as a set) and in a struct Rust runs (rust-gaps G8), so `selected` was typed `UserId` and
checked only by its pattern.

**What other languages do.** Type systems mostly cannot say it: TypeScript and Rust check a
foreign key at run time (`ids.contains(&sel)`, `map.contains_key`); databases say it as a
foreign key checked when a row is written, all of a transaction together; form libraries
offer a `<select>` of the current options and mark a value no longer among them.

**What was decided (the defaults built).**
1. *The meaning is the book's own.* `in xs` is the set of the members of `xs`; when `xs`
   depends on inputs, the set is the members it has once they are given. A set of lists used
   where a list is needed is some member of it (as any set is, `make_member`), so `in ids` with
   `ids: [Str; _]` not given yet builds, its members' set (`Str`) being all the compiler knows.
   Given, a value outside is refused, naming the value and the set (`"u7"` is not in
   `in [k for k: _ in users]`). No new rule: the evaluator already tested a value against a set
   made with `in` from a list not known (`fits_listed_res`); what was missing was a list *set*
   standing for its member, and Rust's test.
2. *Rust tests it as a condition of the struct*, as `lo <= hi` (question 80): `new` and
   `update` refuse the inputs together, so removing a user together with their comments goes
   through. The test is `ids.as_slice().contains(&sel)` (one walk: a `HashSet` built for one
   lookup costs more), `0 <= i && i < n` for a range, and `users.contains_key(&selected)` for
   the names of a map: the list `[k for k: _ in m]` is never made, since asking whether `m`
   has `k` gives exactly what walking its names would. A value seen as a member of such a set
   anywhere but a field Rust gives (`x: (in ids) + 1`) is still refused, since nothing would test it.
3. *The editors* (`/api/flow`): such an input is a dropdown of the members as they are now,
   following the other inputs; a value no longer among them is kept and marked refused, not
   changed. (This was already built for `in users` with a list; it now works for the walk form.)

**Open point: is `in s` on a struct the set of its names?** `in users` with `users` a map is
refused (`E-NOT-LIST`, pointing at `in [k for k: _ in users]`). Options: (a) as built, `in`
takes lists only; (b) `in s` of a struct is its names, as Python's `in dict` asks the keys;
(c) `in s` of a struct is its `[name, value]` pairs, which is what `for` walks. (b) is short
and familiar but gives `in` a second meaning for one kind of value, against "no special
cases"; (c) is consistent with `for` but rarely what is meant. **Recommendation: (a)**; the
walk form says what it means, and costs nothing in Rust.

**Still not built.** An input whose set compares it with another input (`from: Int32: <= to`)
stays refused (write the condition `from <= to: true`); a comment's key is made a `String`
to look it up
(`crates/graph-codegen/tests/targets/picks.rs` is the target).

---

## 91. What a notebook cell shows (decided 2026-11-26: the `;` alone; examples are stored as notebooks; built)

**What it was.** A code cell of the web REPL shows the value of its last statement, as IPython
shows the value of a cell's last expression: `x: 3` shows `3`, and `x: 3;` shows nothing.
The examples were `.graph` programs, every statement ended with `;`, and the loader took the
`;` off each cell's last statement so that it showed. Something else then had to say which
cells should show nothing: first a `// quiet` comment after the `;` (a comment that changes
what a tool does), then a rule of the page that folded any value over a dozen lines.

**What other notebooks do.** IPython shows a cell's last expression unless it ends with `;`,
and a notebook file (`.ipynb`) stores each cell as typed, `;` and all. A long output is a
matter of the viewer (Jupyter's "scrolled" outputs).

**Decided (the designer).** "The repl should support this. Yes, store them as notebooks, not
programs." The rule is the whole rule:

- a cell shows the value of its last declaration if, and only if, that declaration has no
  trailing `;`. Nothing else decides what a cell shows: not its size, not a comment, not a
  list of names. A cell typed into the page, a cell of an example and a cell copied from the
  Book pane behave the same way.
- The examples are stored as notebooks (`.notebook`, `crates/graph-syntax/src/notebook.rs`):
  `//!` prose as Markdown cells, every other block a code cell written exactly as a reader
  types it. The author decides per cell what shows by leaving off or keeping its `;`.
- The tools that read programs read the program a notebook stands for (each cell's missing
  `;` put back, REPL commands made comments, line for line), written beside the notebook by
  `cargo graph program` and checked up to date by `cargo-graph`'s `tests/examples.rs`.

**Built.** The loader's `;`-stripping (`shown`, the inputs rule, `Example::show`) is gone; the
eighteen examples of the tour and `crates/graph-web/examples` are notebooks (the units
example opens the book's program `pace.graph`, whose cells all end with `;`). A long value is still drawn collapsed to its outline
(`outlineOf` in `page.html`, opened by a click), as a display convenience only: it never
decides whether a cell shows.

---

## Decided 2026-11-25 (the designer): syntax as data, the postlude, editions; queued write-ups

Recorded from the designer's answers (relayed through the second coordinating session). Detail
and options: `analysis/syntax-postlude-questions.md` of the job folder (page "Syntax and
Postlude Questions").

1. **Syntax as data and the postlude: every recommendation of that document is taken**, with
   these additions:
   - Four tables in the prelude, **binary, prefix, postfix and surround**, keyed by the operator,
     with one written meaning per kind, read with `s[k]` (question 87).
   - **`is` is a binary entry:** `match left { right => true, _ => false }`.
   - **Programs may add operator entries** (question J / 85), scoped to their file (and files
     that include it), never redefining the prelude's.
   - **Compiler options (C) as the designer wrote them:** prelude `CompilerMode: Debug |
     Release; mode: CompilerMode;`, main optionally `mode: Release;`, the postlude reading it.
   - The three designer-only questions there take their recommendations: a number written
     next to a float is a conversion (write `0.25.float`); the parser stays Rust, checked by a
     test against the table; L (a short form for closed structs) waits for question 59.
2. **Question K: language editions.** An edition is a version of the prelude; a program picks
   its prelude (edition), so names added in a new edition cannot change old programs ("just
   prelude updates, so you can swap between preludes to get different language editions").
   Within an edition the guards stay: the `E-PATTERN-NEVER` error and the frozen-names test.
3. **Queued: the `export` keyword goes away**, each struct saying as data the postlude reads
   how it is exported, stored and worked out. Written up in question 79.
4. **Queued write-ups:**
   - Operator implementations as a program-wide union (`add: ^add | { left: Vec2, right:
     Vec2, value: … }`): written up in question 47.
   - Fix the outdated `self`/`this` hint at `crates/graph-compiler/src/book/eval.rs` (around
     line 1172) to point to the provided `self` (question 72).

---

## 92. A tag on a struct: `{ tag }` (decided 2026-11-26 by the designer, built; first written `tag Name: S;`)

**What it is.** `tag Inc;` makes one value equal only to itself (book, "Sameness and brands";
question 40). Messages often come in kinds that have the same fields: a click and a focus
each have a `target`. Written as plain structs, `{ target: Str } | { target: Str }` is one
set, so a `match` cannot tell a click from a focus, and Rust cannot make two variants. The
book's answer was a hand-written brand field (`Metres: { brand: metres, value: Float64 }`,
with `metres: here`). The designer asked for the same thing in one line:

```graph
tag OnClick: { target: Str };
tag OnFocus: { target: Str };
tag OnKey:   { target: Str, key: Str };
Ev: OnClick | OnFocus | OnKey;   // three sets
word: { e: Ev, value: match e { OnClick => "click", k: OnKey => f"key {k.key}", _ => "other" } };
clicked: OnClick: { target: "panel" };
```

**Decided: pure sugar, by the parser.** `tag Name: S;` is short for `Name: S: { brand: here
};`, as `tag Name;` is short for `Name: here;`. The `here` is shown as `Name` (as `metres:
here` is shown as `metres`), so `clicked` is `{ brand: OnClick, target: "panel" }`. Nothing
else enters the core: the brand is an ordinary field and the sets stay apart because the
brands differ.

- **A value gets its brand by being narrowed by the tag** (`OnClick: { target: "panel" }`),
  never by writing it. Writing it is allowed and means the same: `{ brand: OnClick.brand,
  target: "x" } is OnClick` is `true`.
- **A plain struct is not a tagged one**: `{ target: "panel" } is OnClick` is `false` (it is
  not known to have the brand). `OnClick: OnFocus` is empty (two brands), `E-NARROW`.
- **The field is `brand`**: `tag` is a word of the language and cannot be a field, and the
  book's page already calls the idea a brand. A set after `:` that says something of its own
  about `brand` meets the brand as any narrowing does: `tag T: { brand: _ }` is fine, `tag T:
  { brand: Str }` leaves nothing (`E-NARROW` where `T` is used). No rule is added for it.
- **Rust**: the brand is a constant of each tagged struct and is not stored. A tagged struct
  alone is a plain struct of its other fields; a choice of tagged structs is an `enum`, as a
  choice of structs already is, one variant per tagged struct holding it (`Ev::OnClick(OnClick)`), and
  the `match` is one Rust `match` (target `graph-codegen/tests/targets/tagged.rs`).
  No unit struct is written for the brand (its name is the struct's).

**What was built with it.** The parser reads `tag Name: S;` (`ast::Tag::of`) and
`Tag::statement` is the rewrite, used by the evaluator and by `include … as`; `here` carries
the name it is shown by. The lowering now sees an arm such as `k: OnKey` after other arms
(a test "not the first, and the third") as one alternative, so `k.key` reads that
alternative's field, and the generator writes such a chain as one `match` (it had been a
`match` inside an `if`, which failed on a field only one alternative has). A `let` of a
`matches!` test nothing reads is dropped.

**Other languages.** Rust and Haskell name each variant of a sum (`enum Ev { Click {
target }, … }`); TypeScript writes a discriminant field by hand (`{ kind: "click", target
}`), which is the hand-written brand. Here the discriminant is a field like any other, made
by `here`.

**Choice made in Rust's form:** a variant holds the tagged struct (`OnClick(OnClick)`), not
the fields inline (`OnClick { target }`), so that `OnClick` alone and inside `Ev` are one
Rust type and an arm `k: OnKey` binds a value of type `OnKey`; this is also the form a
choice of untagged structs already has (`Step::Inc(Inc)`).

**Then, the same day (the designer): `tag` is the expression, `{ tag }` the field.** `here` is
renamed `tag`, and both statements go, one way to write each: `tag Name;` is written `Name:
tag;`, and `tag Name: S;` is written `Name: { tag, … }` or `Name: S: { tag };`. `{ tag }` is
`{ tag: tag }` by the ordinary shorthand (a name `{ id }` is `id: ^id`; the word `tag` is
itself, since no field hides a word of the language), so the field is `tag`, not `brand`, and
`tag` may be a field name (`{ tag: … }`, `x.tag`, in patterns). A `tag` is shown by the name
of the outermost statement it is written in, so `clicked` is still shown `{ tag: OnClick,
target: "panel" }`. The old statements are refused with a help that writes the new form. A
set `Tag` is added beside `Str`: every value `tag` makes, of any definition (a Bool is not
one), so `{ tag: Tag }` is any struct with a tag of its own; a tag's `eq` is written in the
prelude (`tag_operators`), as the other kinds' are, so `a.tag == b.tag` works. In Rust, a
value known only as the program runs to be in `Tag`, and no more, has no form yet and is
refused.

---

**Renamed 2026-11-27 (the events design, `DESIGN_EVENTS.md` section 3, "Identity").** `tag`
is `id`, `Tag` is `Id` and `{ tag }` is `{ id }`, one concept for "unique": an id is unique to
where it is written, on a definition a kind (as above), on a value one thing, and inside a
`for` `id[k]`, one per key. The prelude's `tag_operators` is `id_operators`, and `Entity: {
id: Id }` names the things. Book: Structs, "Sameness and brands" and "Identity".

---

## 93. Types as data: what is to the right of `:` as a value describing the set, in `.type` (decided 2026-11-28: no separate description; a type is read as a value)

**Decided (designer, 2026-11-28).** A type and a value are one thing: `{ x: Int32 }` is a
type, narrowed to `{ x: 3 }` it is data, and since question 95 a field nobody narrows is its
set, so a type is read as any value is (`Between.lo` is `Int32`; `for` walks a type's
fields). There is no separate description of types: no `.type`, no `shape`, no
`reify`/`reflect` (briefly decided the same day, then withdrawn). What could not be read
becomes fields written in the prelude:

- **`|` reads `either` and `:` reads `both`**, as `+` reads `add` (question 124). When a type
  writes neither, `a | b` is `Union: { id, any_of: [a, b] }` (`any_of`, not `one_of`: `|`
  lets a value be in both, and the words match JSON Schema's `anyOf`/`allOf`), and `:`
  agrees field by field. `Ev.any_of` lists a union's alternatives; the prelude says each
  other field of a `Union` is the `either` of that field over the alternatives, so
  `Ev.target` keeps its meaning. The list holds the sets themselves (a value nobody
  narrowed is its set).
- **Conditions are operator structs.** `lo <= hi` over unknowns is the prelude's comparison
  given its two sides (the residual); refined, it is `true`. `Checked: { valid_if: true }` makes a
  checked type from a plain one: `Range: Span: Checked: { valid_if: lo <= hi }`. Conditions that must be read one by one are
  named fields (`wide: w > 0, tall: h > 0, valid_if: wide and tall`). `lo <= hi: true` stays
  as the short form nobody reads.
- **`Sound` goes**, with the evaluator's `module_rule`: `Checked` says explicitly what the rule
  over the spelling `type` said. There is no single module rule (question 111).
- **The program's text** is the one other thing that is data (statements, places), for the
  parser and the editor; `file.program` is the program a text means, and `include` is
  reading a file, parsing it and taking that field.

The design, with a lexer and a parser built this way, is the "Programs as Data" page
(claude.ai artifact GzZcXXNKv94KEEiFcKe2gq). Not built. The text below is the question as it
was asked.

*(Since question 95 was decided, 2026-11-28, a field nobody narrows holds its set: what this
question says about fields that "cannot hold a set today" is about the book before that; the
question of reading a set's description as data stands.)*

**What it is.** Everything to the right of `:` is a set: `Int32`, `> 0`, `{ x: Int32 }`,
`OnClick | OnKey`. A program can use a set (narrow by it, `match` on it) but cannot look at
it: it cannot ask which alternatives `Ev` has, which fields `Point` writes, or which id (kind)
an alternative carries. The designer suggests that a set's description is data reached
through a field, `.type`, as an operator lives in a field (`gt`, `add`; question 73):

```graph
Ev: OnClick | OnKey;
Ev.type                 // { union: [OnClick, OnKey] }
OnKey.type              // { fields: { id: { set: OnKey.id }, target: { set: Str },
                        //             key: { set: Str } } }
(Int32: > 0).type       // { number: { lo: 1, hi: 2147483647, whole: true } }
```

What it makes possible:

- **The kinds of a union**, written in the language: `[a.id for a in
  Ev.type.union]`, so a message router or a JSON reader can list the kinds of message.
- **Typed events**: an event bus that takes `Ev` and gives each handler only its kind, its
  handlers' table checked against `Ev.type.union` when compiling.
- **A typed `Machine`**: states and transitions given as sets, with the machine checking
  that every state of `States.type.union` has a transition.
- The helpers that now each have a trick (`Closed`'s `of`, the `notation` list of `data` and
  `by_fields`, a `repr` derive) read what a definition says instead (the same list as the
  `shape` proposal, "Decided 2026-11-23: types as data, second part").

**Two equalities.** A set can be compared in two ways, and they differ:

- **As a set, by its values**: `Int32: > 0` and `Int32: >= 1` hold the same values, so they
  are equal as sets; `{ x: Int32 } | { x: Int32 }` is `{ x: Int32 }`.
- **As data, by its form**: their `.type`s differ (`{ lo: 1 }` from a `> 0` and from a `>=
  1` may be normalised to the same, but `A | B` and `B | A`, or a union and the struct it
  merges to, are different descriptions).

The rule that keeps the language sound: **what `:` means never depends on the form.**
Narrowing by `Int32: > 0` and by `Int32: >= 1` gives the same values, whatever `.type`
says; `.type` is something a program reads, never something `:` consults. A program that
compares `.type`s compares descriptions, and may tell apart two sets that are equal.

**The collision.** Today `type` is a field with a meaning: a struct type writes its
condition as `type: lo <= hi`, and the prelude's rule `Sound: { k: true for k in r"type" }`
says every struct's `type` is `true` (question 70). So `Span.type` is already `true` (the
Bool), not a description, and a struct literal `{ type: … }` is already constrained.

**Options.**

- **(a) A different name**, `.shape` or `.form`: `Ev.shape` is the description, `type` keeps
  its meaning. No program changes. Cost: two words for nearby ideas ("the condition" and
  "the description"), and `shape` was proposed as a struct to narrow (`(shape: { of: Ev
  }).value`), not a field; as a field on every set it is the "field on every value" that
  CLAUDE.md forbids unless written in the language (it would need a written definition, as
  `gt` has one).
- **(b) Redefine `.type` as the description, which includes the check.** `type` becomes a
  struct, `{ union: … }`, `{ fields: …, holds: lo <= hi }`, and the condition a struct
  writes today (`type: lo <= hi`) becomes one part of it (`holds`, or the `type` written in
  braces is read as the condition part of the description). `Sound` says the description's
  check holds rather than that a Bool is `true`. One word for "what this set is", which is
  what "type" means in other languages. Cost: every `type: <predicate>` in the book, the
  prelude, `html.graph` (where `type_` is already the attribute) and the examples changes,
  and `Sound` is rewritten; a struct literal with a field named `type` is no longer free.
- **(c) Neither: the `shape` struct of the earlier proposal**, narrowed with the set as `of`.
  No collision and no field on every set, but longer to read than `Ev.type` and unlike how
  operators are reached.

**What must be known when compiling, for Rust.** A set is known when compiling, so its
description is too: reading `.type` leaves nothing in the generated Rust unless a program
keeps a description in a value that arrives while it runs (a set given by Rust), which must
then be refused or limited to sets with a Rust form (an id's variant, an enum's variant list as a
`const`). A recursive set (`List: Empty | Cons`) must describe its alternatives by name, not
unfold them, so the description is finite. Comparing descriptions is comparing data,
decidable; comparing sets by values is decided only for the kinds of fact the compiler
reasons about (question 10).

**What other languages do.** Zig's `@typeInfo(T)` (a struct describing a type, read while
compiling) is closest to (b) for unions (`.Union.fields`); C++26 reflection (`^^T`); Rust has
none (derive macros read tokens); TypeScript reads types while checking only (`keyof`);
Python and Java reflect while running.

**A set of descriptions, `Type`, and where structural equality stops being type
equality** (raised by the designer 2026-11-26, while designing events; for later). If
`.type` is a value, the descriptions form a set of their own, `Type`, and a field can hold
one. That would undo a dead end met while designing events: a field cannot hold a set
today, so a handler cannot say `topic_filter: == id` or `events_in_kind: OnClick | OnKey`
and have it mean a set (the field is narrowed instead, to one value). With `Type`, a field
`kind: Type` holds a description, and `match e { k.set => … }`, or some such, would read
it. The question it opens:

- Descriptions are data, and data is compared by its fields. But two sets that are the same
  set may have different descriptions (`> 0` and `>= 1`; `A | B` and `B | A`), and two
  descriptions that are field-for-field the same may be meant as different types: `A: {
  id, x: Int32 }` and `B: { id, x: Int32 }` differ only by their ids. (Settled 2026-11-27: the
  id is an ordinary field, `{ id }` is `{ id: id }`, so a description by form includes it and
  tells the two apart; no hidden brand is left out.)
- So `==` on `Type` must be decided: equality of form (what `EqualByFields` gives), of
  values (undecidable in general), or of identity (each written definition is its own
  type, as a brand is). Each makes a different language: by form, renaming a field changes
  the type; by identity, two programs that write the same struct do not share it.
- Related, met in the same discussion: `Name: Str: { id }` does not build, because a text is
  not a struct and cannot carry an `id` field; a text of a kind of its own needs a wrapper
  (`{ id, name: Str }`). A `Type` holding the id alongside the description would allow it
  without one. The prelude's `by_fields` was split, as decided, into `Equatable` (has `==`, however
  it works), `EqualByFields` and `OrderedByFields`, used with `:` rather than `..`; it is
  built.

**Recommendation: (b), redefining `.type`, is the designer's call.** It gives one name for
what a set is, matching how operators are reached, and the condition becomes the part of
the description it always was. If the cost of rewriting every `type: <predicate>` is too
high now, (a) with `.form` keeps the door open, since the description is the same data
under either name. Nothing is built.

---

## 94. A map made from pairs whose keys may be anything: `{ k: v for [k, v] in [[_, _]; _] }`

**What it is.** The library's `OrderedMap` (book, The library: "Values by key, in order") is
written as agreed:

```graph
OrderedMap: {
    pairs:  [[_, _]; _],
    keys:   [k for [k, _] in pairs],
    values: [v for [_, v] in pairs],
    at:     { k: v for [k, v] in pairs },
};
```

Every use with real pairs works (`OrderedMap: { pairs: [["tea", 3]] }`, pairs given by Rust,
pairs worked out by a `for`). But the definition itself, `OrderedMap` with nothing given, has no
value: its `at` is a map made from pairs whose keys may be anything (`_`), and the evaluator
refuses that with `E-NOT-PAIR` ("the names of a map are texts or whole numbers from 0"). So:

- in the prelude, nothing notices: a name of the prelude is worked out only where it is used;
- the same text written in a program does not build, since a program's statements are all
  worked out (the book's page shows the definition; its test compares it with the prelude's
  text instead of building it);
- `OrderedMap` typed alone in the REPL, or `OrderedMap.at`, is an error, not a set.

The same holds for keys `Str | Nat` (a text or a number): the evaluator asks that the keys be
all texts or all whole numbers from 0, not either.

**What other languages do.** Python's `dict` takes any hashable key, and refuses a list as a
key only when one arrives; TypeScript's `Map<K, V>` takes any `K`, and a plain object's keys
are strings; Rust's `HashMap<K, V>` asks `K: Hash + Eq` of the type, so a map of "anything" is
not written.

**Options.**

- (a) **A set, refused only for keys that are not names.** `{ k: v for [k, v] in P }` with
  keys that may be anything is the set of the maps the members of `P` make; a pair whose key is
  not a text or a whole number from 0 makes no map, so that member gives `never`, refused where
  it is used, as any empty field. `OrderedMap` alone is then a set, the definition builds in a
  program, and `OrderedMap: { pairs: [[1.5, 2]] }` is refused at its `at`, where it is read.
  This is the rule the book already has for a set that holds a value that is not there.
- (b) **Keep the refusal, and narrow the definition's keys** to what a map's names may be:
  `pairs: [[Str | Nat, _]; _]`, plus letting a map's keys be texts or numbers in one map. Then
  `OrderedMap: { pairs: [[1.5, 2]] }` is refused at the door, even when only `values` is read.
- (c) **Keep both as they are**: the definition is the prelude's and is used narrowed; the
  prelude is the only place it is written. A REPL user asking for `OrderedMap` gets an error.

**Recommendation: (a).** It makes the definition build wherever it is written (the prelude is
"code a program could have written"), keeps an ordered map of any values usable by position
when its keys are not names, and is the book's existing reading of a set with an empty member.
Nothing is on hold for it: `OrderedMap` is built and used narrowed.

---

## 95. A field nothing narrows: one member not known yet, or the set itself? (raised 2026-11-27; decided 2026-11-28 by the designer: the set itself; built)

**What it is.** A field written with a set, and narrowed by nothing more:

```graph
T:          { body: Str | None, out: match body { b: Str => b, _ => "" } };
given:      T: { body: "milk" };   // given.out is "milk": both readings agree
none_given: T: {};                 // none_given.out: "" or "not known yet"?
```

The designer said (2026-11-27): "`None | Body` is saying the value is the set of values None,
and also Body. Then `: Body` is constraining it to only contain the set of values specified by
Body. There is no such thing as 'not specified yet'." Read that way, `none_given.body` *is* the
set `Str | None`, and a `match` takes the first arm whose pattern holds the whole set: `Str |
None` is not inside `Str`, so the arm `_` is taken and `none_given.out` is `""`. The motivating
use is `html.graph`'s `Element`: it could declare `body: Body | None`, and `li: {}` would be
written `<li></li>` through `match e.body { b: Body => …, _ => [] }`.

The book, and the evaluator that follows it, read the same text the other way:

- **Reading 1 (the book today): one member, not known yet.** `body` is *some* text or `None`;
  which one is not said. `none_given.out` is "that text, or `""`": what is left is the `match`
  itself (the REPL shows `match (body is Str) { true => body, false => "" }`, and `:type` gives
  `Str | ""`). Giving more (`T: { body: "milk" }`) makes it `"milk"`, a member of that set.
- **Reading 2 (the designer's sentence): the set itself.** `body` holds `Str | None` as its
  value, nothing is ever given later, and a `match` chooses by containment. `none_given.out` is
  `""`.

They agree on everything known and on every arm that holds the whole set or none of it. They
differ on a `match` (and `is`, `==`) whose value is wider than one arm but not apart from it.

**Where the book says reading 1** (decided pages, not wording):

1. Types and interfaces: "`p: Point` says `p` is some `Point`, not known yet".
2. Given and computed fields: "Think of one value of the struct at a time: in it, each field
   holds one value." `T: { a: Int32, b: a, c: a - b }` has `c` always 0, because `b` is the one
   `Int32` that `a` holds.
3. Copying: `number_type: Numeric` "would say it holds a number"; to hold a set a field is
   written `in [Rational, Float32, Float64]` or `== Float64`. Question 93 (2026-11-26) repeats
   it: "a field cannot hold a set today … `events_in_kind: OnClick | OnKey` … the field is
   narrowed instead, to one value", and proposes `Type` as the way for a field to hold one.
4. What arrives while the program runs: "A value that is not known yet is not special. It is
   simply wide." For `clamp`'s `match n`: "When it is not [known], the test happens as the
   program runs." Compile time and run time: "When the program runs, every set that is used is
   one value."
5. Match: the book's first example, `sign: { n: Int32, word: match n { 0 => "zero", > 0 =>
   "positive", _ => "negative" } }`, is a three-way choice; under reading 2 `sign.word` is
   `"negative"`. Question 46: the arms must cover "everything the value is known to be", a
   rule about each member.
6. A REPL: `age: Adult;` then `age + 1` is "not known yet: what is left is shown", and the
   later statement `age: 30` makes it 31.
7. Seeing what is left, Running is giving more: what is left of a struct not given its inputs
   is the program that waits for them, and "give `pace` its inputs and what is left is smaller
   again".
8. Structs Rust runs: an exported struct's inputs are "what nothing decides that the struct
   reads", *including* a name of the file (`n: Int32;`) and a field of another struct of the
   file (`bar: { k: Int32, a: k * 2 }` gives the input `bar_k`). So the un-narrowed fields of
   structs that are not exported are exactly what becomes Rust's inputs.
9. Values that may be missing: `ids: [Int32; _]; // given later` and `pick: in ids`, "a member
   of whatever list `ids` will be".

**What reading 2 changes, beyond wording.**

- **Narrowing stops being "saying more".** Narrowing and question 49: what is after `:` refines
  what is before it, and the result lies inside it. Under reading 2, `T.out` is `""` and
  `given.out` is `"milk"`, so `given` is not inside `T`: a field declared `t: T` refuses `given`
  when it checks `out`, unless computed fields stop being part of what a struct type says.
  "Running is giving more" also stops holding: giving an input can change an answer, not only
  narrow it. (This is the non-monotone if-then-else of Prolog on a variable not yet bound.)
- **Two meanings for one definition.** A struct Rust runs must keep reading 1 for its inputs,
  or `clamp`'s value would be fixed at `-128` when compiling. So whether a field is "the set"
  or "one member, given later" would depend on whether an exported struct reads it (point 8),
  and the REPL's `sign.word` (`"negative"`) would not be what is left of `sign` for Rust (a
  three-way branch). That is a rule about who uses a definition, which CLAUDE.md's "no
  special-case rules" weighs against.
- **Arithmetic on a set.** With `a` holding the set `Int32`, `a - b` (with `b: a`) is either
  every difference of two `Int32`s (so `c` is no longer 0) or the evaluator remembers that `b`
  is `a`'s one value, which is reading 1 again.
- **A `match` that covers every member may have no arm.** `match body { b: Str => b, None =>
  "" }` covers `Str | None`, but neither arm holds the whole set, so on `T` with nothing given
  it has no value (`E-MATCH`). Every such `match` needs a last `_` for the definition alone to
  have one.

**What other languages do.**
- **Every typed language with parameters** (Rust, Haskell, TypeScript at run time): `x:
  Option<String>` is one value not known until it is given. Reading 1.
- **CUE**: a field left `string | null` is *incomplete*: comparing it, or an `if` on it, is not
  decided, and exporting it is an error. CUE never takes the "else" of an undecided test. It
  does have **defaults**: `body: *null | string` means `null` unless something narrows it;
  unified with `"milk"` the default is dropped. That is the `li: {}` behaviour, marked where it
  is wanted.
- **TypeScript's conditional types** have both readings, at the type level: `T extends string
  ? A : B` is taken member by member over a union (reading 1, "distributive"), and `[T] extends
  [string] ? A : B` asks whether the whole union is inside `string` (reading 2).
- **Prolog**: `( X == a -> P ; Q )` with `X` unbound takes `Q`, and binding `X` to `a` later
  does not revisit it: the classic source of answers that change when more is known. Mercury
  forbids it through modes.

**Options.**

- **(A) Keep reading 1.** Nothing changes. `html.graph` keeps writing an element's inside by
  walking it (`[inside for "body": inside in e]`): a struct says only what is known, so `li:
  {}` has no `body` and is written `<li></li>` (checked: it is, today). Declaring `body: Body |
  None` on `Element` would make `li: {}` wait for its body (checked: `(li2: {}).html` on such
  an element does not build today, `E-NEVER`).
- **(B) Reading 2 inside the program, reading 1 for what Rust gives.** A field nothing narrows
  holds its set; a `match` chooses by containment; only the inputs of a struct Rust runs (and
  the names of the file it reads, point 8) are values given later. Rewrites points 1 to 9 of the
  book, question 46, what is left, the REPL page, and the evaluator's core (a field given as a
  set is today made "one member" in one place, `make_member` in `book/eval.rs`; the residual
  layer and every struct Rust runs are built on it). Large, and it brings the consequences
  above.
- **(C) Reading 1, plus a usual value that any narrowing replaces** (CUE's default). Something
  written in the definition says which member the field holds when nothing narrows it, e.g.
  `body: Body | None` with `None` marked as usual. `li: {}` is then a value (`<li></li>`), `li:
  { body: "x" }` narrows the field and the usual value drops, and a struct as a type (to check
  against, to narrow, for Rust) keeps reading 1, so `:` stays "saying more" and Rust's inputs
  are unchanged. How it is written (a prelude struct, a pattern, a mark) would be its own
  question; question 64's usual values (copied with `..`) do not cover it, because a field
  written beside `..` must be in the same braces, and `li: { body: "x" }` narrows a `li` that
  already holds `body: None`, which leaves nothing.

**Recommendation: (A) now, and (C) if the walk in `html.graph` is not wanted.** Reading 1 is
what makes `:` one operation (narrowing that can only say more), what lets the compiler and the
running program agree (static = dynamic), and what decides Rust's inputs without a rule about
who reads a definition. Reading 2 trades all three for not writing a default, and its effect
(answers that change when more is given) would reach every `match` on every field nothing
narrows, not only the fields that want it. (C) gives the `li: {}` behaviour exactly where it is
asked for.

**Decided (designer, 2026-11-28): the set itself.** "There is no such thing as 'not specified
yet'"; "yes we need to do it". Built on branch `ev2-q95` as (B), with the rule for inputs made
exact so that it is not a rule about who uses a definition:

- **A field nobody narrows is its set.** A `match` takes the first arm whose pattern holds the
  whole value, and `x is P` is `true` when all of `x` is in `P` (`none_given.out` is `""`; `(T:
  { was: _, x: 3, w: x is was }).w` is `true`). *Amended the same day (question 123): a set
  flows through the arms in order, each arm taking the part of what is left that its pattern
  holds, and the `match` is the union of what they give; `none_given.out` is `Str | ""`,
  `clamp.value` is `Int8`.* A name read as a pattern is the set it holds
  (`old is was`). A computation over a set is the set of what it gives; a field written from
  another is the same set (`b: a`, so `a - b` is 0), and both are kept as what is left.
- **Inputs are the fields a host narrows**: Rust, for what a struct it runs reads that the
  program leaves a set (its fields, and the names and struct fields of the file it reads, as
  before); the event runtime, for a list of events nobody narrows. What the compiler makes
  for Rust is the struct narrowed by those values, worked out once for every value: a test
  over an input is made as the program runs, as before, and generated Rust is unchanged. Read
  in the program itself (another statement, the REPL), the same field is its set.
- **Questions about a value's narrowings read each field nobody narrows as one member to
  choose**: whether a struct has a value (some narrowing of its sets leaves one: "a struct
  with an empty field is empty" asks it, so `cmp: { left: _, right: _, value: match … { …, _ =>
  never } }` still has a value), whether a struct is in a struct set (`2.mul is Operator`),
  and what is left of a struct for Rust (`:left`, which shows the run-time `match`).

The consequences listed above, as first built (question 123 replaced the first two): `sign.word`
read in the program was `"negative"`, while Rust's `sign` kept the three-way test; a `match`
that covers every member but holds the whole set in no arm had no value read on the set
(`E-MATCH` where it is read, not where it is defined); a struct that combines with itself on a set (`fib.value` with `n` nobody narrows)
stops as on values not known (`again`), with the set its statements say. Narrowing a struct
recomputes its computed fields, so `given` is still a narrowing of `T`.

In the evaluator: `Ev::reads_input`, `Ev::as_pattern`, `Ev::choosing`, and the memo key of a
field worked out with a test that depends on the way it is read (`memo_key`,
`depends_on_reading`); `book/src/compile-and-run-time/what-arrives-while-the-program-runs.md`
states the rule.

---

## 96. A bare `id` written inside a definition but not on it: one per place, or one per value? (raised 2026-11-27 while building identity)

**What it is.** The events design (`DESIGN_EVENTS.md`, section 3) says an id is "unique to
where it is written: the path to it from a statement, through fields and keys". It gives
three cases, all built:

```graph
OnClick:    { id, x: Int32 };     // on a definition: one id, shared by every OnClick
front_door: Door: { id };         // on a value: its own
Todos:      { adds: [Str; _], rows: [Row: { id: id[n], text: adds[n] } for n in 0..adds.len] };
shopping:   Todos: { id };        // shopping → rows → 0 …
chores:     Todos: { id };        // chores → rows → 0 …, different rows
```

It does not say what a bare `id` (no key) written *inside* a definition, below its top, is:

```graph
Pair: { w: Int32, left: Door: { id }, right: Door: { id } };
p:    Pair: { w: 1 };
q:    Pair: { w: 2 };
same: p.left.id == q.left.id;   // ?
```

**As built.** A bare `id` is one per place it is written, wherever that is: `p.left.id ==
q.left.id` is `true`, as `clicked.id == OnClick.id` is. The doors are a kind written inside
`Pair`. To give every pair doors of its own, write a key: `left: Door: { id: id["left"] }`.
An `id[k]` is one per key and per value it is made in (the struct whose braces hold the
`for`, or the braces it is written in when there is no `for`), so `p.left.id` is `p → left →
"left"` and differs from `q`'s. A value read by name alone (`r: Pair;`) is the same value as
`Pair`, so it is at `Pair`'s place and shares its ids, as two equal values are one value
(`DESIGN_EVENTS.md`, Weakness 1).

**Options.**

- **(a) As built: a bare `id` is one per place written; `id[k]` is one per key and value.**
  One rule for bare `id` everywhere (the kind rule), and `id[k]` is how a definition gives each
  value things of its own. Cost: writing `{ id }` on a nested field of a definition, meaning
  "each pair's left door", silently makes one door for all pairs; the `[k]` must be learnt.
- **(b) A bare `id` is per value below the top of a definition**: `p.left.id` differs from
  `q.left.id`, and only an `id` directly in a definition's own braces is a kind. Closer to "a
  path from a statement" read literally, but a kind written as a field of another
  definition (`Kinds: { click: { id } }`) would then be one per value, and the rule depends on
  how deep the `id` is written.
- **(c) Refuse a bare `id` below the top of a definition**, as inside a `for`: "give it a key,
  or write it on its own statement". No silent sharing; costs a key or a statement for nested
  kinds, which are rare.

**What other languages do.** React gives a component's children identity by their place in
the parent each time it renders (b), and asks for a `key` only in lists; Elm's virtual DOM
the same. Erlang and actor systems make an identity only where a process is spawned, which
is (a) with spawning as the one place.

**Recommendation: (a), with (c)'s warning as a lint later.** It is one rule, it matches the
design's "on a definition: a kind", and `id[k]` already gives per-value things wherever they
are wanted. If nested things turn out common in the event examples, (c) turns the silent
case into a build error with a fix.

---

## 97. A struct pattern's field whose own pattern names nothing: is the field named? (built 2026-11-27 with the answer below; yours to confirm)

**What it is.** The events design (`DESIGN_EVENTS.md`) writes a `Machine`'s step as one
statement inside braces whose left is a struct pattern:

```graph
Thermo: Machine: {
    { target: Int32, temperature: Int32 }: match event {
        Init         => { target: 20, temperature: 20 },
        t: SetTarget => { ..before, target: t.value },
    },
};
```

It means "`target` and `temperature` are fields of `Thermo`, each an `Int32`, taken from the
`match`". The book's table said `{ x: p }` names *what `p` names*, and its statement-left rule
said *every* name on the left is a statement about the scope's own names. Read so, the left above
names `Int32` (twice), not `target`: before this change `T: { { a: Int32 }: … }` made a field
called `Int32`, and `{ x: Int32 }: point;` at the top of a file defined a file-level `Int32`
equal to 3, hiding the library's.

**What other languages do.** JavaScript and TypeScript destructuring: `{ x }` binds `x`, `{ x:
left }` renames, and a type is written apart (`const { a }: { a: number } = …`). Rust:
`Point { x, .. }` binds `x`, `Point { x: 0, .. }` tests, `Point { x: a, .. }` renames; types are
never patterns. Python's `match`: `Point(x=0)` tests, `Point(x=a)` binds `a`. None has a pattern
that both tests a set and binds the field, since none has sets as patterns.

**Options.**
- (a) Keep the table: `{ target: Int32 }` names nothing; the design would write `{ target:
  target: Int32 }`. Consistent, but noisy, and it is the design's main idiom.
- (b) **A field whose pattern names nothing is named as the field**, as `{ y }` is (`{ y }` is
  the case where nothing is said). `{ x: Int32 }`, `{ x: > 0 }`, `{ x: _ }` name `x`;
  `{ x: left }` with `left` new still names `left`. Whether `Int32` "names something" is the one
  rule of patterns: a name something in scope says something about is read.
- (c) The field is always named, besides what its pattern names: `{ x: left }` names `x` and
  `left`. Breaks the book's `{ x: left, y: up }: point;` at the top of a file (it would define
  `x` and `y` there too).

**Built: (b)**, with two details that make it one rule:

1. *On the left of a statement*, a name inside the pattern that something **outside** the
   scope says something about (the library's `Int32`, a name of the file seen from braces) and
   that no statement of the scope writes on its own is **read** (a test), as in an arm.
   `[Str, n]: ["a", 2];` now asks that the first member be a text and leaves `Str` the
   library's (it used to define a file-level `Str`). A name the scope writes itself is still
   narrowed (`limit: 10; [limit, x]: pair;`, as the book says).
2. *In an arm, between `for` and `in`, and after `is`*, the field is named only where its
   name is **new**: with an `x` in scope, `match p { { x: Int32 } => x }` reads that `x`. (The
   alternative, naming it anyway and so shadowing the outer `x`, would make `{ kind: "add" }`
   in an arm silently hide a field `kind` of the braces around.) On the left of a statement the
   field is always the scope's own.

Built in `crates/graph-compiler/src/book/matching.rs` (`resolve_left`, used where a literal's
statements and a file's statements are read; `arm_field_named` in `walk`). Tests:
`crates/graph-compiler/tests/sections/s04_events_core.rs`. Book: [Taking
apart](book/src/data/taking-apart.md). Not done: the REPL's and the editor's lists of the names
a statement makes still read the left as written (`Int32` among them for `{ x: Int32 }: p;`).

---

## 98. The page's commands: choices made while building them (raised 2026-11-27; built as recommended, for the designer to confirm)

**What it is.** DESIGN_EVENTS.md decides that the page is changed by commands (`Insert`,
`Remove`, `Move`, `SetText`, `SetAttribute`, and for an element that leaves `FadeOut`,
`AddClass`, `RemoveAfter`), that each part of a view asks for its own, that `Diff` over `Html`
is their meaning, and that an element's `on_removed` says how it leaves. Building them
(`html.graph`, "changing the page in place"; book page `page/changing-the-page-in-place.md`)
needed answers the design does not give. Each was built as recommended below; none is hard
to change.

**A. How `at` is written.** The design says a command names its element "by its key among
its neighbours, else its id, else its place".
- Options: (1) a path from the place the page is shown in, each step `{ key: k }` or
  `{ place: n }` (an `id` is a key); (2) a path of places only, as `graph_html::patch` had;
  (3) a key that names an element in the whole page.
- Other languages: React and Vue keep keys per parent (option 1's meaning); morphdom and
  idiomorph find elements by `id` in the whole page (3).
- Consequences: (2) cannot say "the row keyed 3" and breaks when a leaving row still holds a
  place; (3) needs keys unique in the whole page, which the book does not ask.
- **Recommendation, built: (1)**, `Path: [{ key: _ } | { place: Nat }; _]`.

**B. How a browser finds a key.** `key` is not written out (book, HTML as values), so a
browser cannot find `{ key: 3 }` in the page as `html` writes it.
- Options: (1) the host writes what it sends a browser with keys, `data-key="3"`
  (`graph_html::patch::ForBrowser`), and only there; (2) write every key into `html`;
  (3) the host turns each key into a place before sending.
- Consequences: (2) changes the `html` of every keyed element, which many programs and tests
  read; (3) needs the host to keep a copy of the browser's page, leaving elements included.
- **Recommendation, built: (1).** `graph_html::patch::parse` reads `data-key` back as the key.

**C. `Move`'s field.** `to` is where an event goes (DESIGN_EVENTS.md), so a `Move` cannot say
`to: 2`. **Built:** `Move: { at, place }`, the place it takes among its neighbours.

**D. The name of `html.graph`'s own `Event: { name, value }`** (what an element sends back),
which the design's `Event` replaces. **Built:** `Interaction: { name: Str, value: Str }`
(nothing read it). (The Rust runtime that read events by address, `graph_html::app`, is gone: `graph_html::run` reads a browser's event by the element's path, OPEN_QUESTIONS 100.)

**E. Which removals read `on_removed`.** The design names it for a keyed list's removed rows.
- Options: (1) every element that leaves, in `Diff` and in a keyed list; (2) keyed rows only.
- Other languages: Svelte's `out:` transitions and Vue's `<Transition>` run whenever an
  element leaves, keyed or not.
- **Recommendation, built: (1)**, so `Diff` and the parts give the same commands for a keyed
  list. An element put in again because the finished HTML inside it changed is not leaving,
  and is taken out with `Remove`. Rust's `graph_html::patch::diff` does not read hooks.

**F. A hook that never takes the element out** (`on_removed: AddClass: { name: "x" }`). It
is a `Command`, so it builds; the element then stays, and the page is no longer its view.
- Options: (1) allow it, as a program may want an element kept (greyed out) until the next
  page; (2) require a hook to end with `Remove`, `FadeOut` or `RemoveAfter`.
- **Recommendation, built: (1)**; (2) is a condition on `Hook` if wanted.

**G. What a part asks for the first time** (`old` is `None`). **Built:** nothing: the page's
first `Insert` (`Diff` from `[]`) puts every part in. The `Watch` that sends that first
`Insert` is for the runtime to place (it cannot be a watch on the whole `view`, which would
send a whole-page `Diff` on every change).

**H. `ListChanges.moved`.** "Those still there whose position changed" could be every member
whose index moved (removing the first row moves all the others), or the fewest moves (the
members off a longest increasing run, as Vue 3 and Inferno do), or what a walk from the
front moves (`graph_html::patch` before, React's simple case).
- **Built: the walk from the front**: where the kept members of `old` and `new` first differ,
  `new`'s member is moved there. One move for "the last first", n - 1 for a reversal. The
  fewest moves can replace it later without changing any command's meaning.

**I. A keyed list's rows.** The design watches "its keys". To put a new row in, its view is
needed too, so `keyed_changes` takes the two `OrderedMap`s (`old`, `new`), and the rows are
shown with their keys by `keyed_rows` (`ul: { body: keyed_rows: { rows } }`, so the page
can find the list: question 99, 5c), so the page and the commands name each row the same way. Case 8 of the design writes
`[r for r: { removed: false } in rows.values]`, which loses the keys; written with
`keyed_rows` over the rows kept, it keeps them.

## 99. Events: points found while building the runtime (raised 2026-11-27; built with the answers below, yours to confirm)

*Superseded in the evaluator on 2026-11-27 by the design as rewritten (inputs, topics, `On`,
`Series`): `Receiver`, `Sender`, `Machine`, `Handling` and the channels below are gone; what
building the new design decided is question 102. Kept for the generator and the hosts, which
still run these pieces.*

**What it is.** Building `DESIGN_EVENTS.md` in the evaluator (`book/events.rs`, the library's
`events.graph`) needed answers the design does not give, or gives in a way the language as
built does not read. Each was answered as below so the twelve cases run; each is a choice the
designer may change.

**1. An id is an address.** Case 9 replies `Reply: { to: r.conn }`, where `conn: Id`. With
`Address: Entity | Topic` that `to` is neither, and `Sender`'s `events_out` refuses it. Built:
`Address: Entity | Topic | Id`, and `Receiver` hears an event whose `to` is its own id written
bare. The host's replies use the same: an answer to `from` is `to: <that id>`.
*Other options:* make the host wrap ids in `{ id }` (an `Entity` with nothing else), and write
case 9 as `to: { id: r.conn }`. *Recommendation:* keep it; "an id is an address" is one more
line in the library and no rule.

**2. `Sender` says nothing of `events_in`.** The design writes `Sender: { events_in: [Event;
_], events_out: … }` and `Panel: Receiver: Sender: { … }`. Since `:` is directional (question
49), `Sender`'s `[Event; _]` comes after `Receiver`'s worked-out list and is wider, which is
refused (`E-NARROW`). Built: `Sender: { events_out: [Event; _] }`. *Other option:* write
`Sender: Receiver:`, which reads backwards. *Recommendation:* keep it.

**3. `on` is a list of kinds.** A `Machine`'s `on: Push | Lock | Unlock` is, as the language is
built (question 95, reading 1), one member of that set not known yet, so `e: on` cannot test
an event against it. Built: `on: [Push, Lock, Unlock]`, and `steps` keeps `e: (in on)`.
Under reading 2 of question 95 the design's spelling would work as written. *Recommendation:*
settle question 95 first; until then the list.

**4. A machine that sends answers its steps, not every event it hears** (changed
2026-11-27). Case 10's `TimedDoor` sends on `[before.state, state]`; a `Tick` it hears is not
a step, so `before` and `state` are still those of the last `Push`, and the timer would be
asked for again on each tick. First built with case 10 testing that the newest event is a
step (`match [events_in[-1] is (in on), before.state, state]`). *Built now:* a sender answers
the events it handles, its field `handled`, worked out in the library (`Handling`, beside
`Hearing`): a `Machine`'s `steps` (`Init`, then each event that fits `on`), else every event
it receives (`events_in`). The runtime sends `events_out` each time `handled` gains a member,
so case 10 is written as the design writes it. `Init` is a step too: a machine that sends
answers it where it begins (at `Start` for a statement), since a sender first met answers its
newest member when that is the event being handled or one no one sent. *Other options:* (a) a
field `stepped: events_in[-1] is (in on)` the program tests; (b) a rule in the runtime about
machines (`steps` read instead of `events_in` because the thing is a `Machine`), which is the
special case the library's `Handling` replaces. The design's sentence "a sender sends each
time its `events_in` gains an event" becomes "each time it handles one".

**5. A watch sends to a thing, so the thing needs an id.** "Sends `on_change` to the thing
that declared this watch" has to be an address, and an address is an id: the nearest value
around the watch with an id of its own. Case 11's `page: Page: { view: … }` has none, so its
watch has nowhere to send (`E-EVENTS`, "give it `{ id }`"); case 12's `door_log` sends to
`log`, which has no id (case 3 says nothing can address it). Built: the error, and the cases
written with an id (`page: BrowserPage: { id, … }`) or a channel (`door_log` sends to `"doors"`).
*Recommendation:* keep it; a page is a thing.

**5b. How the page finds its parts.** The design's `Page` is `BrowserPage` in `html.graph`:
many programs have a `page` whose Rust type is `Page`, and a definition named `Page` in a file
they include would take that name (the generator then names theirs `page`). The design gives each changing part of a view its own
`Watch`, with "the compiler tells `html.graph` where the parts that can change are". Built
without the compiler's help: `BrowserPage` lists every text and attribute of its `view`
(`parts_of`, `node_parts`, `inside_parts` in `html.graph`), each a `Watch` that asks for
`text_changes` or `attribute_change`; an element whose inside is one text or none is watched
as that text, so a text that comes and goes is `Insert`ed or `Remove`d. The whole page goes
out on `Start` (and `Connected`, sent to the channel `"connected"`), as `(Diff: { from: [],
to: view }).changes`. Watching every part costs a look at each per event; the compiler's
list would keep only those that can change. A thing shown in a `body` is a `Component` (shown
as its `view`), as `html.graph` already had it: the design's case 11 writes plain things there.

**5c. A keyed list on the page** (built 2026-11-27). A keyed list is written as a member of a
`body`, `ul: { body: keyed_rows: { rows } }` (it was `(keyed_rows: { rows }).shown`, which
leaves only the rows, and the page could not tell they were one list). `keyed_rows` is an
`Html` with a kind id of its own; in a `body` it is its rows (`nodes_of`), and `BrowserPage`
finds it (`members_of`, `members_parts`) and puts one `Watch` on it, whose value is its rows
as shown, each `[key, row]` (`pairs`), and which asks `keyed_changes { at, before, old, new }`
(`before`: how many nodes come before the rows in their element). So a todo added is one
`Insert` by place, of the row with its key, and a row deleted leaves by its `on_removed`. The
parts inside each row are watched by its key (`keyed_parts`'s `rows`, a struct with one field
per key), so a row put in or taken out moves no other row's watches. *Choices:* (1) the
watched value is the rows as shown, not the `OrderedMap` of things itself: the commands need
only what each row shows (a gone row's `on_removed`, a new row's HTML), and the things
(receivers with their whole history) would be copied into the log on each change; (2) a key
used again after its row left meets the memory its old row's watches left (the runtime
forgets nothing): its parts would ask for commands against the old row, after the list's
`Insert` put the new row in. Keys made from a count (`id[n]`) are never used again.
*Recommendation:* keep both; (2) wants the runtime to forget a watch that is not reached,
which is a rule to decide with "the history doesn't grow".

**6. What is live: a definition is not.** "The places listeners can sit are the live values,
reached from the statements." Read literally, a definition whose fields are all known
(`Counter: Receiver: { count: events_in.len }`) is a value reached from a statement, and a
kind that listens to a channel would hear it as a phantom thing. Built: a statement another
statement narrows (`counter: Counter: { id }` narrows `Counter`; `(Door: { … })` narrows
`Door`) is a definition and is not walked. *Other option:* only values with an id of their
own are live (but `log` and `room` have none). *Recommendation:* keep it.

**7. Where Rust's events go.** An event goes out (is returned by `handle`) when its `to` is an
id no live receiver has: `files`, `clock`, `browser`, `pager`, a client. An event to a channel
nobody hears is dropped (the design's "Events nobody takes" is still open; the proposal there,
`Unhandled`, is not built).

**8. What a step sees, for a machine that reads other things.** The evaluator compiles the
program again for each event, with the log up to that event, so a step's newest arm sees every
other thing as the design says. But `before` is `states[-2]`, the definition worked out again
over a shorter history *with every other thing as it is now*: a machine whose step reads
another thing (`settings.target`) sees, in its earlier states, today's target. The design says
so too ("needs the program as it was at an event"); the runtime would have to keep each
machine's earlier states itself. Not built; machines that read only their own events (every
case) are exact. *Recommendation:* the "program at an event" of the design's last section,
when the program can be read as a value.

**9. A statement `{ id }` with no other field: a kind of event, or a thing outside?** (raised
2026-11-27 while the generator learnt to write the `App`) Case 9 writes `client: { id }`, and
the targets read it as a thing outside (`Id::Client`, no `In::Client`); case 10 writes
`Tick: { id }`, a kind (`In::Tick`). The two are written alike: only the spelling (a capital)
tells them apart, and no rule of the core may read spelling. The runtime does not need to
know (an id is an address, and any struct with an id is an event). The generator needs to,
for `In` and `Id`. *Built (2026-11-27, ev-rustapp-2), the recommendation (a):* a thing
outside is written as an `Entity` always (`client: Entity: { id }`, `pager: Entity: { id }`),
and is a variant of `Id`, no kind; a statement with an id of its own that is no thing and no
`Entity` is a kind (`In::Tick`), and kinds are not in `Id`. Case 9, its test and its target
write `client: Entity: { id }`. (First built the other way: every such statement was both a
kind and an `Id` variant.) *Other option:* (b) a kind is a statement some pattern or `:` reads
as a set (but `Typed: { id, text: Str }` in case 6 is read by nothing, and Rust still hands it
in).

## 100. Hosts on events: choices made while moving the web REPL, the demo and `cargo graph run` (raised 2026-11-27; built as below, for the designer to confirm)

**What it is.** DESIGN_EVENTS.md says what a program sends and receives, and that "the
browser sends the click in as an ordinary event" (section 4's table: `onclick` is "an
attribute in the HTML"). Running real pages (`graph_html::run`, the web REPL's cells, the
htmx demo) needed answers it does not give. Each was built as recommended; none is hard to
change.

**A. What the HTML says of a handler.** The event a handler holds cannot be written into the
HTML (an id has no text), and the browser must know which elements listen.
- Options: (1) write the handler's name alone, `<button onclick>` (an empty handler in a
  browser), for any field holding an event; (2) a host-only attribute (`data-graph-on="click"`)
  written by the Rust side when it writes HTML for a browser; (3) report every click and let
  the host find a handler.
- Consequences: (2) is outside `html.graph`, so a handler that appears later is not seen by
  the browser (no `SetAttribute` for it); (3) posts every click and keystroke.
- **Built: (1).** `attributes_of` writes a field holding an event (`_: Event`) as `true`;
  the attribute watches see a handler come and go like any attribute. The rule is about the
  value (an event), not the field's name.

**B. How the browser names the element.** Built: the element's path from the place the
page is shown in, as a command's `at` names one (its key, else its place among the nodes that
count); the host finds it in the page as it is now. A path that no longer leads to an
element with that handler hands nothing in (an error to the browser, not an event).

**C. Where a click goes.** The design: "one without a `to` goes to the nearest `Entity`
around the element". Built: the nearest value around the element, walking from the page
through `body`s and components' `view`s, that has an `id` which is an id (not an HTML `id`
text), else the page itself. The event is handed in as text the program reads:
`(page.view.body[1].view.onclick): { to: page.view.body[1] }`.

**D. What the browser's value becomes.** Built: an event with a field `value` that nothing
gave is given the element's value as `value` (the text typed, the first box of a form, the
key pressed), as the DOM names it (`event.target.value`). Case 6 of the design reads
`events_in[-1].text`; written for this host it reads `value`. *Other option:* an
`Interaction: { name, value }` event of `html.graph`'s own, sent to the thing, which its own
code turns into its events (more to write for every form).

**E. A browser that connects later.** The design sends the whole page on `Connected`. A host
cannot make an id to put in `conn` (no text writes one), and `BrowserPage` answers to
`browser`, so a host serving many browsers cannot tell which one it is for. Built: a host
asks for the page as it is (`Running::page_html`, the view read as a value) and sends that to
the new browser; the demo hands in its own `Watching: { to: "watching", now: n }`.
*Recommendation:* give `Connected` to the host to send only when it can make ids (generated
Rust can).

**F. A thing narrowed keeps its ids?** `view: Shown` in `BrowserPage` made the list shown as
the whole page a new value, whose rows' ids were `page → view → rows → 1`, so a click on a
row went to a row nobody else sees. Built: `view: _` with `(view is Shown): true`. *Open:*
should narrowing a value that is a thing keep its place (and so its ids), as a copy does
(`..m`)? A definition narrowed (`counter: Counter: { id }`) must not.

**G. A name of the library in a pattern.** With `include "html.graph"`, `[a for a: Add in
events_in]` matches nothing: `a` is the link element, and a name in scope in a pattern is
that value (so `BrowserPage`'s arm `a: AttributeChanged` never matched; renamed). Every
one-letter element (`a`, `b`, `i`, `p`, `q`, `s`, `u`) is such a trap. *Options:* (1) keep
it (a pattern name that is in scope tests for that value), and warn when a binding-looking
name hides nothing but a library value; (2) make `name: Set` in a pattern always bind.
*Recommendation:* (1) with the warning.

The same trap, inside braces: a name that is a field of the braces it is written in reads
that field. Met three times while moving the hosts: `Toggle: { todo: todo.id }` (the event's
own `todo`, not the row's: renamed `which`), `{ ..before, order: f(before.order) }` in a
`Machine`'s step (the copy brings `before`'s own `before` in, so `before.order` is two events
back; the design's `{ ..before, total: before.total + p.amount }` reads so too), and
`(plain_nodes: { of: nodes })` inside a struct whose field is `nodes`. Each gave a value that
never ends or a `for` over no list, far from the place written. *Recommendation:* a warning
when a field's statement reads a name that the braces around it make (`x: … x …` with an
outer `x` in scope), and for `..before` in particular, since a `Machine` step is where it is
written most. *Built (2026-11-27):* `..before` by question 101 (the name after `..` keeps its
outer meaning); `W-READS-ITSELF` for `x: … x …` with an `x` outside the braces;
`W-COPY-HIDES` for a name read beside `..x` that is a copied field while a name of that
spelling is outside the braces (and is not the same field). An error met in the library or
an included file is now told at the program's innermost place that led there, with "met at
line N of …" as a step of why (it was told at the other file's line, as if the program's).

**H. When the page is started again.** The web REPL keeps the events handed in, and after
each edit starts the page afresh and hands them in again (8 s at most, the rest left out and
counted), since the runtime works the whole program out per event. Built so; the generated
`App` would keep its state instead.

**J. What is a thing of an included file.** "A statement another statement narrows is a
definition" (99, 6) leaves a definition an included file offers and the program does not use
(`html.graph`'s `BrowserPage` in a program with no page) as a live thing with no value, and
starting the program fails. Built: a statement of an included file that writes no `id` is a
definition. *Other option:* a value with a field not known is no thing (needs the value).

**I. Found, not answered here.** (1) `match events_in[-1] { r: ReadCompleted => …, f:
ReadFailed => …, o: Open => … }` warns `W-ARM-NEVER` (the first kind's arm is said to fit
every value the others would; case 7 of the design), though each arm is taken at run time:
the arms' kinds differ only in the id of their kind. *Fixed (2026-11-27):* taking the first
kind's pattern off the value gave it back seen as a struct with only the fields of `{ id, to
}`, and such a struct was said not to be in a kind with more fields. A struct set is open
(question 49): a value not known, seen through its set, may have fields the set does not
name, and is now compared as the value not known it is (a test as the program runs).
(2) A page whose view shows a text of a thousand characters or more takes the evaluator past
its budget (`E-TOO-BIG`): the prelude's `esc` (four `replace`s) costs more than the rest of
the page on a text of two thousand (`(esc: { text: long }).html` alone is past the budget); a
text of two hundred is fine. TodoMVC's styles are given as finished HTML for that reason.
(4) A handler that names a thing in its `to` (`onclick: Up: { to: board, which: n }` in a row
of the board) makes every row's view hold the board, and working the page out compares it
again and again (past the budget for three rows); the demo sends such events to a channel
the board listens to (`to: "order"`). (3) `cargo graph lint` of a program on
events works its things out over a log not known (`events`), which for the demo's board (a
`Machine` whose order a list of things is made from) is past the budget; the program runs.


## 101. In `{ ..before, x: … before … }`, which `before` is read? (raised 2026-11-27 while writing the event examples; decided 2026-11-27: (b), built)

**What it is.** A `Machine`'s step is most often "as before, with one field changed":
`{ ..before, x: … }`. When the new field is worked out from the value before, the design
writes (`DESIGN_EVENTS.md`, section 5):

```graph
Paid: { id, amount: Int };
Till: Machine: {
    on: [Paid],
    { total: Int, count: Int }: match event {
        Init    => { total: 0, count: 0 },
        p: Paid => { ..before, total: before.total + p.amount },
    },
};
```

As built this does not work. Inside braces, the fields of the braces are names, and the
fields `..before` copies are fields of these braces. A `Machine`'s value has a field
`before`, so `before` inside `{ ..before, … }` is the *copy's* `before`: the value two events
back, and `None` on the second step (`+` on `None`, `E-NO-FIELD`). The same holds for any
copy of a value that has a field of the name it was copied from (`{ ..node, next: node.next
}` where a node has a field `node`).

**What other languages do.** In every language with a copy-and-change form, the value
copied is read where the copy is written, and the copied fields are not names: JavaScript
`{ ...before, total: before.total + 1 }`, Rust `Till { total: before.total + 1, ..before }`,
OCaml `{ before with total = before.total + 1 }`, Elm `{ before | total = before.total + 1
}`. In Nix, `with before; …` brings the fields in as names, but a name bound outside always
wins over them.

**Options.**
- **(a) Keep it**, and write `^before` (the name one scope out) for the value copied:
  `{ ..before, total: ^before.total + p.amount }`. One rule for every name in braces. Cost:
  the design's main idiom reads right and means something else; `^` must be learnt for it.
  A warning would catch it: a statement written beside `..x` that reads `x` while `x` is a
  copied field.
- **(b) The name after `..` means its outer value throughout its braces.** `{ ..before,
  total: before.total + 1 }` reads the value copied, as in every language above; a copied
  field of that same name is still a field of the result, read from outside
  (`copy.before`). Cost: one more sentence in the scope rule, about the copied name only.
- **(c) Copied fields are names only in the copied statements**, not in those written
  beside them. Breaks the book's `Room3: { ..Room, d: Int32, volume: area * d }`, whose
  `volume` reads the copied `area`.

**Decided (2026-11-27, by the coordinator under the designer's instruction to proceed): (b),
built.** The name written after `..` (for a path `..a.b`, its first name `a`) means what it
means outside the braces, everywhere in them; every other copied field is a name there as
before, so question 64's `{ ..defaults, label: f"{size}" }` still reads the copied `size`.
Choices made while building it:
- A field the braces *write* of that spelling is a name there, as any written field is
  (`{ ..x, x: 7, z: x + 1 }`: `z` is 8). The rule is about the copied field only.
- `..^x` copies the `x` one scope further out; inside, `x` is the nearest `x` outside the
  braces (the rule removes the copied field from the braces' names; it does not repeat `^`).
- Copied statements are untouched: in them the copied struct's field names mean the new
  struct's fields, as before (a `Machine`'s own `before: { ..m, … }` still works).
- The library's `Machine` keeps `^steps` in `{ ..m, steps: ^steps[0..^steps.len - 1] }`:
  `steps` there is the field those braces write, which the rule does not change.

Book: Copying ("Names inside the copy's braces"), Where a name is looked for, Machines (the
`^before` paragraph replaced by the fold written plainly); the limits entry is gone. The event
generator (`graph-codegen`'s `app.rs`) follows the same rule. Tests: `s03_narrowing`
(`a_copied_field_is_a_name_in_the_braces`, `the_name_after_dots_keeps_its_outer_meaning`),
`events.rs` (`a_fold_copies_the_value_before_and_reads_it_by_name`).

---

## 102. Numbers, stage 1: choices made while building the tower (raised 2026-11-27; built as below, for the designer to confirm)

**What it is.** NUMBERS_PROPOSAL.md's stage 1 (question 53, decided) was built: `Number` is
the one leaf, the sets of numbers are prelude patterns, and `F64`/`F32` are prelude structs
whose operators are IEEE 754's, written in the prelude. Building it needed a few choices the
proposal's sketches did not make. Each is small; each is listed with what was chosen.

1. **`to:`, not `in:`.** The proposal writes `(nearest: { of: x, in: binary64 })`. `in` is a
   word of the language (`in xs`), so a field cannot be named `in`. Built: `to:`
   (`(nearest: { number: x, to: binary64 }).value`, `(ieee_add: { a, b, to })`). Other
   languages: Python's `round(x, ndigits)`, Rust's `x as f32` name the target, not a set.
   Alternative: `format:` (but `format` is a library struct). Recommendation: keep `to:`.
2. **`Float64` is written out, not read from a field.** The proposal writes `Float64:
   binary64.numbers;` with `numbers` a field of `BinaryFloats`. A field written with a set,
   and narrowed by nothing, is *one member not known yet* (question 95, reading 1), so
   `binary64.numbers` would be one unknown number, not the set. Built: `BinaryFloats` keeps
   the three parameters and `top`, `most`, `shown`; `Float64` is written directly as
   `Dyadic: .binary is { significand: > -binary64.most: < binary64.most, exponent: >=
   binary64.lowest }: > -binary64.top: < binary64.top;`, and `Float32`, `Float16`,
   `BFloat16` likewise. `Places` likewise holds only `places` and `scale`; `Cents` is
   written `Rational: * 100 % 1 == 0`. If question 95 is decided for reading 2, the
   proposal's form works as written.
3. **`round`** is `(round: { number: x, to: Places: { places: 2 }, ties: TiesToEven }).value` (the
   proposal writes `to: Cents`, a set, which a field cannot hold, point 2), with the ids
   `TiesToEven` and `TiesAwayFromZero`. A number's own `round` field (half away from zero) is
   unchanged.
4. **How the evaluator keeps an `F64`.** As `F64`'s store line says (`export F64 = f64;`),
   the evaluator keeps a known `F64` as an `f64` and one that arrives as a term of Rust's
   `f64`: the name `F64` is that set, and a field of one is read from the struct the prelude
   writes, given what it holds. A known `F64`'s operators, `display`, `repr`, `abs`, `f32`,
   … are worked out as written (`ieee_add`, `nearest`, `float_display_text`); `F64: { holds: 0.5 }`
   is kept as the `f64` again. A float that arrives is answered by a run-time step, Rust's
   own `f64` operator, as `split` of a text that arrives is: `library_tests.rs`
   (`floats_agree_with_rust`, `f32_agrees_with_rust`, `numbers_to_floats_agree_with_rust`)
   checks the written operators against Rust's on zeros, infinities, NaN, subnormals, ties
   and bit patterns. The written structs whose answer is such a step are the library's
   provided part, as `split` is (`ieee`, `ieee_eq`, `ieee_cmp`, `ieee_neg`,
   `float_display_text`, `float_repr_text`): worked out as written when what they are given is known, Rust's own when
   it arrives. Nothing about this depends on the name `F64`: it is the store line.
5. **`binary`, `decimal`, `f64` and `f32` of a number are written in the prelude**
   (`x.f64` is `(number_f64: { number: x }).value`, `x.binary` `(binary_of: { number: x }).value`):
   question 68's option (a) for these four fields only, as the operators already are
   (`number_operators`). Each field is a struct of its own, not one `number_fields` with
   four fields: a struct's data fields are all worked out where it is needed (book, "A
   struct with an empty field is empty"), so `binary` of a third, which has no value, would
   leave `f64` of a third empty too. A float's `abs`, `floor`, `ceil`, `round`, `f64` and
   `f32`, `display` and `repr` are the same (`float_abs`, …, `float_display`, `float_repr`),
   and its struct `F64` has only `id`, `holds` and its operators, for the same reason (and
   so that a float made by `+` is not written out as text unless it is shown: a struct's
   `display` is a data field like any other, worked out where the struct is needed). `abs`,
   `floor`, `ceil`, `round` stay the compiler's (question 68 is still open for them).
   `binary` finds the denominator by the continued fraction (Euclid), and the powers of two
   and five by squaring, so its cost grows with the logarithm of the exponent.
6. **What an `F64` that arrives holds** is kept as the float's own term, a member of what
   its struct says it holds. Tested as the program runs where the set is the four values
   that are not numbers and bounds on the number (`F64: { holds: (Float64: >= -273.15) |
   MinusZero }`, `match f.holds { NotANumber => …, x => … }`): NaN is the float not equal to
   itself, `MinusZero` the zero whose reciprocal is below 0; the number it holds compares
   exactly. Exact arithmetic on that number is refused ("not built"): its Rust form would be
   an exact fraction made from the `f64`. `F64: >= -273.15` says the same as the `holds` form
   more shortly (NaN compares with nothing), and is what the book's `Celsius` uses.
7. **A number of `Float64` that arrives from Rust** (`x: Float64` exported) has no Rust form
   yet; the proposal's row "an `f64` with a door test for finiteness, exact arithmetic" is
   left for later. Programs take `F64` for Rust's `f64`.
8. **`same` of two floats** compares what they hold: `NotANumber` is the same as itself, and
   `MinusZero` is not the same as `0` (sameness, not `==`).
9. **Pay for what you use.** graph-std's `num-rational` is behind the features `rational`
   (`Ratio`) and `bigrational` (`BigRational`, `BigInt`), off by default; the `graph` crate
   passes them on. Generated code that names a `Ratio` also names
   `graph_std::RationalFeature` (or `BigRationalFeature`), so a crate without the feature is
   told which to switch on; the web REPL's runner switches on what its generated code names
   (`graph_codegen::std_features`).
10. **New names every program sees**: `Number` (the leaf), `F64`, `F32`, `Float16`,
    `BFloat16`, `Dyadic`, `Decimal`, `Cents`, `Places`, `BinaryFloats`, `binary64` …,
    `MinusZero`, `Infinity`, `MinusInfinity`, `TiesToEven`, `TiesAwayFromZero`, `power`, `nearest`,
    `round`, `f64`, `f32`, and the helpers (`ieee_*`, `float_*`, `floor_log*`, `valuation*`,
    `denominator*`, `binary_*`, `decimal_*`, `shortest*`). A program's own name of the same
    spelling hides the library's, as before.

**Not built (stage 2 and later):** algebraic numbers, quadratic fields, Gaussian rationals,
`sqrt`, π, e, `sin`, `C64`, `Interval`, `F64Interval`, `Decimal`'s Rust form
(`rust_decimal`), the `Places` Rust form (an integer of hundredths), `Float64` from Rust (7).

## 118. May the evaluator use Rust's `f64` for a known `F64`? (raised 2026-11-27 while building numbers stage 1; NUMBERS_PROPOSAL 4.5; decided 2026-11-28; the floats built; the whole numbers on branch `build-leftovers`)

**Built (branch `build-settings`).** The evaluator keeps a value of a library set as one of
Rust's floats where that set's `build.rust` names it (`F64.build.rust: "f64";`), the
setting that replaced `export F64 = f64;`; `floats_agree_with_rust` checks them. **Branch
`build-leftovers`:** two whole numbers that fit `i64` (every sized set's values) are added,
taken away, multiplied and divided with remainder in Rust's `i128`, which holds each answer
exactly; `sized_ints` checks that `Int8` … `UInt64`'s operators, narrowed to the set, give
what Rust's `checked_…` give (`None` past the set; `%` as `wrapping_rem`, whose `MIN % -1` is
the language's 0), and `Bool`'s against Rust's `bool`. A number-heavy program evaluates in
90 ms against 161 ms (IMPLEMENTATION_LOG).

**Decided (the designer):** "the evaluator can use rust types which perfectly match any of the primitives, like, f32, f64, i32, any of the primitives are fair game if they reflect the same set." Wider than option (b): any Rust primitive whose set and operations match the written definition exactly; agreement tests check them. Recorded in CLAUDE.md.


**What it is.** Since numbers stage 1, `F64` is a prelude struct and its operators are
written in the prelude as IEEE 754 says: `a + b` is the exact sum of what the two hold, put
to the nearest member of `Float64` (`nearest`, ties to even), and `display` is the shortest
decimal that reads back. The generated Rust uses Rust's own `f64` for these, which a test
checks agrees with what is written (`floats_agree_with_rust`, about 6 000 operations over
zeros, infinities, NaN, subnormals, ties and bit patterns). The evaluator may not: CLAUDE.md
says it must not answer a library field natively, even with the same answer, and that a slow
written definition is fixed by making the evaluator cheaper. So when the evaluator works out
a known `F64` (the REPL, a notebook, `cargo graph run` on events, a constant folded while
compiling) it runs `nearest` and checks the answer is in `Float64`, all written in the
language, with exact rationals underneath.

**What it costs.** Measured in release on this machine, after making the written path as
cheap as it was found to be (question 102, IMPLEMENTATION_LOG):

| | before stage 1 (native `f64`) | now (written) |
| --- | --- | --- |
| a new float (`x * 0.3f64`) | too little to measure (a line of such a program costs 0.04 ms, as a line of exact arithmetic does) | about 0.45 ms |
| showing one (`display`) | too little to measure | about 0.7 ms |
| `cargo graph run` of the sensor example (40 events) | 0.18 s | 0.49 s |
| the same of the filter (200 events) | 0.75 s | 1.36 s |

A float made costs about 40 small structs (a `floor_log`, a power of two, the float's
`binary` for the membership test, the operator's own structs), each about 4 µs of the
evaluator's general work. A notebook with a few hundred float operations is unaffected; a
simulation that steps a thousand floats a second in the REPL is not usable. Code generated
for Rust pays nothing: it is `f64` arithmetic.

**Examples.**

```
total: 0.1f64 + 0.2f64;          // the evaluator runs ieee_add, nearest, Float64's test
shown: f"{total}";                // and shortest, reads_as: "0.30000000000000004"
room: ExpFilter: { steps: kitchen, … }; // `cargo graph run`: three such per event
```

**What other languages do.** Interpreters and compilers for languages whose floats are IEEE
754 use the machine's float everywhere: Python, JavaScript, Lua, OCaml's toplevel, GHC's
GHCi. Proof assistants that define floats as a theory do what newlang does now and are slow
for it: Coq's `Flocq` computes floats by their definition, and Coq added native 64-bit
floats (`PrimFloat`, 2019) whose operations the kernel answers with the machine's, with a
proof that they agree with `Flocq`'s definition. Lean 4's `Float` is the machine's, opaque to
proofs. Isabelle code generation maps its `float` to the target's with a trusted table.

**Options.**

- **(a) Keep the rule.** The evaluator works every known float out as written, and is made
  cheaper over time (a dyadic representation with a binary exponent would make `nearest` a
  shift; a cheaper struct would help everything). Consequence: the meaning is in one place
  and the evaluator never answers one; float-heavy REPL and event work is slow, 2× to 3× the
  old time on the examples, and more than ten times the old time per line that makes a
  float.
- **(b) The tested equivalence lets the evaluator use Rust's `f64` too**, for exactly the
  written structs the generated Rust answers with Rust's own (`ieee`, `ieee_eq`, `ieee_cmp`,
  `ieee_neg`, `float_display_text`, `float_repr_text`: the provided part, as for a float that
  arrives), with the agreement tests in the full tier as the proof, as Coq's `PrimFloat`
  does. Consequence: back to about the old speed; the evaluator answers a library field
  natively, which CLAUDE.md now forbids, though only where a test shows it says what is
  written; a change to the written definition that the test does not catch would make the
  two differ silently, so the tests become part of the definition.
- **(c) (b) only behind a switch** (a program's tuning file, or the REPL's), with (a) the
  default. Consequence: correct by construction by default, fast on request; two paths to
  keep, and "the REPL gave a different answer with the switch on" is possible if (b)'s
  premise ever fails.

**Recommendation.** (b), restricted to the run-time steps listed and kept honest by the
agreement tests in the full tier: it is the same rule the generated Rust already follows,
the one CLAUDE.md allows for Rust ("may use the idiomatic Rust equivalent where it does
exactly what the written definition says; tests must check the two agree"), applied to the
evaluator for the one family of fields where the written definition is a specification of
hardware arithmetic. If the designer prefers (a), the next step is the dyadic
representation (NUMBERS_PROPOSAL 4.5), which cuts `nearest` and the membership test but
not the operator plumbing; it would roughly halve the cost of a float, not remove it.

## 110. The postlude's names: may a program see `main` and `postlude`? (raised 2026-11-27 with DESIGN_OPTIMIZER.md; built as recommended)

**What it is.** `graphlang.graph` is the prelude, the program (`include "main.graph" as
main;`) and the postlude, one library. Every library name is seen by the program, so a
program now sees `main` (itself, as a struct) and `postlude` (the passes).

```graph
total: main.total + 1;     // reads itself through `main`: a cycle, or a confusing value
postlude: 3;               // the program's own `postlude`: hides the library's, here only
```

**What other languages do.** Racket's `#lang` modules and Lean's elaborators see the
compiler's environment only through an explicit API; Rust's `build.rs` is a separate program
that cannot see the crate's items; GHC plugins see Core, never the reverse.

**Options.** (a) As built: the postlude is one struct, `postlude`, so it adds two names a
program can meet; a lint `W-READS-POSTLUDE` warns when a program reads `main` or `postlude`.
(b) A scope the program cannot reach: names after the include are the library's only. It
removes the lint but adds a second kind of scope, and "after" is an order the language does
not otherwise have. (c) Every pass a top-level name: one name per pass in every program's
way (syntax question K).

**Recommendation: (a).** Built: `main`, `postlude`; the lint is not built yet.

## 111. The default rule (`Sound`) is found by its name: say it on the include instead? (raised 2026-11-27; answered 2026-11-28: no single rule)

**Answered by the designer, 2026-11-28: there is no single module rule.** A rule is a
statement a struct makes about the structs it holds, at any depth: that they are already
refined to have those properties. `graphlang.graph` (the prelude, the program as
`main.graph`, the postlude) is a struct like any other, so its statements about what it
holds reach every value of the program; that is how inherent fields such as `reify` and
`reflect` (question 93) are added. Nothing is attached to an include and nothing is found by
name: `module_rule` and the "default module's rule" go, and `Sound` goes with question 93.

**What it is.** The evaluator gives every struct of the program the rule the prelude calls
`Sound` (`eval.rs`, `module_rule`, by the name). CLAUDE.md now says no rule of the core may
depend on how a name is spelt. With the program included in the root file, the rule can be
said where the program comes in.

```graph
Sound: { k: true for k in r"type" };
include "main.graph" as main: Sound;    // each struct written in main.graph is narrowed by Sound
```

**What other languages do.** Rust's crate attributes (`#![deny(...)]`) and Haskell's
`{-# LANGUAGE … #-}` are said at the top of the file they govern; Racket's `#lang` names the
language a file is read in.

**Options.** (a) Keep finding it by name (as today). (b) `include "file" as name: Rule;`, a
rule for every struct written in the file, read from the include. (c) A field of the library
naming the rule (`module_rule: Sound;`): one more name.

**Recommendation: (b)**: visible where the program is included, the same form for any file,
and the name `Sound` becomes an ordinary name.

## 112. How does an included library add a pass? (raised 2026-11-27)

**What it is.** `html.graph` knows how pages should be made (which parts can change, what to
watch); those choices belong in a pass that comes with the library, not in the root's
postlude.

```graph
// html.graph
passes: ^passes | { page_parts: … };   // question 47's widening, applied to the passes
```

**What other languages do.** GHC: a library ships `RULES` that fire in its users' code;
MLIR: a dialect registers its own patterns; Rust: procedural macros come with crates, but MIR
passes do not.

**Options.** (a) The postlude lists every pass, a page pass included; it does nothing for a
program without a page. (b) A library widens the postlude's passes (question 47's rule (b)).
(c) A library's own postlude, read beside the root's.

**Recommendation: (a) now, (b) once question 47 is decided**, with the checker of the passes'
output (DESIGN_OPTIMIZER.md section 3) guarding what a library's pass may say.

## 113. Refining a struct's `build` from another file (raised 2026-11-27 with question 79's memoize; decided (c) the same day; built)

**What it is.** The designer: "write your whole app, and then later, refine your types to
include these memoize as a profile driven optimizer would emit". Statements about one name
in one file combine, so in the app's own file `App.build.memoize: Memoize;` (the path form,
being built on branch `top-conditions`) or `App: { build: { memoize: Memoize } };` refines
`App`. From another file it does not: a statement about an included name makes a new name
that hides it there (book, "Where a name is looked for").

```graph
// tuning.graph, written by a profiler
include "app.graph";
App.build.memoize: Memoize;   // today: only checked, and refused while memoize is open
```

A path condition is not a statement about a name, so it makes no new `App` there either:
since `top-conditions` it narrows only a name its own file writes, and in `tuning.graph`
it is checked, failing with "the compiler cannot see that the condition … holds" and a
`because:` saying a file cannot add a piece to a definition it includes.

**What other languages do.** GCC/Clang `-fprofile-use` read a profile file beside the code;
Rust's PGO likewise; Halide writes a schedule apart from the algorithm; C# `[MethodImpl]`
attributes are in the code.

**Options.** (a) Tuning lines go in the app's own file. (b) Question 47's widening rule lets
a file add a piece to an included definition. (c) A tuning file is read as more statements
of `main.graph` (the root includes it with the program).

**Recommendation: (c)** for the profiler's file (it is the program's own tuning: no new
scope rule), and (b) if question 47 is decided that way.

**Decided 2026-11-27 (the designer): (c), "for now".** The root reads a tuning file as more
statements of `main.graph`, so its path conditions narrow the program's own definitions with
no new scope rule. **Built** (branch `tuning-file`): the root says `include ["main.graph",
"tuning.graph"] as main;` (`include [a, b]` reads any files as one file); a host says where
the program's `tuning.graph` is (`cargo graph --tuning <file>`, a notebook's tab of that
name, a file given by that name), and `graph!` lists its files itself. A tuning file that
narrows more than a setting (`postlude.properties`) is warned about, `W-TUNING-MEANING`.
IMPLEMENTATION_LOG, "A program's tuning file".

## 114. `Memoize` versus a memo table, and the name of `LRU`'s bound (raised 2026-11-27 with question 79's memoize; decided (a) 2026-11-28; built, the table on branch `build-leftovers`)

**Decided (a), the recommendation (designer, 2026-11-28).** Built on branch `build-settings`,
with the rename pass's names: `Memoized` (per value), `Recomputed`, `LRU: { capacity: Int: > 0
}` and `Memoization` (their union) in the postlude part. A struct Rust runs is one value, so
`postlude.keeping` reads `LRU` as unsaid and chooses. **The table (branch `build-leftovers`,
2026-11-30):** a definition that asks for its own answers as the program runs is a Rust `fn`
that calls itself, given its table (`postlude.answers`): `Memoized` a `HashMap` by its givens,
`LRU: { capacity }` graph-std's `Lru`, `Recomputed` none; left alone, none for a work that
asks once and the 65 536 most recently used for one that asks more. Target `answers.rs`; the
three agree with the evaluator (`optimizer.rs`). Choice taken while building: `Memoized` said
of such a definition is the unbounded table (option (c)'s `MemoTable`), so no fourth member
was added.

**What it is.** Two kinds of keeping: one value's fields kept once worked out (what the
generated `OnceCell`s do), and answers kept across many values of one definition keyed by
their givens (a memo table: `fib: { n, value: … }` asked for many `n`).

```graph
App: { …, build: { memoize: Memoize } };                    // each field of the one App, kept
fib: { n: Nat, value: …, build: { memoize: LRU: { capacity: 1000 } } };   // the last 1000 n
```

**What other languages do.** Python's `functools.lru_cache(maxsize=…)` and `cache`; Leptos
`create_memo` (one value); Java's Caffeine `maximumSize`. "Capacity" or "size" is the usual
word; "depth" reads as recursion depth.

**Options.** (a) `Memoize` is per value, `LRU: { capacity: Int: > 0 }` the bounded table.
(b) `Memoize` means both (per value and a table), `LRU` bounds the table. (c) Also an unbounded
table, `MemoTable`.

**Recommendation: (a)**, `capacity` and `Int: > 0` (no new `PositiveInt`). Built: `Memoize`
and `Recompute` for structs Rust runs; `LRU` needs a table the generator does not make yet.

## 115. A struct's `build` in walks, and a user's own field of that name (raised 2026-11-27 with question 79's memoize; `build` (first `optim`) is the designer's, the same day; decided (a) 2026-11-28; built)

**Decided (a), the recommendation (designer, 2026-11-28).** A `build` written in a struct's
braces is a field like any other (walks, `Closed` meet it); the Rust outputs leave it out
(built). Since branch `build-settings`, a setting said by a path (`App.build.memoize:
Memoized;`) is not a field at all: it is said about the name (question 117), so most programs
never meet `build` in a walk. **Built (branch `build-leftovers`):** `data` (so `==` by
fields) and `{:?}` leave out the postlude's `properties`; a `build` that is not a struct of
the postlude's `settings` (`{ visible: Bool, rust: Str, memoize: Memoization, parallel:
Parallelism }`), each in its set, is `E-SETTING`, naming the setting (and the nearest name
for one misspelt).

**What it is.** Every implementation setting is a field of one struct, a struct's `build`
(the designer: "maybe they're all in a 'optim' substruct so they're easier to sequester in
one place", then "yes build is good"). A struct that writes `build` has it as a field: `for k: v in s`, `data`, `repr`
and a closed struct (`Closed`) meet it. And a program may already have a field called `build`
meaning something else.

```graph
App: { n: Int32, double: n * 2, build: { memoize: Recompute } };
[k for k: _ in App]          // ["double", "n", "build"]
```

**What other languages do.** Annotations and attributes (Java, C#, Rust) live beside the
fields, never among them; Python decorators wrap the function, not its data.

**Options.** (a) A field like any other in the language; kept out of the Rust outputs
through the postlude's `properties` list (built), and out of `data` and `repr` by those
prelude definitions reading the same list (as they read `notation`); an `build` that is not
a struct of known settings is an error naming the field. (b) Out of walks too: a walk skips
it (a special case in `for`). (c) Said outside the braces (`build: { App: { … } }`): no
field at all, but not "refine your types".

**Recommendation: (a)**: no special case in the language; a struct Rust runs cannot have a
data field called `build` (one name taken, not one per setting). Built: out of the Rust
outputs. Not built: `data`/`repr`, and the error (today a `memoize` that is not a `Keeping`
is taken as unsaid).

## 116. Parallel work: who chooses, and what may differ (raised 2026-11-27 by the designer's ask for an execution strategy; DESIGN_OPTIMIZER.md section 6; decided (a) with (i) 2026-11-28; built for walks, filters, tests and sums)

**Decided (a) with (i), the recommendation (designer, 2026-11-28).** Built on branch
`build-settings` for the first clear case, a walk (`[f(x) for x in xs]`) whose work for each
member is more than a few operations: `build.parallel: Parallel | Sequential` (`Parallelism`),
read by `postlude.parallel`, which gives a choice per kind of walk (`few`: always
`Sequential`; `more`: the struct's own, else `Sequential`, since the pass is not told how long
a list that arrives is). The generator writes `par_iter().map(…).collect()` through
`graph_std::rayon` (graph-std's feature `parallel`, named by `graph_std::ParallelFeature`), the
target first (`crates/graph-codegen/tests/targets/parallel.rs`), and a test checks the
parallel and sequential builds agree with the evaluator. **Branch `build-leftovers`
(2026-11-30):** the threshold, `at_least` (64) in `postlude.parallel`: each thread is given
that many members (rayon's `with_min_len`), and a walk of a list whose set keeps it shorter is
a kind of its own, `short` (`Sequential`); filters (`filter`, kept in order), tests of every
member (`all`) and sums of whole numbers (`map(…).sum()`, no list made between) at once; a sum
of floats is a kind of its own, `floats`, at once only where the struct says `Parallel`, and
then `W-FLOAT-ORDER`. Not built: a program's own `at_least` (`passes: { parallel: { at_least
} }`), independent fields as `rayon::join` (TODO.md says why).

**What it is.** The language has no order, so fields that do not read each other, and the
members of a walk, may be worked out at once. A pass can find them and give an execution
strategy (tasks, parallel walks, SIMD) that the Rust generator follows.

```graph
App: { xs: [Float64; _], ys: [Float64; _], a: (score: { xs }).value, b: (score: { xs: ys }).value };
App.build.parallel: Parallel;     // or Sequential; left alone, the pass chooses
```

**What other languages do.** Rayon makes the choice explicit (`par_iter`) and adaptive
(work stealing splits only when it pays); Haskell's `par`/`pseq` and strategies separate
what is computed from how; Futhark and Halide choose parallel schedules in the compiler, with
Halide's schedule written apart from the algorithm, as `run` would be; OpenMP pragmas are
properties beside the loop.

**Options.** (a) `build: { parallel: Parallel | Sequential }` per struct, un-narrowed meaning the pass
chooses, with a size threshold per pass (`passes: { parallel: { at_least: 10000 } }`).
(b) Only explicit: nothing runs in parallel unless a struct says `Parallel`. (c) Only the
pass: no setting.
And for floats: (i) never reorder a float reduce unless the struct says `Parallel` (then
warn, `W-FLOAT-ORDER`); (ii) always allow it.

**Recommendation: (a) with (i)**: the same shape as `memoize`, nothing tiny split, and the
sequential form stays the meaning that every build agrees with, but where a struct accepts
otherwise.

## 117. `build` on a set that is not a struct (raised 2026-11-27 with `export` going into `build`; decided (a) 2026-11-28; built for every name)

**Decided (a), the recommendation (designer, 2026-11-28); built on branch `build-settings`,
for every name.** A path at the top of a file through a field the postlude names
(`X.build.…: v`) is said about the name `X`, in the file's table of settings, and narrows
nothing: not only for a set that is not a struct, but for a struct too. Choice taken while
building (the one most consistent with the decided questions): narrowing a struct by such a
path (as the first build of `top-conditions` did for `App.build.memoize`) gave every value of
a visible type a `build` field (in walks, `repr`, comparisons), made a struct made from a
visible one visible too (`try_scale: scale: { … }`, `scale` visible), and changed how an input
of such a type was lowered, while the path form then read one way for structs and another for
other sets. Said about the name, one spelling reads the same for a struct, a set of numbers or
lists, a name of the library, and a name of an included file. A `build` in a struct's own
braces is still a field of it (question 115). The table is read by the lowering
(`settings.rs`), not as a name `build` of the file.

**What it is.** With `export` gone, the Rust type that keeps a set's values is a `build`
setting (`build.store`). A struct has fields, so `App.build.store: …` narrows it. A set of
lists or numbers has none: `Window: [UInt16; <= 8]` narrowed by `{ build: … }` is a list
narrowed by a struct, which is empty.

```graph
Window: [UInt16; <= 8];
Window.build.store: Rust: { path: "graph_std::PoolVec<u16, 8>" };   // today: export Window = …;
```

**What other languages do.** Rust's `#[repr]` and type aliases are said beside any type;
Haskell's `newtype` deriving and `SPECIALIZE` pragmas are said beside the definition, never
as a field of its values.

**Options.** (a) A per-file table: a path at the top of a file whose first name is not a
struct is said about that file's `build: { Window: { store: … } }`; the postlude reads it as
it reads a struct's `build`. One spelling for both kinds; one more name per file. (b) Only
structs have `build`; a list or number set that needs a store is wrapped in a struct. (c)
Keep `export X = path;` for stores only.

**Recommendation: (a)**: the same line for every set, and `export` can go entirely.

---

## Decided 2026-11-27 (the designer): how the hover card prints a value (built)

The notebook's hover card prints a value in full and sorts its fields into given, computed
and the library's (design: "The hover card", second draft; `crates/graph-compiler/src/book/inspect.rs`,
`POST /api/inspect`). The designer approved the design and all its recommendations
("just do this design and follow all recommendations"). Four of its questions are settled:

1. **A float keeps its suffix, in grey.** In the language `1.0021` is an exact number and a
   `Float64` is written with its suffix (`98.03.float` when the design was drawn, `98.03f64`
   since numbers stage 1); without it the two look alike and copied text would mean something
   else (Rust's `{:?}` keeps `1.0` apart from `1` for the same reason). The card greys the
   suffix so the eye skips it; the text stays the language.
2. **`{:#?}` is the card's layout.** The REPL's `:full`, `format`'s `{:#?}` and the card's
   Copy write a value the same way: a struct breaks one field a line, given fields before
   computed ones (each group in the order `for` walks), anything nested on one line when it
   fits 80 characters, a list of plain values (numbers, texts, Bools, tags) filling its lines
   in columns. Rust's `{:#?}` puts every field on its own line; Python's `pprint` and Prettier
   keep what fits on one line, which is what this follows. "same as …" (a value printed
   already) is the card's own shorthand and is **not** part of `{:#?}`: Copy and `{:#?}` write
   the value out in full. The book's page "What a value is shown as" says so.
3. **A field whose value is a named set is written by its name**, with the definition in the
   note: `cal: Calibration` (note: `Calibration: { offset: Int, gain: Rational }`), `on:
   [Samples]`. The name is the set exactly: the compiler finds the definition whose value has
   the same pieces, not a name that looks alike.
5. **History is newest first now**, before `Series` replaces `Machine` (DESIGN_EVENTS: a history
   counts back from now). Today's `Machine` keeps `states` oldest first; the card reads them
   through one source (`inspect.rs`, `HistorySource`: a `Series`'s `history`, else a
   `Machine`'s `states` reversed), so `Series` drops in there alone. The `states` field itself
   is still printed in its own order.

Question 4 (a number's fields) is question 119 below.

---

## 119. Writing a number's fields in the library: `abs`, `floor`, `round`, `float`, `repr`… (raised 2026-11-27 with the hover card)

**What it is.** A number has fields: `abs` `floor` `ceil` `round` `float` `float32` (and
`repr` `display`). The book's "What a value already has" says they are provided by the
compiler, because a number is not a struct: a field written in the library would have no name
for the number it belongs to. That goes against "no field is magic": every other field of the
library (a list's `sum`, a machine's `steps`, the operators in `number_operators`) is written
in the language. The hover card shows the gap rather than hiding it: at level 3 a number's
fields are listed under "not written in the library yet: the compiler gives them".

```graph
x: -2.5;
x.abs      // 2.5: worked out by the compiler, no statement of the library says so
x.floor    // -3
3.float    // 3f64
```

**What other languages do.** Rust writes `f64::abs` as a method of the primitive type in its
standard library (`impl f64 { pub fn abs(self) -> f64 }`): `self` names the number. Haskell's
`abs` is a method of the `Num` class with an instance per number type. Python's `abs` calls the
number's `__abs__`. Each has a name for "the value this belongs to".

**Options.**
- (a) **A name for the value a field belongs to**, as a struct's fields read each other: a
  definition the library narrows every number by, `number_fields: n: { abs: match n { x: >= 0
  => x, x => -x }, floor: …, float: … }`, with `n` the number (as `m:` names a machine in
  `Machine: m: { … }`). The compiler reads a number's field from it as it reads a list's from
  `Cons`. `floor` and `float` still need a step the language has no notation for (exact to
  whole, exact to float), written once as the leaf the operators already are (`x + y` in
  `number_operators` is the arithmetic itself).
- (b) **Keep them provided**, and say so in the book and the card (today).
- (c) **Make numbers structs** (the prelude's note on `Add`: "if every value becomes a struct,
  the part before the last `|` goes"): every value has fields written in the library, at the
  cost of a number fitting struct patterns.

**Consequences.** (a) closes the gap for `abs`, `round`'s choice of halves and `repr`; the leaves
that stay are the same kind as `+`. (b) costs nothing now and keeps a field the language cannot
read the definition of. (c) is the largest change, and touches every pattern match.

**Recommendation: (a)**, with the leaves (`floor`, the float conversions) written as
`number_operators`' arithmetic is. Until then the card labels these fields "not written in the
library yet".

**On hold:** nothing; the card's label goes when the fields are written.

---

## 102. Events, the new design: what building the runtime decided (raised 2026-11-27 on branch `nd-runtime`; built as below, for the designer to confirm)

*(Names since 2026-11-27/28, "Decided: the event pieces renamed" below: `On` is `EventMapping`,
`Series` is `Recurrence`, and `When` and `Watch` are one `EventOnChange`. Points 4 and 8 are
about the old pieces; what they decided carries over as said there.)*

**What it is.** `DESIGN_EVENTS.md` (inputs as lists of events nothing narrows, topics, `On` as
the one emitting piece, `Series` with `history`) was built in the evaluator
(`graph-compiler/src/book/events.rs`, `inputs.rs`, the library's `events.graph`). Its open
question "a thing with two inputs" had to be answered, and six other points the design does
not settle came up. Each is answered as below so the twelve cases run.

### 1. A thing with two inputs (the design's open question; decided here: address the list itself)

`to: thing` puts an event into the thing's input. A thing could have two lists of events that
nothing narrows:

```graph
Push: { id }; Ring: { id };
door: { id, pushes: [Push; _], rings: [Ring; _], n: pushes.len * 10 + rings.len };
```

*Options.* (a) Allow one input per thing: the program above does not build. (b) Address the
list itself, `Push: { to: door.pushes }`, which needs no new rule: an address is already "a
thing or a list of events" (`Address: Entity | [Event; _]`), and a topic is addressed exactly so
(`to: notices`). *Other languages.* Actors (Erlang, Akka) have one mailbox per actor and
choose by pattern inside it, which is (a); Go and CSP give a process several channels, each
named where it is sent to, which is (b).

*Built: (b).* `to: door.pushes` and `to: door.rings` each go into that list; `to: door` with
two inputs is the error `E-EVENTS-TWO-INPUTS`, naming both lists and saying to write one. A
host names them `door → pushes` and `door → rings` (a thing with one input is named by its id
alone). An event with no `to` sent from inside such a thing has the same error. Removed from
the design's open list.

### 2. `history[1]` of a value that reads more than its steps: as it was then

`Series` as the design writes it, `history: [s, ..(…{ ..s, steps: rest }.history)]`, makes the
value one step ago by copying the value with one step fewer. For a door or a filter, which are
worked out from their steps alone, that copy is the value as it was. A `When` is not:

```graph
When: Series: { steps: runs, condition: Bool, …,
    fire: On: { steps, send: match [history[1].condition ?? false, condition] { … } } };
```

`condition` reads the world (`state == Open`), not `runs`, so the copy with one `RunDone` fewer
has the condition *now*, the two sides are always equal, and the `When` never sends. The
design's prose ("the value one step ago", "the program as it was just after the event before
its own", "the compiler keeps one earlier value per `history[1]`") means the value as it was
at its previous step.

*Built.* For each `Series` reached from the program's statements, the runtime keeps its fields
(but `steps`, `history` and the `On`s it holds) as plain data at its last two steps, with how
many steps it had and the place of the newest (`inputs.rs`, `Past`). A copy of that value that
gives only its `steps`, when those are the steps it had at one of those steps, is the value
with those fields given as they were. For a value worked out from its steps alone this is the
value the copy works out (and saves working the fold out again); for a `When` it is the
condition at the end of the run before. Deeper (`history[2]`) of a value that reads the world
is the copy as written (worked out now), and so is `history[1]` read by a host (`app.show`), which
reads the statement as a new value of it, not the one the runtime looked at. *Other options:* (a) time as part of meaning: every
input read inside the copy cut to the events before that step (exact, but a new rule of the
core and a second program per step); (b) `When`/`Watch` written so they need no past (not
possible in the language: a value of the world at an earlier time is not data any input holds).
*Recommendation:* keep it, and say in the book that `history[1]` of a thing the runtime runs is
the value as it was.

### 3. `Series` written with a `for`

The design's recursive `history` does not build as a definition: checked with its steps not
known (`Door`'s `[Event; _]`), `history[1]` of a list that spreads a copy's `history` is a value
the evaluator cannot see a field of (`E-NO-FIELD: nothing says history[1] (a value) has a field
state`). Built as the nearest form the evaluator accepts, with the same members:

```graph
Series: s: { steps: List, history: [{ ..s, steps: ^steps[k..] } for k in 0..steps.len + 1] };
```

`history[k]` is the value given its steps but the newest `k`; `history[0]` is a copy equal to
the value, `history[-1]` the value with no steps. *Recommendation:* keep it in the library (it
is no more than the design's: each member a copy with fewer steps), or teach the evaluator to
see the first member of the recursive form.

### 4. The first look of `When` and `Watch`

As the design writes them, `history[1]` at the first `RunDone` is the value before any step,
not `None`, so `When`'s `?? false` and `Watch`'s `None =>` arm never match: a condition true at
`Start` never sends, and the first `DoorMoved` never has `old: None`. The prose says the
opposite. *Built:* each has a field `seen: match steps { [] => None, _ => condition }` (`value`
for `Watch`), the condition as that value saw it; before any run it is `None`. `When` compares
`history[1].seen ?? false`, `Watch` matches `history[1].seen` against `None`. No rule is
special: the base case of the fold says "nothing seen yet". A condition true at the start
sends at the end of the `Start` run (case 10 sends `StopTimer`, case 12 `Cooled`).

### 5. An event outside an input's set is refused

Case 2 sent `Increment` to case 1's counter, whose input is `[OnClick; _]`. *Built:* the error
`E-EVENTS-REFUSED`, naming the event and what the input takes (the design now gives the counter
`[OnClick | Increment; _]`). *Other option:* drop it, or send `Unhandled` (the design's open
question "events nobody takes"). *Recommendation:* keep the error: it is a mistake in the
program, found at the first such event.

### 6. What an arrived event keeps of its `to`

An event that went into a topic does not keep `to: notices`: the list would hold the event that
holds the list. *Built:* an arrived event keeps a `to` that names a thing (as `{ id }`), and
none that names a list; every arrived event has its `place`.

### 7. What is a thing, and what is an input

*Built:* a struct is a thing when its `id` was made under a statement no other statement
narrows (`counter` of `counter: Counter: { id }`, a row `todos → rows → 3`; not `OnClick`,
`Patch` or `Door`, which other statements narrow, nor a statement of an included file that
makes no id). A field of a thing is an input when what its statements say together is
`[E; _]` with `E` inside `Event` and nothing gives it; a statement is a topic when its value
is such a list. A `Series`' `steps: List` left un-narrowed on a thing is not an input (a list
of anything is not a list of events): a thing that wants its steps as its input says what they
are (`Door`'s `steps: [Event; _]`).

### 8. The page's parts, and how `Watch` is written

`html.graph` puts a library `Watch` on each part of a view. Its first look sends
`{ old: None, new }` for every part at the start, one event each into the page, each asking
for no command (`text_changes` and the others give none when `old` is `None`): correct, but a
page of many parts begins with as many events (the limit is per handed-in event, 500 by
default). Two changes to `Watch` as the design writes it were needed for the page:

- It compares with the library's `same` (`(same: { a: was, b: ^value }).value`) where the
  design writes `==`: a watched value may be a struct with no `eq` (a part's nodes are
  elements), and `==` is refused on it.
- Its `send` is written `(match …): Event | None`. Checked as a definition with a value not
  known (the page's parts), the copy `{ ..on_change, old, new: value }` replaces `old` and
  `new`, and `:` takes the `match` to be wider than `On`'s `send: Event | None`
  (`E-NARROW`); narrowed by `Event | None` it is not.

*Options:* (a) as built; (b) a field of `Watch` saying what the first look sends, or a piece
of `html.graph`'s own whose first look sends nothing (tried: its definition met the same
`E-NARROW`, before the narrowing above); (c) the check of `:` seeing that a copy of an
`Event` is an `Event`. *Recommendation:* (c) in the core, then (b) if the events at the start
cost. The page (`BrowserPage`) is a thing whose input takes what its parts see and whose
`On`s send the first page on `Start`, the whole page on `Connected` (a topic `connected` in
`html.graph`), and a `Patch` for each change.

### 9. A part of a list past its end

Case 3 reads `notices[0..100]`, "the newest hundred", of a topic that has fewer. As built, a
part at positions a list does not have was an error (`E-NO-FIELD: the list is not known to have
these positions`). *Built:* a part is the members at those positions that the list has
(`xs[..3]` of a list of two is both, `xs[5..]` of it is `[]`), as a position past the end is
`None` (`xs[5]`). A list whose length is not known when compiling is unchanged (its part is
worked out as the program runs). *Other languages:* Python and Rust's `iter().take(n)` clamp;
Rust's `xs[..n]` panics. *Recommendation:* keep it (the book's Lists table says so now).

## 120. A `Series` field read before its steps: the set it is in (raised 2026-11-27 on branch `ev2-series`; built as below, for the designer to confirm)

*(`Series` is now `Recurrence`: "Decided: the event pieces renamed", below.)*

**What it is.** A `Series` field such as a counter's `count` is worked out from `history[1]`,
the same value given one step fewer:

```graph
Click: { id, n: Int32 };
Counter: Series: { steps: [Click; _], count: match steps { [] => 0, [c, ..] => (history[1].count + c.n) % 100 } };
counter: Counter: { id };
x: counter.count > 50;      // read where the steps are not known: when the program is checked
```

When the program is checked, `counter`'s steps are not known, so neither is `count`; but `x`
and a page part showing `count` still need to know what kind of value it is (`> 50` needs a
number, `f"{count}"` a number or a text). Sets-and-self says two things that meet here:

- "A name that mentions itself holds what can be built in finitely many steps: start from
  what its statement gives without mentioning the name, then build again from that."
- "A struct may combine with itself. Each computed field must then say what set it is in"
  (`fact: { n: Nat, value: Int: match n { … (fact: { n: m - 1 }).value } }`; without `Int:`
  it does not build, and a test checks that).

The design's and the book's `Series` (State, "Series") write no set: `count: match steps { … }`.

**Built.** `history[1]` of a value is a copy of it, `{ ..s, steps: ^steps[1..] }`, and a copy
keeps the place of what it copies (book, Identity). So a field asked again of a *copy of its
own value* is read as the field mentioning itself: its set is what its statements build,
starting from none of it (`count` asked again holds nothing: `0`), then from what was built
(`0 | (0 + Int32) % 100`, which is `-99..99`), until nothing new is built; a bound that keeps
moving is let go (`n: … history[1].n + 1` builds `0`, `0 | 1`, `0..2`, …, then `Int: >= 0`).
This is done only when what is built is plain values (numbers, texts, tags); otherwise the field
is any value, as before. A struct that combines with itself by making a *new* value of its
definition (`fact: { n: m - 1 }`) is unchanged: it must say the set of each computed field.
While compiling, `x` is then "not known: it waits for a value that arrives" (`E-NOT-KNOWN` from
`show`), and at run time it is `true` or `false`.

*Other languages.* Haskell and OCaml infer the type of a recursive function from its body
(a least solution of the type equations); Rust and Scala ask a recursive function to write its
return type. Abstract interpreters (and Rust's const evaluation) compute a least fixpoint with
widening for intervals, as built here.

*Options.* (a) as built: copies build their set, new values of the definition say it; (b)
every field of a struct that combines with itself builds its set, and the sentence "each
computed field must then say what set it is in" goes (the `fact` test flips); (c) every
`Series` field writes its set (`count: Int: match …`), in the design, the book and the
examples. *Consequences.* (a) keeps both book sentences and every program as written; the line
between a copy and a new value is one more thing to learn. (b) is the simplest rule but makes
the book's `fact` example build without `Int:`. (c) needs no inference but adds a set to every
fold. *Recommendation:* (a), and say in Sets-and-self that a field read of a copy of its own
value mentions itself (and so is built), where a new value of the definition combines with
itself (and so says its set).

## Decided by the designer, 2026-11-27/28: the event pieces renamed, `When` and `Watch` merged (built on branch `ev2-names`)

**What was decided.** Three pieces of `events.graph` get new names, and two become one:

- **`On` → `EventMapping`** (first `EventMapper`, then `EventMap`, then `EventMapping`: "Map
  reads like OrderedMap"): `EventMapping: { each: [Event; _], event: each[0], send: Event |
  None }`. For each event the list `each` gains it sends `send`, worked out with `event`, the
  newest. The field was `steps`.

  ```graph
  copy: EventMapping: { each: search.events.input, send: SetValue: { to: echo, value: event.target.value } };
  ```
- **`Watch` and `When` → `EventOnChange`**: `EventOnChange: { value, send }`, with `old` and
  `new` readable in `send`; it sends each time `value` changes; the first look has `old:
  None`, so a value already wanted at the start sends (as decided for `When`).

  ```graph
  door_log: EventOnChange: { value: front_door.state, send: DoorMoved: { to: notices, old, new } };
  hot:      room.reading > 30;
  heat:     EventOnChange: { value: hot, send: match [old, new] { [false, true] => TooHot, [true, false] => Cooled, _ => None } };
  ```
- **`Series` → `Recurrence`**: a value defined step by step from its earlier steps, with base
  cases as patterns and `history[k]` reaching back any number of steps. `steps` and `history`
  stay.

**What building it chose** (each for the designer to confirm):

1. **`event` before any event is `None`**, as `each[0]` of an empty list is (the book's Lists
   table: a position past the end is `None`). `send` is a field and has a value at every
   moment, as every field does (question 2: a struct with an empty field is empty), so a `send`
   that reads the event's fields matches on it: `send: match event { l: Load => Read: { to:
   files, path: l.path }, _ => None }`. A `send` that does not read the event needs no `match`
   (`send: Point: { to: score }`), which is most of them. The recommendation that `send` be
   worked out with `each` known non-empty does not fit the evaluator: its arm narrowing (`[c,
   ..]` knowing `len >= 1`) applies inside an arm, while `send` is a field worked out whenever
   the struct is (the runtime's first look at the program has every input empty). Writing
   `event: match each { [e, ..] => e, [] => never }` was tried: `event` then has no value at the
   start, and the whole piece is empty (`E-NEVER`). Question 122 asks whether to do more.
2. **`old` and `new` are compared with the library's `same`**, as `Watch` did, not `==`: a
   watched value may be a struct with no `eq` (a page part's nodes).
3. **`EventOnChange` keeps what it saw in a `Recurrence` of its own**, `seen: Recurrence: { id:
   id[0], steps: runs, now: match steps { [] => None, _ => value } }`, and `old` is
   `seen.history[1].now`. Two other forms were tried. (a) `EventOnChange` itself a
   `Recurrence` (as `When` and `Watch` were), with `old: history[1].seen`: every copy in
   `history` then carries the program's `send`, which reads `old`, which reads the next copy;
   with a `send` that matches on `old` the evaluator works the copies out again and again
   (past its memory, not its step budget). (b) `seen` with no id: two `EventOnChange`s whose
   values are equal at some moment (the front door and the garage both `Closed`) have equal
   `seen`s, which are one value (DESIGN_EVENTS, "equal values are one value"), and one reads
   the other's history. `id: id[0]` makes each `seen` a thing of its own, one per
   `EventOnChange` (question 96: `id[k]` is one per key and value).
4. **`was` and `becomes` are not built**: question 121.
5. **The pieces are found by what they are**: the runtime and the generator find the library's
   `EventMapping` and `Recurrence` by their definitions (the literal each is written with), as
   they found `On` and `Series`; `EventOnChange` is library code they know nothing of.

## 121. `EventOnChange`'s `was` and `becomes`: a field nobody narrows as its whole set (raised 2026-11-28 on branch `ev2-names`; decided with question 95 and built 2026-11-28: (a))

**What it is.** The designer's `EventOnChange` has two more fields:

```graph
EventOnChange: { value: _, was: _, becomes: _, send: Event | None, … };
too_hot: EventOnChange: { value: hot, becomes: true, send: TooHot };
opened:  EventOnChange: { value: front_door.state, becomes: Open, send: Opened };
any:     EventOnChange: { value: front_door.state, send: DoorMoved: { old, new } };   // any change
```

It sends when `value` changes from something in `was` into something in `becomes`; leaving
either out means any value, because "a field nobody narrows is its whole set". The library
would test `old is was` and `new is becomes`.

**Why it is not built.** The evaluator reads a field nobody narrows as one member of its set,
not known yet (question 95, reading 1, which is on hold): `was` left out is "some value",
so `old is was` is never decided, and the runtime cannot send or not send. Checked: with `T:
{ was: _, x: 3, w: x is was }`, `(T: {}).w` is "not known when compiling"; even `T: { was: 1..5
}` gives that, since `was` is then one member of `1..5`. Only a single value (`becomes: true`,
`becomes: Open`) decides.

**Options.** (a) Wait for question 95: once a field nobody narrows holds its set and `is`
tests containment, add the two fields and the two tests to the library (a few lines) and write
the examples with `becomes:`. (b) Build them now with a usual value (CUE's default, question
95's (C)): against the designer's "no defaults". (c) Keep `send` saying which changes matter
(`match new { true => TooHot, _ => None }`, `match [old, new] { … }`), as built: it needs no new
rule, and is what `was`/`becomes` would be short for.

*Other languages.* Elm and React effects compare old and new in the callback (c); RxJS's
`distinctUntilChanged` followed by `filter` is (c) as two operators; CUE would use a default
(b).

**Recommendation: (c) now, (a) when question 95 is decided for reading 2.** The examples and
the book are written with (c).

**Built (2026-11-28, branch `ev2-q95`): (a).** Question 95 is decided for the set. The library's
`EventOnChange` has `was: _` and `becomes: _`, and `fire` sends when `old` and `new` differ,
`old is was` and `new is becomes`. The book's pages (State: "Watching values", "The outside
world") and the evaluator's examples (`examples/events/04`, `05`, `07`) write `becomes: true`,
`becomes: Open`; the programs the generator's targets are written for
(`crates/graph/tests/programs/events/`) keep `send: match new { … }`, which still means the same.

## 122. `EventMapping`'s `event` before any event: worked out where `each` is known not empty? (raised 2026-11-28 on branch `ev2-names`)

**What it is.** `event` is `each[0]`, `None` before any event. A `send` that reads the event's
fields must then say what it is when there is none:

```graph
read: EventMapping: { each: steps, send: match event { l: Load => Read: { to: files, path: l.path }, _ => None } };
// wished for:
read: EventMapping: { each: loads, send: Read: { to: files, path: event.path } };   // E-NO-FIELD: `None` has no `path`
```

**Options.** (a) As built: `event` may be `None`, and a `send` reading its fields matches on it
(or on its kind, which also picks the events it answers). (b) A rule that a piece's `send` is
worked out only where `each` is not empty, stated in the library as a condition the evaluator
reads (`send` narrowed by `each is [_, ..]`). This needs the evaluator to work a field out
under a fact about another (today only an arm's own body is), and the runtime's first look
(every input empty) to leave `send` alone, which question 2 (a struct with an empty field is
empty) does not allow without saying when a field is "not asked". (c) `each` of a piece never
empty (a piece made on the first event): a new notion of a value that starts later.

*Other languages.* Rx's `map` and Elm's `update` are only ever called with an event: the
callback is a function, so "no event yet" never arises; here `send` is a field of a value that
exists before any event, so it does.

**Recommendation: (a)**, as built; most `send`s read no field of the event (`send: Point: { to:
score }`), and those that do usually choose by kind anyway.

## 123. A `match` on a set: which arm, and what value? (raised and decided 2026-11-28 by the designer; built on branch `ev2-match`)

**What it is.** Question 95 made a field nobody narrows its set. A `match` on such a field
then has a set to choose an arm for, not one value. As first built, the `match` took the first
arm whose pattern holds the *whole* set:

```graph
clamp: { n: Int32, value: Int8: match n { m: Int8 => m, > 127 => 127, _ => -128 } };
sign:  { n: Int32, word: match n { 0 => "zero", > 0 => "positive", _ => "negative" } };
fact:  { n: Nat, value: Int: match n { 0 | 1 => 1, m: > 1 => m * (fact: { n: m - 1 }).value } };
```

Read in the program, `clamp.value` was `-128` (only `_` holds all of `Int32`), `sign.word` was
`"negative"`, and `fact.value` had no value at all (`E-MATCH`: neither arm holds all of `Nat`),
while the same definitions run from Rust, with `n` an input, give `Int8`, the three words, and
`Int`. The designer: "match matches subsets, the result of matching should be that subset, why
can't first still win? it matches against subsets".

**Options.**

- **(a) The whole set goes to the first arm that holds all of it** (as first built). Simple to
  say; but a `match` that covers every member (`true => …, false => …` on a `Bool`) has no
  value on the set, a recursive definition has none, and the answer read in the program
  differs from the one Rust gets (`-128` against `Int8`).
- **(b) The set flows through the arms in order.** Each arm takes the part of what is still
  left that its pattern holds; a name the arm makes is that part; an arm left nothing gives
  nothing; the `match` is the union of what each arm gives for its part. First still wins
  on an overlap, since what an arm above took is no longer left. Coverage is as before: what
  is left after the last arm must be nothing (`E-MATCH`). For one value nothing changes: the
  whole value is the part the first arm that holds it takes.
- **(c) Every arm whose pattern meets the set gives its value** (no order): breaks "first
  wins" on overlaps (`a: <= 5 => …, b: >= 3 => …` would give the second arm 3 to 5 too).

**What other languages do.** TypeScript's distributive conditional types take a union member
by member (`T extends string ? A : B` over `string | number` is `A | B`), which is (b) for a
union with two arms. Abstract interpretation (the analysers of Astrée, Rust's own exhaustiveness
checker over constructor sets) splits a value's set along the arms of a `match` in order, each
arm seeing what the arms above did not take: (b). Type narrowing in TypeScript and Kotlin does
the same on `if`/`when` chains: inside each branch the variable is the part not taken above.

**Consequences of (b).** The set read in the program is the set of what Rust may get: `ty` and
`:type` agree (`clamp.value` is `Int8`, `fact.value` is `Int`, `sign.word` is `"zero" |
"positive" | "negative"`). `x is P` on a set is `true | false` when part of the set is in `P`.
Question 95's `none_given.out` is `Str | ""`, and a `match` that covers every member has a value
on the set. A field read in the program is still not one value where it is a set
(`E-NOT-KNOWN`, "a set of many values").

**Decided (designer, 2026-11-28): (b).** Built: a field nobody narrows is kept as a symbol in
its set, so the arms' tests over it are the tests made for an input, each arm worked out
knowing its own test holds and those above do not; read as a set, the choice they make is the
union of the arms' values. An arm whose test cannot hold once the arms above have not
(`3` after `<= 5`) is left out. A set held as a set, with no symbol (`match Int32 { … }`), is
split the same way: each arm given its part, what it took taken away from what is left, the
values joined. A struct that combines with itself over a set (`fact`) stops as it does on an
input: asked again inside an arm, a field is the set its statements say. Book: Match, Given and
computed fields, What arrives while the program runs.

---

## 124. `both` and `either`: `:` and `|` as operators a type may write (raised 2026-11-28 by the designer; decided the same day: adopted, H (a), I (a); DESIGN_TYPES.md)

**What it is.** `a + b` reads the field `add`; the proposal is that `a: b` reads `both` and
`a | b` reads `either`, so a type can say how its values combine, and the type system
narrows with the same operation users call. These are a lattice's meet and join; the book
uses the plain words, which are also the evaluator's own names (`Both`, `Either`).

```graph
Span:  { lo: _, hi: _ };                              // plain data
Span:  { both: { left: _, right: _, value: match [left, right] {
            [a: Span, b: Span] => Span: { lo: [a.lo, b.lo].max, hi: [a.hi, b.hi].min },
            _ => never } } };
Range: Span: Checked: { valid_if: lo <= hi };

w: Range: { lo: 0, hi: 10 };
w: Range: { lo: 5, hi: 20 };       // both → { lo: 5, hi: 10 }
w: Range: { lo: 15, hi: 20 };      // both → { lo: 15, hi: 10 }: the Checked fails, empty
```

With `has` (a struct standing for the values it holds), the compiler's number sets
(`numset.rs`: intervals, remainders) become prelude code, `Within` and `Congruent`, with the Rust
kept as a tested fast path.

**What other languages do.** CUE has types and values in one lattice with `&` as the meet,
but no user-defined meet. Prolog's attributed variables (`attr_unify_hook`) and constraint
domains (CLP(FD)) let a library decide how its values unify. CRDTs and Bloom^L merge by a
join, ordered by information (so their "join" is graphlang's `both`).

**Consequences.**

- Pieces combine in any order and may repeat, so a type's `both` and `either` must be
  idempotent, commutative and associative, and `either` exact (never bigger than the two).
  The prelude states these as laws, as its operator families do, tested on samples; a type
  that breaks them does not build.
- **A default and a type's own.** Two copies of a field must agree, so the prelude cannot
  give every value a `both` that a type then replaces. (a) The core's meaning of `:` is
  field-by-field agreement, and a `both` a type writes decides instead, as `+` reads `add`;
  (b) every value gets one from `graphlang.graph` and a type's own is narrower.
  **Recommendation: (a).**
- **A struct that stands for a set** (`has`): `n: Within: { lo: 0, hi: 9 }` makes `n` a number
  in the span rather than a span. (a) Opt-in: only a type that writes `has` is read so;
  (b) never, number sets stay Rust. **Recommendation: (a)**, said in the book as its own
  reading.
- Generated Rust: when everything is known, `both` runs while compiling and leaves nothing;
  on inputs it is generated code like any field.

**Recommendation: adopt it**, starting with `Checked`, `Union`, `either`/`both` with the
fallbacks, then `Span`/`Range`, then the number sets in the prelude with `numset.rs` as the
fast path.

---

## 125. A type's own `both` and `either`: when `:` and `|` read them, and what they give (raised 2026-11-28 on branch `types-1`; decided the same day as recommended: A (b), B (a) with C (a), D (a), E (b))

**What it is.** Question 124 (I, decided (a)) says the core's meaning of `:` is field-by-field
agreement, and that a `both` a type writes decides instead, "as `+` reads `add`"; `|` reads
`either`, falling back to `Union: { id, any_of: [a, b] }`. Building it on DESIGN_TYPES.md's own
example shows five things the design does not say. Nothing of a type's own `both` or
`either` is built until they are settled; `Union`'s `any_of` is (`Ev.any_of` is `[OnClick,
OnKey]`), and `:` and `|` keep their meaning of today.

```graph
Span:  { lo: _, hi: _,
         both: { left: _, right: _, value: match [left, right] {
             [a: Span, b: Span] => Span: { lo: [a.lo, b.lo].max, hi: [a.hi, b.hi].min },
             _                  => never,
         } } };
Range: Span: Checked: { valid_if: lo <= hi };

w: Range: { lo: 0, hi: 10 };    // (A) itself a `:` with a type that writes `both`
w: Range: { lo: 5, hi: 20 };    // (E) two statements, not a `:`
```

**A. A type's `both` that has no value for the pair.** `Range: { lo: 0, hi: 10 }` is a `:`
whose left side writes `both` (through `Span`). The braces are not a `Span` (they have no
`both`), so `Span`'s `both` takes the arm `_ => never`. For `+`, `never` from one side lets
the other side answer, and when neither does the pair has no value (book, Operators). Read
the same way, every `Range: { … }` is empty: no range could be made.

- (a) As `+`: the pair is empty. A type that writes `both` must then also say how it meets
  the braces that make its values, which every such type would write the same way.
- (b) `never` from a type's `both` means "not a pair this type knows": the other side's
  `both` is asked, and then the core's field-by-field agreement decides. `Range: { lo: 0,
  hi: 10 }` is made as today; two spans meet by `Span`'s `both`.
- (c) The core asks a type's `both` only when both sides are values of the type (`left is
  T` and `right is T` for the type `T` that writes it), and meets anything else field by
  field. The same as (b) for `Span` as written, but decided by the core, not by the arms.

**B. A type's `both` given a set.** `Range` is itself a `Span` (its `lo` and `hi` are their
sets, `_`), so `x: Range: s` with `s` a span value takes the arm `[a: Span, b: Span]` with
`a.lo` the set `_`, and `[a.lo, b.lo].max` has no value (`_` has no `cmp`). (a) A type's
`both` is asked of any two sides, and its arms say what they know (here: only spans whose ends
are numbers, `[a: Span: { lo: Number, hi: Number }, …]`). (b) The core asks it only of two
values (every field narrowed to one member), and meets a type with a value field by field.

**C. What a type's `both` gives.** The answer cannot also be met field by field with the two
sides (`lo` would be both 5 and 0), so it replaces them. `Span: { lo: …, hi: … }` is then a
plain span: `Range`'s check is lost, and `w` met from `{ 0, 10 }` and `{ 15, 20 }` is the
span `{ lo: 15, hi: 10 }`, not empty as DESIGN_TYPES says. Copying keeps a value's kind and
its checks (`{ ..a, lo: 15 }` of a checked `a` with `hi` 10 is refused, `` `valid_if`, `lo <=
hi`, is `15 <= 10` ``), so (a) the prelude's `both` is written `{ ..a, lo: …, hi: … }` (the
left side's kind; when the right side has checks of its own, `..b` too); (b) the core meets the
answer with the definitions the sides narrow, without their values (a notion the language
does not have: a type and a value are one thing); (c) each checked kind writes its own `both`.

**D. `Union`'s `id`.** `Union: { id, any_of }` gives every union the id of `Union`, so that
`Ev is Union` holds; and the prelude is to say that every other field of a union is the
`either` of that field over the alternatives. `id` is both: `Ev.id` is today the alternatives'
ids (`OnClick.id | OnKey.id`), and cannot also be `Union`'s. (a) `id` is the kind's: the
statement is about every field but `any_of` and `id`, `Ev is Union` holds, and the kinds are
`[a.id for a in Ev.any_of]`. (b) No `id`: `Union: { any_of: [_; _] }`, and `x is Union` asks
only for an `any_of` (any struct with such a field is then a union). As built: `Ev.id` reads
through the alternatives, so `Ev is Union` is `false`.

**E. Two statements, and `|` of values.** `w: Range: { … }; w: Range: { … };` is two
statements about `w`, which today must agree (two values that differ leave `w` empty: book,
When a program does not build); the design's example meets them with `Span`'s `both`. So a
type's `both` would decide for pieces as well as for `:`. Likewise a type's `either`
changes what `|` of two of its values means: `x: s1 | s2` is today "`x` is `s1` or `s2`"
(a set of two spans); with `Span`'s `either` it is the one span covering both. That is what
the opt-in is for (a span stands for the numbers between its ends), but it is the reading of
question 124 H, "a struct that writes `has` stands for the set of values it holds", which
`Span` does not write. (a) A type's `both` and `either` decide for pieces and for `|` too,
whatever else it writes. (b) Only a type that writes `has` (124 H) is met and joined by its
own `both` and `either`: a plain `Span` is data, `Within: Span: { has: … }` is a set of
numbers. Also: `Union: { any_of: [a, b] }` written by hand (what `Span`'s `either` gives for
a gap) is the set `a | b` only under such a reading.

**What other languages do.** CUE has one lattice of types and values with `&` as the meet,
fixed by the language: no type writes its own. Prolog's attributed variables call a
library's `attr_unify_hook` only when two variables both carrying its attribute are unified
(A (c)'s "both sides are the type's"); unifying with an unattributed term is ordinary
unification. CLP(FD) keeps domains as a separate attribute of a variable, not as the
variable's value. CRDTs (and Bloom^L) define `merge` only between two states of the same
type, and a lattice type's values are always of that type (no "type" side to meet).

**Recommendation.** A (b): the arms of a type's `both` say which pairs it knows, `never`
hands the pair to the other side and then to field-by-field agreement, as `+` hands it to the
other side; the core adds only "and last, field by field". B (a), with C (a): `Span`'s
`both` written with `{ ..a, … }` for spans with numbers for ends; nothing new in the core.
D (a). E (b): a type's own `both`/`either` decide for the values of a type that writes `has`
(it stands for a set, so meeting two of them is meeting the sets); every other struct is data,
met field by field and joined into a `Union`. That ties this question to the number sets of
DESIGN_TYPES §3 (`Within`, `Congruent`), which are the types that need it, and leaves plain
data alone. The laws (idempotent, commutative, associative, `either` exact) then belong to the
family of such types, tried on a structure's `samples` as `holds` tries the others.

---

## Decided 2026-11-28: programs as data (the designer took every recommendation)

The "Programs as Data" design (DESIGN_TYPES.md) and its questions, all as recommended:

- **124 H (a):** a struct that writes `has` stands for the set of values it holds; opt-in.
- **124 I (a):** `:` is field-by-field agreement unless a type writes its own `both`, which
  decides, as `+` reads `add`.
- **D (b):** places in the program's text are relative to their statement's `at`, with a
  library field for the absolute place.
- **E (a):** the primitives exception extends to texts: `Str` as Rust `String`, a one-char
  text as `char`, slices as views, with agreement tests; `chars` gives Unicode scalar values.
- **F (a):** a new event cancels the kept program's round still running; its requests are
  answered "content modified".
- **G (a, then b):** the hand-written Rust parser stays as stage 0 and the agreement check
  until `parse.graph` has been stable a while; then the generated parser is checked in and
  the hand-written one deleted.
- **Names:** the rename table in TODO.md as proposed (`Modular` for `%`, `Dividable` for
  `/`, …).

## Decided 2026-11-28: `receive` names `None` itself (designer; built on branch `ev-none`)

**What it was.** A thing that handles events (`EventHandler`) writes `receive`, the set of
what it hears, and reads it in a `match` as the event of each step; before any event it is
`None`, so start values go in a `None =>` arm. But narrowing only makes a set smaller: if
`receive` is `None` before the first event and a thing writes `receive: Push`, that narrowing
removes `None`, and the first step (the runtime's first look, the page sent whole) has no
value at all. The evaluator hid this: it gave `receive` the newest step or `None` whatever the
thing wrote.

**Decided: the thing writes `None` in the set itself**, `receive: None | Push`, as `send` is
"an event, or `None`". It is the honest set, and nothing is added for it.

**Built.**

- The evaluator's `receive` (`inputs.rs`) is the newest of the thing's steps, or `None` before
  any, met with what the thing writes: read where its steps are not known it is "the newest
  step, there being one, or `None` when it hears `None`"; with no step and no `None` in what it
  hears, it is `never`, and why is kept with it (`Ev::field_why`) and said wherever the thing
  is needed (`E-NEVER`: "… write `receive: None | Push` …").
- A thing whose `receive` leaves out `None` has no value before its first event, so a
  program that holds one has a name with no value at its start (`App::new`), which does not
  build: ``E-NEVER: `echo.receive` has no value: before its first event `receive` is `None`,
  and the thing hears `Ping`, which leaves it out: write `receive: None | Ping` …``. Whether
  such a program could start anyway, with its first step an event, is question 12's (an empty
  value nothing reads); nothing is added for it. The static check (`cargo graph lint`) sees the
  thing's `receive` as "the newest step, there being one", and does not refuse it.
- Every program moved to `receive: None | …` (the library's `BrowserPage`, `None | in parts`;
  the examples, the tour, the book, the targets' programs, the tests); a thing that writes no
  `receive` hears anything, `None` with it.
- The generated Rust: `None` is the start, `App::new`, not a variant of `In` (codegen
  `heard_parts`).
- Two evaluator fixes the static checks of Events 5, 7 and `state/counter` needed (each read
  `history[1]` in an event's arm of `match receive`, on a page): what a thing hears is worked
  out apart from what is being worked out when it is asked (a page asked what it hears while
  its own `history` was worked out took the `history` of a counter it shows for its own asked
  again); and a field worked out while only the sets fields say are asked (`declare`, where a
  `match` is `_`) is kept for that way to read alone, not as the field's value.

**Not done: the tie stated in the language** (question 125).

## 127. The longest prefix of a text in a set of texts: how does a lexer stop looking? (raised 2026-11-28 on branch `text-speed`; decided the same day as recommended: (a))

**What it is.** DESIGN_TYPES §7 has the lexer find, for each kind of token, the longest
prefix of the rest of the text that is in that kind: `(rest.prefixes.longest_in: { set: k
}).value`, with kinds like `Word: r"[A-Za-z_][A-Za-z0-9_]*"` and `Quoted: r#""(\\.|[^"\\])*""#`.
Walking the prefixes shortest first, the walk has to stop somewhere. It may stop where *no
text that begins with this prefix is in the kind*: after `ab-` nothing is a `Word`, after
`"ab` something still may be a `Quoted`. Walking to the end of the text instead costs as
many steps as the text is long, for every token: a 60,000-char file is then billions of
steps. The language cannot ask the question today:

```graph
p: "ab";
a: f"{p}{Str}" is Word;          // `f"{p}{Str}"` is the texts that begin with "ab"
b: f"{"a-"}{Str}" is Word;        // false: no text that begins with "a-" is a word
c: true is (f"{p}{Str}" is Word); // "some text that begins with ab is a word": should be true
```

`b` is `false` (the evaluator decides it with the automata). `a` is "many values" (some
texts that begin with `ab` are words, some are not), which is right: `x is P` over a set is
the set of its answers. But `c`, which asks whether `true` is among those answers, is
refused: the evaluator holds `f"{p}{Str}"` as one value not given yet, not as the set, and a
pattern that is such a value is a test made later. `match … { false => …, _ => … }` does not
help: over a set both arms take their part.

`crates/graph-compiler/examples/lex.graph` (the measured lexer) works round it by writing, beside each kind, the
texts that begin a member of it, by hand (`Begins`: `r"//?[^\n]*"` for `Comment`, …), and
walking while the prefix is in that. A second thing it works round: a kind is passed by its
position (`k`), since a field given a set is narrowed to it (`{ set: Word }` is the set of
structs whose `set` is some word, question 1), so `longest_in: { set: k }` as §7 writes it
does not pass the set either.

**Other languages.** Lexer generators (lex, re2c, Rust's `logos`) run one automaton over the
text and stop at its dead state: the question is answered by the automaton, not written.
Parser combinator libraries (`nom`, Parsec) use greedy matchers (`take_while`) whose stop is
the first char that fails, and write longest match over alternatives by hand.

**Options.**
- (a) `true is (f"{p}{Str}" is K)` means what it says: `x is P` over a set is the set of its
  answers, and a pattern is the set of what it holds. The evaluator decides `is` of a set of
  texts against a regex with the automata it has (`regex_includes`, `regex_disjoint`) and
  gives `true`, `false` or `true | false`. No new name; it is a consequence of "everything is
  sets". The written `longest_in` then stops where the answer is `false`, and the evaluator's
  stepped automaton (`texts.rs`) makes each step one char.
- (b) A field of sets of texts, `K.begun` (the texts that begin a member): short to read, but
  the language cannot write it, so the compiler would provide it (magic).
- (c) Keep writing the begun sets by hand, as `lex.graph` does: nothing added, but every
  lexer writes each kind twice, and the two can disagree.

**Recommendation: (a)**, with question 1 decided so that `longest_in: { set: k }` holds the
set (`set: == k` under its answer (a)).

**Built (branch `parse-graph`):** the evaluator reads an expression used as a pattern, worked
out from fields nobody narrows alone, as the set of what it holds (`as_pattern`), and does so
also while it asks whether a struct has a value with each such field one member to choose
(`as_pattern_expr`: what that changes is a name read as a pattern; lowered for Rust it is a test
as the program runs, kept apart by `rust_tests`). `lex.graph` and the library's `parse.graph`
stop by it (`parse_longest_in`); `Begins` is gone. The texts that begin with a text are asked
about with the other side's automaton stepped over that text (`regex::begun`). Test:
`a_test_over_a_set_is_the_set_of_its_answers`.

## 126. Can `EventHandler` say in the language which value `receive` is given? (raised 2026-11-28 on branch `ev-none` as 125, renumbered; decided the same day: (a))

**What it is.** At each step `receive` is the newest of the thing's `steps`, and `None`
before any. The library says so in prose; the evaluator (`inputs.rs`, `receive_field`) and the
runtime give it so, as they give `received`. Two ways to write it in `events.graph` were
tried, and each meets a decided rule:

```graph
// (1) `receive` worked out from the steps
EventHandler: h: { …, receive: match steps { [] => None, [newest, ..] => newest } };
Door: EventHandler: { receive: None | Push | Lock | Unlock, … };
// E-NARROW: `EventHandler` says `receive` is `match steps { … }`, and `None | Push | …`
// is wider (question 49: `B` in `A: B` may say more about a field, not less, and a set says
// less than the one value worked out there, the newest step)

// (2) the steps worked out from `receive`
EventHandler: h: { …, received: match receive { None => [], newest => [newest, ..history[1].received] } };
(Door: { received: [Push, Lock] }).state
// `receive` is no longer worked out from what was given: the evaluator would have to work
// backwards, from `received` to `receive` (question 50)
```

**Options.**

- **(a) As built:** `receive` is an input the runtime gives, as `received` is; the evaluator
  gives it the same way where steps are given in the program, and the library says so in
  words. The tie is not written in the language.
- **(b) A field the thing does not write:** the library writes the step's event in a field of
  its own (`event: match steps { [] => None, [newest, ..] => newest }`, as `EventMapping` once
  had), and `receive` stays the set the thing hears, which `event` is narrowed by. Programs
  would `match event` instead of `match receive`.
- **(c) `:` judged by sets for a value worked out:** a set written for a field the left side
  works out is checked against the set that value is in (the newest step's set, `None |
  Event`), not against the value; then (1) builds. This changes question 49 for every computed
  field (`B: A: { x: Int32 }` where `A` works `x` out as an `Int32`).

*Other languages.* Elm's `update : Msg -> Model -> Model` and Redux reducers are given the
message as an argument; the set of messages is a type, and the "before any message" is
`init`, written apart. Rx's `startWith(None)` puts the start into the stream itself, as (1)
does.

**Recommendation: (b)** if the tie should be in the language: it says everything (1) says,
breaks no rule, and keeps `receive` the honest set; otherwise (a).

**Decided (a)** (coordinator, under the designer's "take every recommended path"; the
recommendation was "(b) if the tie should be in the language, otherwise (a)"). `receive` is an
input the runtime narrows at each step, as question 95 says an input is (a field nobody
narrows that a host narrows): that is the language's own account of inputs, not a rule the
language lacks. (a) keeps `match receive`, which the designer chose ("you should say
`receive: SetTarget | Reading` then `match receive`"), where (b) would move every program to
`match event`. The library says the tie in words beside `receive`.

---

## Decided 2026-11-30: every element is an `EventHandler`; the event fields renamed (the designer)

**Every element is an `EventHandler`** (`html.graph` says `Element: EventHandler: { … }`). An
element's identity is its place on the page; no `: EventHandler` and no `id` to write. What an
element can hear is its `receives` set: unnarrowed, that is every browser event, and what the
browser actually sends is only what can make a difference to the program (the optimizer's
pay-for-what-you-use, as only the fields read cross), never a rule about what it hears. A lint
asks for `receives` to be written when a field reads `event` and `receives` is all of
`BrowserEvent` ("write the kinds it hears"). The handler fields (`onclick: Toggle`, …) and the
rule filling an event's `value: Str` from the element go.

**The fields, renamed** (pairs read the same on both sides):

| holds | was | now |
|---|---|---|
| the kinds it is sensitive to (written) | `receive` | `receives` |
| this step's event, `None` before any | `receive` | `event` (the library says `event: None \| receives`) |
| what it received, newest first | `received` | `received` |
| this step's outgoing event(s), `None` or a list (written) | `send` | `sends` |
| what it sent, newest first | `sent` | `sent` |
| its own past steps | `history` | `history` |

So nobody writes `None |` any more (it replaces the `receive: None | …` decision of 2026-11-28
and question 126's reading: the library's `event` is `None | receives`, which narrowing never
has to widen). Not built.

## 128. How do the evaluator and the generator know the definitions the runtime acts on? (raised 2026-12-01 on branch `gen-identity`; decided the same day as recommended: (b))

**What it is.** The runtime does what no text can: it steps each `EventHandler`, makes a
`Changed` when a watched value changes, gives a `Recurrence` its history, sends to an `Entity`
outside the program, implements a `Host`'s trait, and shows a `BrowserPage`. To do it, the
evaluator (`graph_compiler::book::events`: `library_kind(ev, "Changed")`,
`library_literal(ev, "EventHandler")`) and the generator (`events.rs`, `lit_of("EventHandler")`
and the others) find these few definitions by their names. CLAUDE.md says no rule of the core
may depend on how a name is spelt.

Branch `gen-identity` took every other spelling read of the library out of the generator: the
rates a handler may write (`quiet`, `at_most`, `in_groups_of`) are the fields `EventHandler`'s
own `rates` walks it for; their definitions (`Debounced`, `Throttled`, `Batched`) are what its
`rate` narrows; the clock's request and answer (`TickRequest`, `Tick`) are the kinds
`Debounced` sends and hears; the field a throttle reads (`time_ms`) is the one `Throttled`'s
fold reads; `Changed` is the kind made with its literal; the sets of values (`Int32`, `Event`,
`F64`) are the statements that write a set. A test spells all of these otherwise in a copy of
`events.graph` and gets the same `App`. What is left is the roots those are read from, and the
field names of the handler's protocol (`receive`, `received`, `send`, `steps`, `rate`, `rates`,
`sent`, `history`; `Changed`'s `watched`, `old`, `new`; an event's `to`).

**Examples.** Renaming `TickRequest` in `events.graph` changes nothing in either. Renaming
`Changed` to `Altered` makes both the evaluator and the generator stop seeing watches: a
program's `receive: None | (Altered: { watched: room.temp })` is then an ordinary kind nobody sends.

**What other languages do.** Rust marks the definitions the compiler acts on with lang items
(`#[lang = "add"]` on `core::ops::Add`): the compiler finds the trait by the mark, not by its
path, so the library may rename or move it. GHC has "wired-in" names: fixed modules and names
the compiler knows. Kotlin and Swift know their compiler-known types by fully qualified name.

**Options.**

- **(a) By name, in one place.** One table in `graph_compiler` of the runtime's definitions,
  read by the evaluator and the generator alike: a rename edits one line, but the rule still
  depends on the spelling.
- **(b) A mark on the definition, as Rust's lang items**, said with the form settings already
  have (`Int8.build.rust: "i8"`): `EventHandler.build.runtime: Stepped;`,
  `Changed.build.runtime: Watched;`, … with the marks a set of the postlude's
  (`Runtime: Stepped | Watched | Remembered | Outside | Hosted | Shown`). The compiler finds a
  definition by the mark it carries, so renaming the definition changes nothing; the marks are
  read as the settings are (`memoize: LRU`).
- **(c) By shape.** A struct with `receive` and `send` is stepped: the field names are spelt
  instead, and a user's struct of that shape would be stepped by accident.

**Recommendation: (b)**, with (a) as the step before it: it moves what the runtime acts on
into the library's text, reads it as settings are already read, and lets a test rename every
library definition. Not built: it changes the evaluator (where another branch is working on its
cost) as much as the generator.

**Decided (b)** (coordinator, under the designer's "take every recommended path", 2026-12-01):
a mark on the definition, `X.build.runtime: …`, read as the other settings are; the compiler
finds a runtime definition by its mark, never by its name. To build after the identity and
events decisions (the protocol fields are being renamed there), touching the evaluator and the
generator together.

---

## 129. Which field names may a struct of yours write? (raised 2026-12-01 on branch `eval-gaps-2`; decided the same day as recommended: (b))

**What it is.** The book ("What a value already has") says the names of the fields the library
gives values of a kind (`abs`, `round`, `f64` of numbers; `trim`, `chars` of texts; `sum`, `min`,
`sorted` of lists; `graph` of every value) are *reserved*: no struct may have a field of one of
those names (`E-RESERVED`). The compiler keeps that as a Rust list of names
(`RESERVED_FIELDS`), not as anything the prelude says. Since the optimizer's passes read the
program as a struct (`main`, `graphlang.graph`), a program with a top-level name `sum` is a
struct with a field `sum`, and was refused; the compiler then exempted `main`'s literal by its
address, a special case (CLAUDE.md: `main.graph` is a struct like any other).

**Examples.**

```graph
stats: { values: [Int32; _], sum: values.sum, count: values.len };   // refused today
sum:   [3, 4].sum;                                                    // a top-level name: refused
                                                                      // unless `main` is exempt
pair:  Cons: { first: 1, rest: Empty, sum: 5 };                       // a list that says its sum
box:   { graph: 3 };                                                  // every value has `graph`
```

**What other languages do.** Rust has no reserved field names: a struct may have a field
`len` beside the `len` method of a trait, and paths say which is meant. Python lets a class
define `sum` or `abs` as attributes; only dunder names have meaning to the language. Haskell
record fields share the namespace of functions, so a field `sum` clashes with the Prelude's
`sum` unless it is hidden on import.

**Options.**

- **(a) Keep the list, and exempt `main`** (as built after `optimizer-passes`): a rule that
  depends on which struct it is, and a list of spellings the prelude never states.
- **(b) The statements decide.** No list of names: a field a struct writes meets what is said
  about that field by the sets the struct is in, as any two statements about a field do. A list
  written as a struct (`Cons: { …, sum: 5 }`) meets `Cons`'s own `sum`, and the two must agree
  (here they do not: `pair` is `never`, `E-NEVER`). A struct that is not a number, a text or a
  list may have a field `sum`, `abs` or `trim`: nothing else says anything about it, as with
  `type`. `main`'s top-level `sum` is that case. The one field no written statement can agree
  with is a field the library *provides* for every value, since its answer is not written:
  that is `graph` alone, which `{ graph: 3 }` is refused for (`E-RESERVED`), as a pair of a
  `for` in braces already is.
- **(c) Reserve nothing**, `graph` included: `{ graph: 3 }.graph` would be 3, and the tools
  that read `graph` would read the struct's.

**Consequences.** (b) lets programs use the natural names (`total`, `sum`, `min` of a
report), and makes `main` a struct like any other. A value read with `.sum` is then the struct's
own field when it writes one, whatever it is; a list's `sum` is still the prelude's. `graph`
stays out of reach of programs, by the provided fields' table (the language cannot state
`graph`), not by a list of spellings.

**Recommendation: (b).**

**Decided (b)** (eval-gaps-2, under the designer's "take every recommended path", 2026-12-01).
The book's "What a value already has" says so; `RESERVED_FIELDS` and `main`'s exemption are
gone. (Question 131, the same day: `graph` is gone too, so no name is refused.)

---

## 130. Should an empty list know what it is a list of? (raised 2026-12-01 on branch `sum-zero-fix`; built as recommended for now: (a); reopened 2026-12-04, see the end)

**What it is.** The sum of a list that may be empty must be the zero of its members' set
(question 42, amended): `xs: [F64; _]` sums to an `F64`, `-(0f64)` when `xs` is empty, as Rust's
`Vec<f64>` does, while `[Int32; _]` sums to `0`. But the empty list is one value, `[]`
(`Empty`), in every set of lists: `[] is [F64; _]` and `[] is [Int32; _]` both hold. So
`Empty`'s own `sum` can be only one of the zeros, and the set of `[F64; _]`'s sums, worked out
from the written definitions alone, is `F64 | 0`, which has no good Rust form.

**Examples.**

```graph
r: { xs: [F64; _], total: xs.sum };    // an F64; -(0f64) when xs is empty
t: { xs: [Int32; _], total: xs.sum };  // a whole number; 0 when empty
e: [].sum;                             // 0
c: [2.5f64][1..].sum;                  // the list is `[]`: 0, not -(0f64)
```

**What other languages do.** Rust's `Vec<f64>::new()` and `Vec<i32>::new()` are values of
different types, and `iter().sum()` needs the type (`sum::<f64>()`): an empty list's sum is the
zero of the type it is said to be. Haskell's `sum []` is `0` of whatever `Num` the context
asks for (type classes chosen by the type). Python's `sum([])` is the integer `0`, and
`sum([], 0.0)` takes a start.

**Options.**

- **(a) The list's set decides, where the list is known only by its set** (built): a sum
  starts from its members' `zero` (written per kind), and a list of a set `[M; _]` that may be
  empty sums to `M`'s `zero`; `[]` written alone sums to `0`. The empty list stays one value;
  the cost is that a known empty list (`c` above) sums to `0` even when cut from floats.
- **(b) An empty list carries its members' set**, as a Rust `Vec<T>`: `[]` of `F64`s and `[]`
  of `Int32`s are two values, the empty list of each set of lists is its own, and `Empty`'s
  `sum` is its members' `zero`. `[]` written alone would be every empty list (a set), so
  `[].sum` would be `0 | -(0f64) | -(0f32)` until narrowed; `[] is [F64; _]` would narrow it.
  Every place that makes an empty list (a walk, a part, `rest`) would say of what.
- **(c) No `sum` where the list may be empty** (question 42's (b)): the program says the
  zero, `match xs { [] => -(0f64), _ => xs.sum }`, which the generated Rust already reads as
  `.sum::<f64>()`. Many programs and tests sum lists that may be empty.

**Recommendation: (a)** now, since it gives the Rust a programmer would write and changes no
value; (b) is the principled form if the empty list's set is needed elsewhere (a `min` with a
default, the `repr` of an empty list of a struct's).

**Reopened for the designer (branch `list-fields-2`, 2026-12-04): (a) cannot follow from the
written definition.** The fields of a list given later are now worked out from `List`'s
written definition, and the Rust a `Vec` has is taken only where the definition's own work is
that step's (`steps.rs`). (a) is the one place left where the evaluator departs from the text:
`sum_from_members_zero` puts the members' `zero` in place of `List`'s `0 => 0`, picked by the
field's name. Making it follow from the text needs `List` to read "the members' `zero`" when
the list is empty, and an empty list has no member to read it from: `[]` is one value in every
set of lists, so the only thing that knows `F64` is the set the list is *known by*, which no
statement can read (DESIGN_TYPES §1: no separate description of a value). It is also not
static = dynamic: the same empty list sums to `0` known (`Floats: { xs: [] }`) and to
`-(0f64)` given from Rust (the agreement test, `graph`'s `list_fields_rust`, now states both).

`product` shows the rule is not about `sum` alone: `[F64; _].product` is, as written, `1 |
F64` (an enum in Rust, one alternative the exact `1`, the other an `f64`), where Rust's
`product::<f64>()` starts from `1.0`. (a) would need a second rule by name ("the members'
`one`").

The ways out:

- **(b)**, the empty list carries its members' set: `List` then writes `0 => zero` with a
  field the empty list of each set has, and both rules are text.
- **(c)**, no special start: `[F64; _].sum` is `0 | F64` as written, and a program that wants
  an `F64` says `match xs { [] => -(0f64), _ => xs.sum }`. The Rust of `0 | F64` is an enum
  until it is matched.
- **(d) a `zero` the list's set gives**: a set of lists may give its lists a field by what
  its members are, `(xs: [F64; _]).zero: -(0f64)` (a member given to the structs of a set,
  question 149), and `List` writes `0 => zero` with `List: { zero: 0 }`. But `[]` is in
  `[F64; _]` and in `[Int32; _]`, so `[].zero` would be two values: the same wall as (a),
  moved into the prelude.

**Recommendation: (b)**, the principled form: it is what Rust's `Vec<T>` does, and the only
one under which `sum` and `product` are their text. Until the designer chooses, (a) stays as
built, by the field's name (TODO, "Lists given later").

---

## 131. How does a program, a pass or a tool see how a value is worked out, with no `graph` field? (raised 2026-12-01 on branch `no-provided`; decided the same day as recommended: (a))

**What it is.** Until this branch every value had a field `graph` that no statement wrote: the
evaluator answered it (`graph_of`) with the steps by which the value follows from the values
that arrive while the program runs, a list of `{ op, text, reads }`. It was the last field the
compiler provided for every value (`library::EVERY_VALUE_PROVIDES`), so it needed rules no
other name has: no struct could write `graph` (`E-RESERVED`, question 129), a `for` in braces
could not give it, and walking a struct, comparing two structs, the REPL's card, completion and
the definition panel each skipped it by its spelling. CLAUDE.md says there are no
compiler-provided fields and no rule of the core may depend on how a name is spelt, and
DESIGN_TYPES §1 says there is no separate description of a value (no `.type`, no
`reify`/`reflect`). `graph` is such a description: what the compiler knows about the value, not
a field of it.

**Who read it.** One book example (`trip.graph`, "What is looked at is what is known") and two
tests of it; the REPL's card, a row "graph" at level 4, beside "what is left (:left)", which
shows the same residual as source; the help of the terminal REPL; `html.graph`'s drawing of a
graph (`graph_view`), which never drew a real graph (its rows read themselves at a position
that arrives, "Not built yet"). Planned readers: DESIGN_OPTIMIZER's passes ("each value's
residual steps through `v.graph`", the dependency graph for independent work) and question
52's (c), `unit.graph: []` for "known when compiling". No pass in `graphlang.graph` read it.

**Examples.**

```graph
trip:  { km: F64, hours: F64, speed: km / hours };
steps: trip.graph;      // before: a list of steps; now: `trip` has no field `graph` (E-NO-FIELD)
box:   { graph: 3 };    // before: E-RESERVED; now: a struct with a field `graph`, 3
```

**What other languages do.** Rust has no field or method every value has; what the compiler
knows (MIR, types) is read by tools through the compiler's own interfaces (`rustc_driver`,
rust-analyzer), not by the program. Zig's `@TypeOf` and `comptime` reflection are builtins,
a separate description of the type. Lisp and Julia hand a program its own code as data
(macros, `@code_lowered`), and a staged language (MetaOCaml) gives a quoted program as a
value, never a field of an ordinary value.

**Options.**

- **(a) Remove it.** A value's fields are those statements write. How a definition follows
  from others is in the program's text, which a program reads as data (`file.program`,
  `parse.graph`; `tooling.graph`'s `tool_names` already finds what each definition reads); the
  passes work on that, and doing the partial evaluation themselves in the language is the
  goal of DESIGN_OPTIMIZER. The REPL keeps saying what is left of a name (`:left`, the card's
  row), as it says the set a name is in: an answer of the tool, not a field.
- **(b) A library struct whose value the compiler gives**, as `program_of` is
  (`(left: { of: trip }).value`): the same description under another name, with the same
  exception to CLAUDE.md, but no rule keyed on a spelling (the struct is narrowed as any other).
- **(c) Keep `graph`** with its reserved name and the skips: contrary to CLAUDE.md.

**Consequences.** (a) drops `EVERY_VALUE_PROVIDES`, `E-RESERVED` (a struct and a `for` in braces
may give any name; question 129's (b) with nothing left over), `graph_of`, the skips, the card's
row, the book's `v.graph` and the drawing in `html.graph` (it can come back drawing a
definition's reads from the program as data). DESIGN_OPTIMIZER's passes read the dependency
graph from the program's text, not from residual steps; a pass that needs what is left after
the evaluator's work waits for the passes to do that work in the language. Question 52's (c)
loses its means: "this must be known when compiling" is about how a definition is made, so it
fits a setting (`Quantity.build.known: ["unit"]`, read by the postlude, refused when the
evaluator leaves steps for it) better than a condition on the value; 52 stays open.

**Recommendation: (a).**

**Decided (a)** (branch `no-provided`, under the designer's "take every recommended path",
2026-12-01). Built: the book's "What a value already has" and "What is looked at is what is
known" say so; question 52 notes the change.

## 132. In a program kept for a run of events, what may a value made in an earlier event still read? (raised 2026-12-01 on branch `eval-cost-5`; decided the same day as recommended: (b); built on `kept-copies`)

**What it is.** The event runtime keeps one evaluator for a whole run (`vol.rs`): each event
is a new round, and a value made in an earlier round is that round's value, whole. A struct
value is its pieces (the literals that define it, each with the scope its braces are seen
from) and the fields worked out so far. A page that keeps its last nodes as data (the page's
watches, `Changed`'s `old`; `html.graph`'s `plain_node`, which says it is "what the page's
watches remember, so that no thing's own fields go with it") keeps each node's pieces too,
and so the scope each node was made in: that round's `plain_element`, `plain_node` and
`plain_nodes`, its watch, its `Changed`, whose `old` is the nodes of the round before, and
so on back to the start. The two counters' page grows so by about a hundred structs a click
(+0.3 MB an event, RSS 85 → 557 MB over 1,000 clicks; IMPLEMENTATION_LOG, "The evaluator's
cost, round 5", point 4).

The scopes are needed only where a field is worked out again. A node whose fields are all
worked out never reads them; but a copy or a meet of it (`{ ..node, on_removed: … }`) is a
new struct of the same pieces, and in a program kept for events it works every field out
again, in those scopes (in the plain way of working out values, a copy takes the fields it
does not change as they are, `settled_fields`). Done in a later round, such a field reads
that round's events: a value of round 5 copied in round 9 would see round 9's log. So
letting go of those scopes is sound only if that never happens. Built and taken out on the
branch: the collector not following such scopes ran the counters in 141 MB, and TodoMVC's kept
program then read a let-go row's `received` through a copy (`kept_agrees` failed).

**Examples.**

```
// html.graph: a node kept as data (the page's watches remember these)
plain_node: { content: _, node: match (shown_of: { content }).shown {
    el: { element: Str, on_removed: _ } => { ..(plain_element: { el }).node, on_removed: … },
    …
} };
// round 7 copies a node of round 3: are its other fields round 3's, or worked out again now?
```

**What other languages do.** Elm and React keep the old virtual DOM as plain data (no
closures inside: a node is its attributes and children); a later render never re-derives an
old node, it builds a new one. Persistent data in Clojure is immutable values with no
environment; closures that capture an environment are opaque and are never "copied with one
field changed". Incremental systems (Salsa, Adapton) keep a value with the inputs it read and
re-derive it only against the inputs of its own revision.

**Options.**

- **(a) A value kept as data holds no scope.** A struct every field of which is worked out
  and none of whose statements reads the others (a node: its fields are given, or worked out
  from what was given) is kept as its fields; a copy of it changes the fields written and
  keeps the rest. Holds the language's meaning where the fields do not depend on each other;
  needs the rule for when a struct is "data", and a struct whose fields do depend on each
  other keeps its scope as now.
- **(b) A copy in a program kept for events takes the fields it does not change as they are**
  (`settled_fields`, as the plain way does), and works out again only those that read a field
  the copy writes. Then a finished struct's scopes are read only through those fields; the
  collector could follow only what they read. Twin keys of copies (`vol.rs`) would have to be
  checked to still find the same values.
- **(c) A field worked out again in a later round reads the log as of its own round**: each
  value keeps the round it was made in, and a read of a name worked out again each round
  gives that round's value (kept while anything of that round lives). Sound and general, but
  keeps every round's names that something of the round still needs: little memory saved.
- **(d) Leave it**: the page holds all its rounds; a long-lived page grows without end.

**Consequences.** (a) and (b) free the counters' chain (measured with the unsound cut: 141 MB
for 1,000 clicks, +0.04 MB an event); (a) is a rule about values the book would state (what a
copy of data keeps); (b) changes no meaning but is evaluator work in `vol.rs` and the twins'
keys. (c) costs memory where the others save it. (d) is today.

**Recommendation: (b)**, as it changes no meaning and the plain way already does it; (a) if
the book wants nodes as data anyway.

**Decided (b)** (coordinator, under the designer's "take every recommended path", 2026-12-01).
**Built** on branch `kept-copies` (IMPLEMENTATION_LOG, "Kept copies"; DESIGN_TYPES §7, "Choices
taken while building `kept-copies`"): a copy or a meet in the kept program takes the fields it
does not change as they are; the event collector follows a finished struct's pieces into their
scopes only where a copy may work a field out again; what it lets go of is never taken as a
twin, and a field of it that read the log is an error (`E-LET-GO`) rather than another value.
The two counters, 1,000 clicks: RSS 557 → 143 MB, heap after each collection +0.03 MB an event
(was +0.34); `kept_agrees` passes, also with a collection after every event.

---

## 133. A component: one `view`, or an element whose `body` is its children? (raised 2026-12-01 by the designer; decided by the designer the same day: a component is a literal web component; the open parts settled while building and built, branch `components`, see the end)

**The designer's words.** "I don't like the way the html library works with view. Shouldn't it
be like a list of children, and the children are normal Component. Is view like, one, or
multiple children?"

**The direct answer: one.** A component's `view` is one value, and in every component written
so far one root element: `btn`'s view is one `button`, `card`'s one `div`, a todo row's one
`li`. Its set, `Shown` (`{ content_type: "text/html", html: Str }`, what a `body` reads of an
`Html`), is one HTML value, not a list; it does not insist on one *element* (a text of HTML,
`Html: t"<b>a</b><i>b</i>"`, or a `keyed_rows` is one value that is several nodes side by side),
but the generated Rust does for a keyed row ("a row whose view is no one element").

And the children already are normal values. What a component is given to show inside is its
`body`, a list of elements and components like an element's: `{ ..card, body: [p: { … },
{ ..btn, … }] }`. So `view` is not the children: it is what the component is drawn as, the one
element its own fields are turned into. The question is whether that second value should
exist at all.

**What it is.** Today `html.graph` has two kinds of HTML value:

- **An element** (`Element`, `VoidElement`): its fields are its attributes, its `body` is its
  children. `p: { class: "lead", body: [b: { body: "Hi" }, " there"] }`. `attrs_of` writes every
  field but those `NotAttr` lists (`element`, `body`, `key`, `on_removed`, `Html`'s and
  `EventHandler`'s own) as an attribute.
- **A component** (`Component: Html: { view: Shown, text: "{}", with: [view] }`): a struct with
  a field `view` worked out from its other fields. It is an `Html`, written out as its view,
  so it goes in a `body` wherever an element goes. Every reader of a page recognises it by
  the field's name, `Component` or not: `shown_of`, `nodes_of` and `plain_node` in `html.graph`
  (`part: { view: Shown } => … part.view`), the host's walks in `graph-html` (`run.rs`,
  `commands.rs`: `fields.iter().any(|f| f == "view")`) and the page lowering in
  `graph-codegen/src/events/page.rs` (`o.has("view")`). The codegen target `events/page.rs`
  shows plain structs (`Row`, `todos`) shown this way with no `Component` written.

`view` does three jobs:

1. **It keeps the component's own fields out of the HTML.** `attrs_of` walks an element's
   fields, so if `btn` were the button, `color: "primary"` would be written
   `<button color="primary">`, and a row's `done`, `editing` and `words` likewise.
2. **It keeps the component's field names apart from the element's.** `btn`'s `class` is
   "more classes", added after `btn btn-primary`; `card`'s `body` is what goes inside its
   inner `div.card-body`, and its `title` the heading, not HTML's `title` attribute (a
   tooltip). On the view these are separate fields.
3. **Its root can be worked out**: `view: match kind { "link" => a: { … }, _ => button: { … } }`.

Pages and handlers use it too: `BrowserPage: { id, view: … }`; a handler that is shown is
`Counter: EventHandler: Component: { …, view: button: { … } }`; a keyed row given a key is
shown as its view with that key copied on (`shown_of`: `{ ..part.view, key: part.key }`); the
host's paths go through it (`page.view.…`).

The question: should a component instead *be* an element, with its children in `body`, or
should its `view` hold several children, or stay as it is?

**Examples.** The same four pieces each way: a button component, a counter with a button
inside, a list of rows, a page. (The event fields are spelt as on the identity and events
page awaiting decision, `receives` and `onclick: Bump`; today's spelling reads the same for
this question.)

*(a) Today: one `view`.*

```graph
btn: Component: {
    color: "default", size: "md", class: "", attrs: {}, body: "",
    color is Color: true, size is Size: true,
    view: button: attrs: {
        body,
        class: (classes: { base: "btn", more: [
            (variant: { name: "btn", choice: color }).class,
            (variant: { name: "btn", choice: size }).class,
            ^class,
        ] }).text,
    },
};
save: { ..btn, color: "primary", class: "w-full", attrs: { hx_post: "/save" }, body: "Save" };

Bump: { id };
Counter: EventHandler: Component: {
    receives: Bump,
    count:    received.len,
    view: div: { class: "counter", body: [
        span: { body: f"{count}" },
        { ..btn, body: "+1", attrs: { onclick: Bump } },
    ] },
};
counter: Counter: { id };

Add: { id, title: Str };
Toggle: { id };
Row: EventHandler: Component: {
    receives: Toggle,
    title:    Str,
    done:     [t for t: Toggle in received].len % 2 == 1,
    view: li: { body: [
        input: { type_: "checkbox", checked: done, onclick: Toggle },
        span:  { body: title },
    ] },
};
Todos: EventHandler: Component: {
    receives: Add,
    rows: OrderedMap: { pairs: [
        [added.place, Row: { id: id[added.place], title: added.title }]
        for added in received.reversed
    ] },
    view: ul: { body: keyed_rows: { rows } },    // each row shown as its view, keyed
};
todos: Todos: { id };

page: BrowserPage: { id, view: div: { body: [h1: { body: "Clicks" }, counter, todos] } };
```

*(b) `view` is a list of children (a fragment).* Only what differs:

```graph
Counter: EventHandler: Component: {
    receives: Bump,
    count:    received.len,
    view: [span: { body: f"{count}" }, { ..btn, body: "+1", attrs: { onclick: Bump } }],
};                                                   // two nodes, no `div` around them
Row: EventHandler: Component: { …, view: [li: { … }] };   // a keyed row: still one element
page: BrowserPage: { id, view: [h1: { body: "Clicks" }, counter, todos] };
```

*(c) A component is an element.* Its head says which element it is; its `body` is its
children; its own fields are not written out (by a rule below).

```graph
btn: Component: button: {
    color: "default", size: "md", more_classes: "",
    color is Color: true, size is Size: true,
    class: (classes: { base: "btn", more: [
        (variant: { name: "btn", choice: color }).class,
        (variant: { name: "btn", choice: size }).class,
        more_classes,
    ] }).text,
};
save: { ..btn, color: "primary", more_classes: "w-full", hx_post: "/save", body: "Save" };
// <button class="btn btn-primary w-full" hx-post="/save">Save</button>

Counter: EventHandler: Component: div: {             // the counter is the div
    receives: Bump,
    count:    received.len,
    class:    "counter",
    body: [span: { body: f"{count}" }, { ..btn, body: "+1", onclick: Bump }],
};

Row: EventHandler: Component: li: {                  // a row is its li, keyed as itself
    receives: Toggle,
    words:    Str,                                   // not `title`: see "collisions" below
    done:     [t for t: Toggle in received].len % 2 == 1,
    body: [
        input: { type_: "checkbox", checked: done, onclick: Toggle },
        span:  { body: words },
    ],
};
Todos: EventHandler: Component: ul: {
    receives: Add,
    rows: OrderedMap: { pairs: [
        [added.place, Row: { id: id[added.place], words: added.title }]
        for added in received.reversed
    ] },
    body: keyed_rows: { rows },
};

page: BrowserPage: { id, body: [h1: { body: "Clicks" }, counter, todos] };
```

`save` loses `attrs` and the "more classes" `class`; `Counter`, `Row` and `Todos` lose one
level of braces each; the page's `view` becomes its `body`, a list of children as the
designer asked.

**What other languages do.**

- **React.** A component is a function from its props to one element, or to a fragment
  (`<>…</>`) of several. What it is given to show inside arrives as the prop `children`, put
  where the component writes `{children}`. Props never become DOM attributes unless the
  component spreads them (`<button {...rest}>`). Host elements (`<button>`) and components
  (`<Btn>`) are two kinds, told apart by the tag's capital letter. A key goes on the element
  returned in a list, or on `<Fragment key=…>`.
- **Vue.** A component declares its own fields (`defineProps`); everything else it is given
  (`class`, `style`, `id`, listeners) *falls through* onto its root element (`$attrs`), with
  `class` and `style` merged into the root's. Vue 2 required one root; Vue 3 allows several,
  and then the fallthrough must be placed by hand (`v-bind="$attrs"`), with a warning
  otherwise. Children come by slots (`<slot/>`, named slots `<slot name="footer"/>`).
- **Svelte.** Props declared (`$props()`), any number of roots, children by `<slot>` (Svelte
  5: a `children` snippet, `{@render children()}`), no fallthrough: extra attributes are spread
  by hand (`<button {...rest}>`).
- **Elm.** `view : Model -> Html Msg`: one `Html` value; several are put in a `div`. There are
  no components with state of their own; a nested view is a plain value worked out from the
  model, and a parent maps its messages (`Html.map`).
- **SwiftUI.** A `View`'s `var body: some View` is one value, but `@ViewBuilder` lets it list
  several, which become one `TupleView` that the parent lays out (a fragment). Children are
  passed as a `@ViewBuilder content` closure. A view's stored properties are never
  attributes: views have none, modifiers (`.padding()`) wrap them.
- **Jetpack Compose.** A `@Composable` emits zero or more nodes into its caller's layout (no
  one-root rule). Children are a `content: @Composable () -> Unit` lambda, the "slot API", with
  named slots for several (`Scaffold(topBar = …, content = …)`).
- **Custom elements (web components).** The component *is* an element in the page, a host
  element (`<user-card>`): its HTML attributes are its inputs (texts only), and only those it
  lists in `static observedAttributes` are watched. Its children stay its children in the page
  and are placed by `<slot>` (named: `slot="title"`) in its shadow tree. So the component is an
  element, at the cost of one more node and a list of its own attributes.

Every framework that has components as values keeps a component's own fields apart from what
it shows, and has it show one root or a fragment. Only custom elements make the component an
element, and they need a list of their own attributes and a node of their own. Vue sits
between: the declared props are the component's, the rest falls onto its one root.

**Options.**

- **(a) Keep `view`, one root.** Optionally say so in the set: `view: Element | VoidElement |
  Component` rather than `Shown`, so "one root" is stated, not a habit.
  - *Pages, `BrowserPage`*: unchanged.
  - *Handlers*: the component is the handler; its view's elements send. This is how the
    identity and events page writes all its examples, and its "an element keeps nothing; only
    handlers receive" fits: the handler and its element are two values.
  - *Diffing, keys*: a key given to a component is copied onto its view (`shown_of`); a keyed
    row must have one element as its view.
  - *Generated Rust*: unchanged.
  - *Cost*: what the designer dislikes: two kinds of HTML value, which every reader of a page
    walks separately and recognises by the field's name (`shown_of` and `nodes_of` in the
    library, three walks in Rust); `attrs` and the
    "more classes" `class` on every daisyUI component; reads such as `todos.view`.

- **(b) `view` becomes a list of children, like a fragment.**
  - *What it buys*: a component of several nodes side by side with no wrapper (a label and its
    box; table rows in a `tbody` written elsewhere). But a list in a `body` is already
    flattened (`nodes_of`), so any value that holds no events of its own can already be a list
    of nodes; (b) adds this only for components that are handlers.
  - *Diffing, keys*: a command addresses one node by its path, each step naming one node by
    its key or place. A keyed row of two nodes has no one node to key, move or fade out: each
    `Move`, `FadeOut`, `Removal` and `on_removed` would act on a run of nodes (`{ key, part: n
    }`), as React does node by node for a keyed fragment. And the places of the nodes after a
    component depend on how many nodes it has, as after a `keyed_rows` today (`members_parts`,
    `start + rows_shown.shown.len`): a component whose view's length changes moves every later
    neighbour's path.
  - *Pages, `BrowserPage`*: `view: [ … ]`, otherwise unchanged. *Handlers*: unchanged (the host
    walks views as now).
  - *Generated Rust*: keyed rows of several nodes (today refused), and offsets worked out
    while running wherever a component's node count varies.
  - *Identity and events*: no interaction.
  - It keeps `view`, so it does not answer the designer's "the children are normal
    components": it changes only `view`'s set.

- **(c) A component is an element.** `btn: Component: button: { … }`: a btn is a button.
  `Component` is a name for "an element with fields of its own" (or goes: any element
  narrowed with more fields is one). Its `body` is its children, normal values. `view`, the
  `view` arms of `shown_of`, `nodes_of` and `plain_node`, `keyed_row`'s copy of the key onto
  the view, and the Rust walkers' `view` arms go: one kind of HTML value.

  It needs a rule, written in `html.graph`, for which fields are attributes. Two ways:

  - **(c-i) HTML's table.** `html.graph` lists, as data, the attributes HTML has: about 30
    global ones (`class`, `id`, `style`, `title`, `hidden`, `lang`, `role`, `tabindex`, …), each
    element's own (`a`: `href`, `target`, `rel`; `input`: `type_`, `name`, `value`, `checked`;
    `form`: `action`, `method`; …), and the families HTML leaves open, by a name pattern the
    library writes (`data_…`, `aria_…`, `hx_…`, `on…`). An attribute is a field the table names
    for its element; every other field is the component's own and is not written. `NotAttr`
    goes. The table can hold each attribute's set, which replaces `attr_value`'s match on the
    names `"hx_swap"` and `"method"`, and a misspelt `hreff` is found (a lint: "not an
    attribute of `a`; `href`?") instead of written. It is data, not fields of each element's
    set, so its names do not become names inside every element's braces (the risk the
    identity page names for bare names from the left).
  - **(c-ii) The component names its own fields**: `btn: Component: button: { own: ["color",
    "size", "more_classes"], … }`, as a custom element lists its `observedAttributes` and Vue
    its props. Everything else is an attribute, as today. The list repeats names written
    beside it, and a field left out of it is written into the HTML.

  *Collisions.* The component and its element now share one set of field names:
  - `body` is the root's children. For `btn` that is exactly what the user passes, so nothing
    changes. `card` puts the user's children inside its inner `div.card-body`, not under its
    root, so that field needs its own name (`content`), a named slot as in Vue or Compose.
  - `class` is the element's. A copy `{ ..btn, class: "w-full" }` replaces `btn btn-primary`
    whole, so extra classes need their own field (`more_classes`). (Vue merges a fallen-through
    `class` with the root's; here that would be a special rule.)
  - Under (c-i), a component's field named like an attribute of its element is written out:
    `card`'s `title` (a tooltip on the card's `div`), the todo row's `title` (`<li
    title="milk">`, hence `words` above), the daisyUI `size` of `select_input`, `toggle` and
    `checkbox` (`<select size="md">`, `<input size="md">`: HTML's `size` is a number of rows or
    characters). Each is renamed, and a lint can say "`title` of `card` is written as the
    `div`'s attribute". (`text_input`'s `name` and `value` are not: its root is a `label`,
    which has no such attributes, and they go on the `input` inside.)
  - `id`: a handler is one value with one `id`, its identity. Its root then has no HTML `id`
    (`attrs_of` already writes no `id` that is an identity): TodoMVC's `Todos` shows a
    `div: { id: "todoapp", … }` (the styles' hook) and would move that to an element inside, or
    use a class.
  - `attrs` goes: extra attributes are written on the copy itself (`hx_post: "/save"`).

  *A root that is worked out*: an element is its `element: Str`, so `Component: Element:
  { element: match kind { "link" => "a", _ => "button" }, … }` covers two non-void elements;
  between a void and a non-void element the component wraps its choice in an element.

  - *Pages, `BrowserPage`*: `BrowserPage: { id, body: [ … ] }`, a page's children as an
    element's. The page itself is no element (it is the place the host shows it in), so a page
    with several top nodes addresses them by place from there (today every path starts with
    the page's one root, `{ place: 0 }`). `frame` and `document` are not components; their
    `view` becomes another name (`root`), or `frame` becomes the `html` element with its
    `title` and `body` renamed (`page_title`, `content`: `title` is a global attribute and
    `body` would be `html`'s own children).
  - *Handlers*: `Counter: EventHandler: Component: div: { … }`: the handler and its root
    element are one value, and its identity, `receives`, `received` and `history` are that
    element's fields (kept out of the HTML by the table, or by `NotAttr` as now). With the
    identity page's routing (no `to`: the nearest value around it in the program's text that
    receives it) the button's `onclick: Bump` in the counter's `body` goes to the counter, as
    in (a). The page's tree and the program's nesting then agree: every handler between the
    page and a clicked element has a node on the page (today a component sits between nodes
    with none of its own, and the host's walk steps through `view`).
  - *The identity page's decisions*: its "elements send through `on…`; an element keeps
    nothing and has no identity" stays true of plain elements, and a component element that is
    an `EventHandler` is the one element that receives. Under the 2026-11-30 decision instead
    ("every element is an `EventHandler`") nothing more is needed: a component is an element and
    so a handler. One catch grows: the root's `on…` fields sit in the same braces as the
    handler's own fields, so `event` inside `onclick: Dot: { … }` is the browser's report and
    `event` beside it is the handler's own (the identity page's lint, met more often).
  - *Diffing, keys*: a row is its element, so its key is its own `key`; `keyed_row`'s shown
    row is the row with its key, nothing copied onto a view, and "a row whose view is no one
    element" cannot happen: the set says a component is one element.
  - *Generated Rust*: the emitted code does not change. The root element is lowered as any
    element; the component's own fields are state or constants, not attributes, so they are
    not in the HTML's template; which fields are attributes is the table, known when
    compiling. The codegen walk and the host's two walks lose their `view` arm. A plain
    element given a field the table does not name stops writing it (`div: { colour: "red" }`
    writes `colour="red"` today).

- **(d) Others, weighed and not recommended.**
  - **(d-i) A node of its own per component**, as custom elements: each component is shown
    inside its own element (`<x-btn>`), its view inside that. Its fields stay apart by the
    extra node; it costs a node per component in every path, and breaks daisyUI's styles,
    which select children directly (`.join > .btn`, `.menu > li`).
  - **(d-ii) Both**: (c) for simple components, `view` kept for those with a root that is
    worked out. Two ways to write one value, and every walker keeps both arms: against "no
    special-case rules".

**Consequences, in short.** (a) changes nothing and keeps the indirection. (b) changes the set
of `view` and makes keys, moves and paths work on runs of nodes, for a gain a list in a `body`
already gives. (c) removes a kind of HTML value and the field lookups by the name `view`,
makes a component read as what it is (`a btn is a button`), takes `attrs` away and gives
attributes their sets and a typo check; it costs renames where a component's field meets an
attribute or the root's own `body`/`class`/`id`, and a table of HTML's attributes to write.

**Recommendation: (c) with (c-i)**: a component is the element it narrows, its `body` its
children, and its attributes the fields HTML's table names for that element. It is what the
designer describes, removes one kind of value and every rule that finds it by a field's name,
and the generated Rust does not change. (c-ii) repeats names and leaks a field forgotten in
its list. If the renames it forces (`card`'s `title` and `body`, the "more classes" `class`,
`id` on a handler's root) are not wanted, (a) with `view`'s set narrowed to one element. Not
(b): fragments cost the page's addressing more than they give.

**How big the change is.** `view:` appears on about 254 lines of the repository (not counting
vendored JavaScript or Rust identifiers named `view`):

- 95 lines in 21 `.graph` files: 27 in `html.graph` (its 18 daisyUI components, `BrowserPage`,
  `frame`, `document`, comments), the rest in the examples and test programs; about 30 of them
  are in `examples/events/*.graph`, made from their 11 notebooks (43 lines);
- 14 lines on 6 book pages (`page/the-component.md`, `components-and-styles.md`,
  `passing-it-down.md`, `giving-the-database-once.md`, `state/the-page.md`, `style.md`);
- about 60 lines of programs inside Rust tests and codegen targets, in 22 files
  (`graph-html/tests/all/page_events.rs`, `run.rs`, `kept_agrees.rs`, `graph-codegen/tests/targets/
  events/*.rs`, …);
- about 44 lines in design notes and logs, which are history and stay.

Beside those: 16 reads `x.view` in programs and the book, 40 `BrowserPage: { … }` lines, 141
lines that narrow `Component` (with the notebooks' copies), and 9 Rust lookups of the field
`view` (`graph-html/src/run.rs`, `commands.rs`, `graph-codegen/src/events/page.rs`). Under (c)
each component's head gains its element and loses `view:`, the fields that collide are
renamed, and each `BrowserPage`'s `view` becomes `body`; the table of attributes is new (about
30 global names and each element's own); `shown_of`, `nodes_of` and the three Rust walks lose
an arm. Under (b) the change is
mostly `view: x` to `view: [x]` plus the keyed-row and offset work in the page lowering. Under
(a), none.

**Decided by the designer (2026-12-01), close to (c) with (c-ii):** "I feel like the html should
somehow make the Components literal web components somehow. Like, they'd match exactly what
the page would show. We wouldn't leak attributes because you'd put them in attrs: and class: .
There's no view, there's just 'children'." And: "there is direct html, but you basically
shouldn't use it - I guess unless you're doing like bold and italic and stuff."

- A component is a literal web component: what the program holds is what the page shows, one
  element per component (a custom element, `<todo-row>`, or the element it narrows; which, and
  how its tag is named, is for the design pass to settle with a recommendation).
- **No `view`.** A component has `children`, a list of ordinary values: elements and other
  components.
- **HTML attributes only in `attrs` and `class`.** A component's own fields (`color`, `size`,
  `title`) are never written out as attributes, so nothing leaks and no table of HTML's
  attributes is needed; this replaces (c-i).
- **Direct HTML stays but is for small inline markup** (bold, italic, a line break), not for
  building pages; the book says so.
- Not a single model: state stays with each handler (the Elm design doc, same day).
- **No `onclick` and such.** The designer: "and in that sense - you wouldn't use onclick and
  such, you'd use receive and specify the events you listen do". An element or component
  receives the browser's events it lists in its `receive`, like any handler. This answers
  decision 4 of the identity and events page against its recommendation (elements sending
  through `on…` fields), and goes back towards the 2026-11-30 decision that every element is
  an `EventHandler`. The design pass must show how a click inside a component reaches the
  value that cares about it (the designer's earlier worry that the simple cases then make an
  event only to receive it again).
- The designer, later the same day: "all those decisions are mostly final, I'm not 100% sure
  about onclick yet, but I don't like how we have two ways to have generated events". So the
  component decisions stand; `receive` over `on…` is the leaning, not final. What is final is
  the goal: **one way for events to be made**, not both `on…` fields and `receive`. The design
  pass compares the two single ways (everything through `receive`; everything through `on…`)
  and recommends one.
- **Identity is the path; no `id`** (designer, same day, as a direction): "What happens if we
  consider path identity and get rid of id?" A value is identified by the path where it is
  made; a kind by its definition. For rows that move: "we need some way to define it by key/id
  or something, in a simple way, perhaps we just use id for html and generate it with some
  logical handle, and the html lib does the diffs based on that, it's a semantic thing not an
  identity thing." So a row's key is page data written in `html.graph` (an attribute the diff
  matches on, made from a logical handle such as the todo's own key), not the language's
  identity.
- **Attributes revised** (designer, later the same day). Asked whether the design puts every
  attribute in `attrs`: "I feel like, the recognized ones go into the html beacuse of the html
  library, the unrecognized ones don't", "like placeholder as an attr"; "in html, is there a set
  of 'well known' attributes we could copy, and then use like x-attrs or something as a nested
  struct to do the other ones"; then "ok yeah attrs: for the unknown properties sounds fine, with
  the well known ones at top level, with defined types/properties". So: HTML's well-known
  attributes (the global ones and each element's own) are fields of the element at the top
  level, each with the set `html.graph`'s table gives it (`placeholder: Str`, `tabindex: Int32`,
  a Boolean attribute `Bool`, `type_` its keywords); the table, and the events each element can
  take, are generated from the standard's index (DESIGN_EVENTS 10.1); attributes outside it
  (`data-*`, `aria-*`, `hx-*`, a custom element's own) go in `attrs`; a component's own fields are
  in no table and are never written out. This replaces "HTML attributes only in `attrs` and
  `class`" above.
- **What is inside an element is `inner`** (designer, same day): `button: { inner: "Save" }`,
  a text, one element or a list (lists inside flattened). It replaces today's `body` and the
  design pass's `children`; `body` stays the name of the `<body>` element only.
- **Bold and italic are elements** (`i: { inner: "care" }`); a small markup template written in
  the language (`md"made with *care*"`) may come later, giving the same elements. Direct HTML is
  an escape hatch for trusted markup, not the way to write bold or italic.
- **Attributes no library knows go in `x_attrs`**; a library such as `htmx.graph` adds its
  attributes to the well-known table so they sit at the top level (designer: "it could be
  x-attrs: {} and then we could have a htmx library which pulls it up to the top").
- **Names (designer, same day):** a quoted name is always allowed where a name holds characters
  a plain name cannot (`"data-row": "4"`), as in JSON and CUE; `-` stays an operator. The HTML
  library uses underscores (`data_row`, `aria_label`, `hx_post`), written out with `-`. HTML's
  pattern-named attributes are rules in `html.graph` over name patterns
  (`k: Str for k in r"data_.*"`, `aria_.*` typed from ARIA's list), so they sit at the top level.
  `type_`-style trailing underscores go (CLAUDE.md: never shape the language around a target's
  reserved words): a program writes `type: "checkbox"`.
- The designer: these are "not like 'never divert from this no matter what' decisions, but a
  direction". Design passes follow them as a direction, and propose a departure, with reasons,
  where a better shape turns up.

Before building: a design pass writes the exact shape (the tag, `children` vs `body`,
`attrs`/`class` on plain elements too, `BrowserPage`, keys, events and identity under the
identity/events page) into DESIGN_EVENTS and the book, with the four examples, then the
migration of the ~254 `view:` lines.

### Settled while building (branch `components`, 2026-12-03)

The designer asked the build to settle the open parts itself and report afterwards. Each is the
simplest honest choice under CLAUDE.md; each can be reopened.

**1. How a click inside a component reaches the value that cares about it.**

*What it is.* With no `onclick`, an element takes the browser's events its `match event` names
(question 134). A button that should bump a counter elsewhere, a todo row ticked by its box, a
form whose words go into a list: something must carry the event from the element to the value
that cares, without the simple cases making an event only to take it again (the designer's
worry).

*The rule, one for every event.* An event goes to its `to` when it has one. With none, it goes
to **the nearest value around the place it was made whose `match event` takes it**, and when
none does, out of the program to Rust (136 C's rule, which this extends). The browser makes its
events at the element it reports, so a click goes to the element itself if it takes clicks,
else to the nearest value around it on the page that does (this part was built already, for
the library's kinds). A value makes its own events only with `send`, and an event it sends
with no `to` goes, likewise, to the nearest value around it (in the program's nesting: the
path) that takes it. There is one way to make an event of the program's (`send`), and one way
an event finds its taker.

*What other languages and frameworks do.* The DOM: an event bubbles from its target through
the elements around it, and the nearest listener handles it; a custom element tells its parent
something by dispatching a `CustomEvent` with `bubbles: true` (this rule, for both kinds of
event). Elm and React write the event on the element (`onClick Bump`, `onClick={…}`), the
`onclick` the designer ruled out. Svelte's `createEventDispatcher` and Vue's `emit` send a
component's own event to its parent only (one level, not the nearest that takes it).

*Options weighed.* (a) **Bubbling, as above** (chosen). (b) Only the element itself takes its
events, and everything else reads its fields: no event made, but a todo row ticked by its box
*or* by "mark all" steps on events from two places in order, which reading cannot say, and a
component used inside another cannot reach its holder. (c) Keep `to` only: a component written
once (a filter tab) cannot name the value it is used in. (d) The browser event carries the
clicked element's key and the holder tells its buttons apart by it (`Click: { key: "destroy" }`):
DOM event delegation, but it makes page data an address.

*The three examples.*

```graph
// A counter. Before: an event made only to be taken again.
Bump: { id };
counter: EventHandler: Component: { id, events: [Bump; _], count: events.len,
    view: div: { body: [span: { body: f"{count}" }, button: { onclick: Bump, body: "+1" }] } };
// Now: the click itself, taken by the button, and read where it is wanted.
counter: div: {
    plus:  button: EventHandler: { id, events: [Click; _], inner: "+1" },
    count: plus.events.len,
    inner: [span: { inner: f"{count}" }, plus],
};
// (or, when only one element inside can be clicked, the counter takes the click as it
// passes up: `counter: EventHandler: div: { id, count: match event { Init => 0, Click =>
// state.count + 1 }, inner: [span: { inner: f"{count}" }, button: { inner: "+1" }] }`)

// A todo row. Before: `input: { onclick: Toggle }` and `button: { onclick: Delete }`.
// Now: the box and the button take their clicks and send the row's own kinds, with no `to`:
// they go to the nearest value around that takes them, the row (which "mark all" also tells
// what to do, so it steps on the events in order).
Row: EventHandler: li: {
    events:  [Toggle | Delete; _],
    words:   Str,
    done:    [t for t: Toggle in events].len % 2 == 1,
    box:     input: EventHandler: { id, type: "checkbox", checked: done,
                 send: match event { Click => Toggle, Init => None } },
    remove:  button: EventHandler: { id, send: match event { Click => Delete, Init => None }, inner: "×" },
    inner:   [box, span: { inner: words }, remove],
};

// A form. Before: `form: { onsubmit: Add, … }` and an `Add` kind given the value typed.
// Now: the list takes the browser's `Submit` as it passes up from the form: no kind made.
Todos: EventHandler: div: {
    events: [Submit; _],
    rows:   OrderedMap: { pairs: [[typed.place, Row: { id: id[typed.place], words: typed.target.value }]
                for typed in events.reversed] },
    inner:  [form: { inner: input: { name: "words" } }, ul: { inner: keyed_rows: { rows } }],
};
```

*Built:* the runtime (`events.rs`, `nearest_taker`), the generator (`events.rs`, `taker_around`),
the host and `graph-patch.js` (an element that takes events is written `data-at`; the browser
reports the nearest such element around the target, and the host the nearest that takes it).

**2. A component is the element it narrows; a custom element only when its tag is written.**

`Row: li: { … }` is an `li`; nothing works a tag out from a name (a rule over spelling). A
program that wants a custom element writes its tag, `TodoRow: Element: { element: "todo-row" }`
(HTML requires a `-` in such a name), and writes the attributes it gives it in `x_attrs` (or a
library adds them to the table with `on: ["todo-row"]`). *Why not a custom element per component
(`<todo-row>` around the `li`):* a node per component in every path, HTML's content rules broken
(`ul` holds `li`; a table's parser moves an unknown element out), daisyUI's child selectors
(`.menu > li`) not matching, and a `<save-button>` with no `<button>` inside not focusable.
*Other frameworks:* React, Vue, Svelte and Elm render a component as the elements it returns,
no wrapper; Lit and Stencil components are custom elements by definition (`customElements.define`
with a hyphenated name).

**3. The table of attributes, from the WHATWG standard.**

*Source:* the WHATWG HTML standard's index ("List of attributes", "List of event handler
content attributes"), which gives each attribute's elements and the kind of its value; MDN's
browser-compat-data was weighed and not taken (it lists deprecated and browser-only attributes
and gives no value kinds), and W3C's webref has no attribute index. Two small rows come from
other standards, written by hand with their source: `role` (ARIA in HTML) and the `focusin` /
`focusout` events (UI Events), which the WHATWG index leaves out.

*How:* `tools/html_standard.py` extracts the two tables from a saved copy of the index into
`crates/graph-html/standard/*.tsv` (committed, with where and when they were read);
`cargo graph html-attributes` writes `html.graph`'s generated section from them
(`html_attributes`: each name with its elements, `on`, none for every element, and its set;
`html_events`), mapping the standard's words to sets: "Boolean attribute" `Bool`, keywords
their texts (with "the empty string", `true` too), integers `Nat`/`Int`, floats `Number`, token
sets `Tokens` (`Str | [Str; _]`, so `class: ["btn", "w-full"]`), "Text" `Str | Number`, the
rest `Str`. An attribute listed for several elements is one entry. Event handler content
attributes are not in the table. *Test:* `cargo-graph`'s `html_attributes` (the committed
section is what the snapshot gives, `--check`, as the tree-sitter grammar is checked; the
library's browser kinds are events the standard gives every HTML element). A library adds rows
with a statement about a field of the table (`html_attributes.hx_post: { set: Str };`,
`htmx.graph`). SVG's attributes are not in it (SVG 2's index lists few: its geometry is CSS):
an SVG element's attributes go in `x_attrs` (TODO).

**4. Row keys: `key`, page data the diff matches on.**

*How a program writes it:* `key: f"todo-{n}"` on the element, made from a handle the program
has; a keyed list made from an `OrderedMap` (`keyed_rows: { rows }`) gives each row the map's
key. The host writes it `data-key`, and `graph-patch.js` and the diff find the element by it
among its neighbours. *A departure from the direction "use HTML's `id`"*, with reasons: until
question 136 removes `id` from the language, a row that takes events needs `id` as its identity,
so the same field cannot be its HTML id; HTML's `id` must be unique on the whole page and is
shared with CSS, `label for` and anchors, where a key need only be unique among its neighbours
(React, Vue and Svelte each have a `key` apart from `id` for this reason). An element that
takes events is also known by its address (`data-at`, the path of its identity). Once 136
removes `id`, whether `key` becomes HTML's `id` is a rename (TODO).

**5. Identity by path (136 A/B) where components are made in lists.**

A component made in a list is at its place in the list: a row made by a `for` at
`todos.rows[n]`, one written in a literal list at `filters.inner[0]`; its parts below it
(`todos.rows[n].box`). Its `key` is page data and no part of its identity. The definition
(`Row`) is used only to make others and takes no events (136 B); each value made takes its own.
Until 136 is built, a list member that takes events writes `id[k]` with a key `k` that stays
with it (the book's Identity page), and a part of a component is a named field with `{ id }`
(`box: input: EventHandler: { id, … }`). With 136, both go and nothing else changes: the path
is already the identity the host addresses (`data-at="todos.rows.4.box"`).

**Also settled.** `class` and the other token sets take a list of texts; classes added to a
daisyUI component go in `more_classes`; a component's own field is never named like an
attribute its element has (`heading` for `card`'s, `stat`'s and `modal`'s title, `content` for
what a `card` or `modal` holds, `scale` for daisyUI's size, since `size` is an `input`'s and a
`select`'s width; a row's words are `words`); a `modal` is opened with HTML's invoker commands
(`command: "show-modal", commandfor: "…"`), no script; `BrowserPage` is no element (its `inner`
is shown in the place the host gives it, and may be a list); `frame` and `document` take what
they show in `content` and write their `html` element as `root`; `x_attrs` holds attributes no
library knows, written after the rest, as given.


**Also settled, finishing the branch (2026-12-03).** *One name for what a page shows:* the
page notebook called its `main` element `root` and the reactive page `shown`; both now say
`shown`, what the field holds (the page as shown), since `root` is already the name
`frame` and `document` give their `html` element. *A field that holds an identity is no
attribute*: not written (as before) and not watched either (a page watched every handler's
`id` as an attribute that never changes).

**Built** (branch `components`, 2026-12-03, merged with `book-implementation-wip`): every part
above, in `html.graph`, the evaluator's runtime, the host, `graph-patch.js`, the Rust generator,
the book, the examples and notebooks, and the TodoMVC target written again. What is left is in
TODO, "Components (133): what is left".

## 134. One way to make events: elements take the browser's events through `on`, or make the program's own through `on…`? (raised 2026-12-01 by the design pass of question 133; DESIGN_EVENTS.md section 10; decided 2026-12-02: option 3, a value takes the kinds its `match event` names; built, see the end)

**What it is.** Today a program's events are made two ways. A handler makes them with `send`
(`send: TooHot: { to: pager }`), and a page element makes them with a field named after the
browser's event (`button: { onclick: Bump }`): a click on the button sends a `Bump` to the
nearest handler around it. The designer: "I don't like how we have two ways to have generated
events", and leans towards elements that "use receive and specify the events you listen to"
instead of `onclick`, but is "not 100% sure about onclick yet". The goal is final: one way. This
question is which.

(Field names below are question 135's recommendation: `on` is what was `receive`, `latest` the
newest event or `Init`, `events` what was `received`, `previous` the value one step ago. The
programs have no `id`, as question 136 recommends: a kind narrows `Event`, a value's identity is
the path where it is made, and `in list` is the set of a list's members.)

**The two designs, on the same programs.**

*(A) Everything through `on`.* The browser is outside the program, like Rust. An element lists
the browser events it takes in `on`, like any handler, and they go into its `events`. A value
that cares reads them (dependencies are implied by what fields read), or lists them in its own
`on` to step on them in order. The program makes events only with `sends`.

```graph
// a counter: no event of the program's own; the count reads the button's clicks
Counter: div: {
    plus:  button: { on: Click, children: ["+1"] },
    count: plus.events.len,
    children: [span: { children: [f"{count}"] }, plus],
};

// a text box that saves on Enter: the key press is the event, and holds the text
Notes: div: {
    box:   input: { on: KeyDown: { key: "Enter" } },
    saved: match box.latest { _: Init => "", k: KeyDown => k.value },
    children: [box, p: { children: [saved] }],
};

// a canvas: the click holds its point
Board: div: {
    pad:  canvas: { on: Click, width: 400, height: 300 },
    dots: [[c.x, c.y] for c in pad.events.reversed],      // silence: W-KEEPS-ALL
    children: [pad],
};

// a todo done by its box or by "mark all": the row lists its box's changes in its own `on`
Row: li: {
    box:  input: { on: Change, type_: "checkbox", checked: done },
    on:   Mark | (in box.events),
    done: match latest { _: Init => false, _: in box.events => not previous.done, m: Mark => m.done },
    children: [box, …],
};
```

*(B) Everything through `on…`.* An element never takes events itself; its `onclick` (and the
others) is the program's own event it makes from the browser's report, which is named `event`
inside its braces. The event goes to the nearest value around it, in the program's text, that
takes it (there is no `to` under question 136). Handlers keep `sends` for events they make from
their own steps (the thermostat telling the pager), since no element is involved there. The
set a handler writes is named `after` here: `on` beside `onclick` would read as one family.

```graph
Bump: Event: {};
Counter: div: {
    after: Bump,
    count: events.len,
    children: [span: { children: [f"{count}"] }, button: { onclick: Bump, children: ["+1"] }],
};

Saved: Event: { text: Str };
Notes: div: {
    after: Saved,
    saved: match latest { _: Init => "", s: Saved => s.text },
    children: [
        input: { onkeydown: Saved: { event: { key: "Enter" }, text: event.value } },
        p: { children: [saved] },
    ],
};

Dot: Event: { at: [Int32, Int32] };
Board: div: {
    after: Dot,
    dots:  [d.at for d in events.reversed],
    children: [canvas: { width: 400, height: 300, onclick: Dot: { at: [event.x, event.y] } }],
};

Toggle: Event: {};
Row: li: {
    after: Toggle | Mark,
    done:  match latest { _: Init => false, _: Toggle => not previous.done, m: Mark => m.done },
    children: [input: { type_: "checkbox", checked: done, onchange: Toggle }, …],
};
```

**What other languages do.**

- *The DOM and web components.* Elements receive events (`addEventListener`); an event bubbles
  from the element it happened on through its ancestors, and a parent listens on itself and
  asks `event.target` which child it was. A custom element that wants its parent to know
  something dispatches a `CustomEvent` of its own (`bubbles: true`): the browser's event in, the
  component's own event out. That is A inside a component and B at its edge.
- *Elm.* `onClick Bump` makes a message of the program's own; `update` is given it. Every event
  is the program's own kind: B, with one `update` per program.
- *React, Vue, Svelte.* `onClick={() => setCount(c + 1)}`: a handler written on the element,
  running code; state lives in the component. B in form, with code where the event would be.
- *Reactive streams (RxJS, Cycle.js).* `fromEvent(button, "click")` is a stream the program
  reads; a count is `clicks.scan(n => n + 1, 0)`. Nothing makes a message: A.
- *Spreadsheets.* A cell reads other cells; nothing sends. A's "reading" is this.

**Options and their consequences.**

| | (A) through `on` | (B) through `on…` |
| --- | --- | --- |
| Ways to make an event | one: `sends`; the browser's events come in as Rust's do | two: `on…` on elements, `sends` on handlers |
| The simple case | no event made: `plus.events.len` | a kind made (`Bump`), sent, then counted |
| Dependencies | by what fields read (`plus.events`), as everything else in the language | by where an element sits (the nearest value that takes the kind) |
| Elements | every element a handler (2026-11-30) | elements make, handlers take; that decision reversed |
| The browser's report | is the event: `k.value`, `c.x` | is `event` inside the `on…` braces; in a handler, `event` beside it is the handler's own (a lint) |
| Filters | a narrowing in `on`: `KeyDown: { key: "Enter" }` | a narrowing of `event`: `Saved: { event: { key: "Enter" } }` |
| Several sources, in order | the value lists them: `on: Mark \| (in box.events)` | natural: every source is a kind in `after` |
| Names a test or the server can send | the browser's kinds handed in at an element's path (`counter.plus`), or a kind of the program's own listed beside them | the program's own kinds (`Bump`), handed in at the handler's path |
| Rust's input | by the element: `In::CounterPlus(Click)` (what `events/page.rs` already targets) | by the handler and kind: `In::Counter(Bump)` |
| Elements that must be named | each one a value reads (`plus: button: { … }`) | none |

**Recommendation: (A).** It is the only one of the two with one way to make events: B keeps
`sends` beside `on…`, since a thermostat has no element to put an `on…` on. It makes no event
in the simple cases, which answers the designer's worry that "the simple cases require
generating an event then consuming it". It fits implied dependencies: a count reads a button's
clicks as a total reads a list. It keeps the 2026-11-30 decision (every element is a handler)
and the Rust the page target already has. With no `id` (question 136) it also needs no `to`:
inside the program every connection is a read. Its costs: an element a value reads is named; a
value that steps on several sources in order lists them with `in`; and the program's own kinds
(`Bump`) appear only where a value crosses a component's edge or the program's. If the program's
own vocabulary in every case matters more than one way, (B), with `after` for the set a handler
writes.

---

**The designer's own framing (2026-12-01), which replaces the design pass's options above:**
"I never said anything along the lines of what 'on' is. I said no 'onclick' or such, that
there's one place where we list the events we're sensitive to, instead of duplicating it."
The designer's options:

1. `onclick: Click`, narrowed to emit the program's own event; HTML elements take a default
   set (`Init | Click | … | Event`) so custom events still reach them.
2. One `receives:` listing every event the value matches against.
3. No list: the value matches on `event`, and the compiler works out the events it takes
   from the kinds its patterns name (`Init | Click | Reset`); that set is what the browser
   forwards and what can be sent to it. A value that reads events without matching names
   them by the field's set (`events: [Click; _]`).
4. Something else.

Coordinator's recommendation: **3**, the only one where the events are named in exactly one
place, and the same idea as implied dependencies (what you match is what you take). Under 3,
a bare name in an event `match` that names no kind is an error, not a new name. Open: the
designer has not chosen yet. The `on`, `in` and door machinery of the design pass is not the
designer's and is withdrawn.

**Built** (branch `events-by-match`, 2026-12-02; DESIGN_EVENTS 10.2, "Built"). `receive` is
gone from `events.graph` (`event: Init | in steps[0..1]`, which the runtime narrows; written `Init |
taken` on that branch, `taken` a value nobody narrows, until branch `events-cleanup`) and from every program, notebook, test and the
book's State chapter. What a value takes is worked out from its text
(`graph_compiler::book::takes`), the same for the evaluator and the generator:

- the union of the sets the arms of its `match event`s name (a kind, a kind narrowed, a choice
  of kinds, a watch), not inside braces that take events of their own; `_` and `Init` name
  nothing; that set is what the runtime refuses others by, what `LISTEN` asks the browser for
  (a narrowed kind's tests too), and the `In` variant's type;
- a bare name in a `match event` that is no name in scope, or whose value holds no event, is
  `E-EVENT-KIND`; an arm that named every event with a new name (`e =>`) is written
  `e: Push | Lock | Unlock =>` or `e: Event =>`;
- **decided here, as recommended**: a value that reads its events without matching them
  (`count: events.len`, a walk of `events`) says them as the set of its `events`, `events:
  [OnClick; _]`, which is then the one place (a `match event` it also writes uses kinds of
  it); a value that steps over another list takes what that list holds;
- a watch is named in its arm, `c: Changed: { watched: too_hot }`; there its `watched` says which value
  is watched and is no test (the change is about the value as it was at its step), the other
  fields it narrows are tested (`new: true`); two watches in one value are told apart by a
  field each narrows, else `E-EVENT-KIND` (a rule for one field: question 142 recommends a kind
  per watch instead, not built yet);
- `receive: in parts` (the page) is its arm `c: in parts => …`: a set made of a list is its
  members, each a watch whose change the arm takes;
- generated Rust is byte-identical for every program on events (the enum of a handler's kinds
  is still named for its definition, `DoorEvent`); compile time unchanged.

## 135. The names of a handler's fields, and `Init` as its first step (raised 2026-12-01 by the designer; DESIGN_EVENTS.md section 10.3; decided the same day: `event`/`events`, `state`/`states`; built 2026-12-02)

**What it is.** The designer: "I feel like the first event should always be Init. I feel like
matching against 'event' and 'received' is a bit of a misnomer when you read the type. It's like
the object is receiving that event always. What's actually happening is you're defining the
object based on the last event that happened. The event names are still awkward."

Today (decided 2026-11-30, not built) a handler writes `receives` (the kinds) and `sends`, and
reads `event` (this step's event, `None` before any), `received` (every event, newest first),
`sent` and `history` (`history[1]` the value one step ago; the Elm design doc calls it
`previous`). Two things are asked: a first step of its own, `Init`, in place of `None`; and names
that read as "this value is defined by the latest event that happened", not "it receives".

**`Init`.** `Init: Event: {}` is a kind in `events.graph` (a kind as question 136 recommends;
`Init: { id }` with `id` kept). The library says `latest: match steps {
[] => Init, [newest, ..] => newest }`, so the start value and the updates are one `match`:

```graph
count: match latest { _: Init => 0, _: Click => previous.count + 1 },
```

"The count, by the latest event: at the start, 0; after a click, one more than before." Nobody
writes `None |` in a set any more, and `None` keeps one meaning ("sends nothing"). The tie
question 126 could not write is now in the language: nobody narrows `latest`, programs write
`on`. `Init` is not put among `events`: `events.len` should count clicks, and `Init` is the
value's start, not something that happened to it. `previous` has no value at `Init`. In Rust,
`Init` is `App::new`, as `None` was.

**The names, read in real lines.** Each should complete a sentence a newcomer reads right.

| Holds | Was | Candidates | Read in a line |
| --- | --- | --- | --- |
| the kinds that define it (written) | `receive`, `receives` | **`on`**, `after`, `events` | `Clicks: button: { on: Click, … }`: "a Clicks is a button; it changes on a click". `after: Click` reads as time, but "after" is no noun to read back (`row.after`). `events` is wanted for the list. |
| the newest event, `Init` at the start | `receive`, `event` | **`latest`**, `last`, `event`, `now` | `match latest { _: Init => 0, _: Click => … }`: "by the latest event". `last` reads as "final" or as the step before (`last.count`?), the very confusion `previous` must avoid. `event` reads as "the event it receives". |
| every event so far, newest first | `received` | **`events`**, `so_far`, `happened` | `count: plus.events.len`: "the count is how many events the plus button has had". `so_far.len`: so far what? `happened.len` is a verb. |
| the value one step ago | `history[1]` | **`previous`**, `before`, `was` | `not previous.done`: "not what it was previously". `before` was removed once as plumbing and reads as a preposition. `history` stays for older steps. |
| what this step makes | `send`, `sends` | **`sends`**, `emits`, `tells`, `out` | `sends: match latest { … => TooHot }`: "it sends TooHot" (to whoever takes it: question 136 C). `emits` was removed as plumbing; `tells` is warm but odd for a `Patch`. |
| what it made, newest first | `sent` | **`sent`** | `bell.sent.len`: "how many it sent". |

The three lines the designer asked for, in the recommended names:

```graph
// the counter: "its count is how many events the plus button has had"
count: plus.events.len,

// the todo row: "done: at the start, no; after an event of its box, the opposite of before;
// after a Mark, what the mark says"
on:   Mark | (in box.events),
done: match latest { _: Init => false, _: in box.events => not previous.done, m: Mark => m.done },

// the text box: "saved, by the box's latest event: at the start nothing; after Enter, the text"
saved: match box.latest { _: Init => "", k: KeyDown => k.value },
```

**Collisions.** Every element is a handler (2026-11-30), so these names are fields of every
element, and question 129 makes a field a value writes meet the library's:

- `on`: a switch component's own `on: Bool` must take another name (`lit`). Under question
  134's (B), `on` beside `onclick` reads as one family; there the set is better named `after`.
  `on_removed` is a hook, not an event field, and keeps its name.
- `events`: a calendar's own `events` meets the library's (a list of events that happened to
  it); the calendar names its own `meetings`. `events.graph` is a file, not a field: no clash.
- `latest`: a news component's own `latest` story meets it; name it `newest_story`.
- `previous`: a pager's link to the page before; name it `back`.
- All of them are names inside every element's braces (bare names from the left), so
  `span: { children: [f"{events.len}"] }` reads the span's own; a lint on a bare name that
  hides an outer one catches it.

**What other languages do.** Elm: `init` and `update msg model`, the message an argument and
`model` the value before. Redux: `(state, action) => state`, `@@INIT` dispatched first, an
action of its own kind, which is this `Init`. Erlang: `receive` and a loop with the state.
React's `useReducer(reducer, initial)`: the start is apart from the steps. Rx: `scan(f, seed)`
and `startWith(x)`, the start put into the stream itself.

**Options.**

- **(a) As recommended**: `on`, `latest`, `events`, `previous`, `sends`, `sent`; `Init` first,
  not among `events`.
- **(b) `Init` among `events` too**: one list holds every step, the start included; a count
  is `[c for c: Click in events].len` and `events.len` is never what a reader expects.
- **(c) Keep the 2026-11-30 names** (`receives`, `event`, `received`) with `Init`: the reading
  the designer called a misnomer stays.
- **(d) `after` for the set** in place of `on`: no clash with a switch's `on`; reads less well
  on its own.

**Recommendation: (a)**, with (d) if question 134 goes to (B).

---

**Direction from the designer (2026-12-01):** "ok do event(s) and state(s) for now as a
direction". The names are a pair, singular for this step and plural for every step so far:

| | this step | every step so far |
| --- | --- | --- |
| the event | `event` (`Init` at the start) | `events` (`Init` not counted) |
| the value before it | `state` | `states` (today's `history`) |

`count: match event { Init => 0, Click => state.count + 1 }`. A bare kind in a pattern is
matched as that set (`Init =>`, not `_: Init =>`); a name in a pattern only where the event's
fields are read (`k: KeyDown => k.value`). This replaces the design pass's `on`, `latest`,
`previous` and `history`. Which events a value takes is still question 134; the designer's
options are written there.

**Built** (branch `handler-names`, 2026-12-02; DESIGN_EVENTS 10.3, "Built"): `Init: { id }` and
`event: Init | receive` in `events.graph`; `events`, `state` (`states[0]`) and `states` (the
handler before each of its events, newest first; `states[-1]` at `Init`) in place of
`received` and `history`; `None` no longer in any `receive`, and every `None =>` start arm
`Init =>`. `receive` stays how a handler lists its kinds until question 134 is built. A
program's own field named `state` (the doors) is `status`.

## 136. Identity with no `id`: which definitions are kinds, which places take events, and how an event leaves with no `to` (raised 2026-12-01 by the designer's direction in question 133; DESIGN_EVENTS.md section 10.5)

**What it is.** Today one word gives identity: `id`, a value unique to where it is written.
`Bump: { id }` makes a kind (a set kept apart from every other set with the same fields);
`counter: Counter: { id }` makes one particular counter; `id[k]` makes one row per key; and `to:
counter` reads the counter's `id` to say where an event goes. The designer asked: "Can path be
entirely identity? Like, everything is just nested structs, including the program itself, the
outermost program is a struct which holds a struct and so on. Each of them has names. Can that
handle any event situation you want?" and "What happens if we consider path identity and get
rid of id?" For rows that move between lists: "perhaps we just use id for html and generate it
with some logical handle, and the html lib does the diffs based on that, it's a semantic thing
not an identity thing."

DESIGN_EVENTS 10.5 works this out. Most of it follows directly and is settled there by
recommendation: the program is one struct and every value is at a **place**, a path of names and
keys (`counter.plus`, `todos.rows[4].box`); **braces make, a name reads** (a value's identity is
the place where its braces are written; `children: [counter]` reads the counter made at
`counter`; a copy `{ ..x }` makes); a row made by a `for` is at its place in the list made
(`todos.rows[4]`); the page's diff matches moved rows by HTML's `id` attribute, which the program
makes from a handle it has (`f"todo-{n}"`); identity is not in the value, so `==` compares
values and nothing compares identities. Three parts are real choices, and are this question.

### A. Which definitions are kinds?

**What it is.** Events need kinds: `Add: { title: Str }` and `Rename: { title: Str }` must be two
sets, or a `match` could not tell an `Add` from a `Rename`; `Bump: {}` with nothing to mark it is
every struct. But most named sets must stay "every value that fits": `3` is an `Int32`, a person
aged 30 is an `Adult` (`Adult: Person: { age: >= 18 }`), and `{ x: Int }` written in two places is
one set. With no `id`, something else must say which definitions are kept apart, and CLAUDE.md
rules out reading how a name is spelt.

The designer was told that a kind can be identified by its definition's path, like Haskell's
`data`, which makes a new type per declaration, so `Bump: {}` and `Toggle: {}` would differ with
nothing written. The path is the right identity for a kind, but "every definition is a kind"
does not hold up (option (b) below): some mark is needed to say *which* definitions.

**Examples.**

```graph
// (a) recommended: a kind narrows Kind (Event is the same set)
Kind:   { kind: Path };          // prelude: a value made from a kind carries its path
Event:  Kind;                    // no braces: reads Kind, makes nothing
Bump:   Event: {};               // a kind: kind is Bump
Toggle: Event: {};               // apart from Bump
Add:    Event: { title: Str };
Rename: Event: { title: Str };   // apart from Add, with the same fields
Mark:   Bump: { all: Bool };     // a refinement of Bump, no kind of its own
Metres: Kind: { value: F64 };    // kinds are not only events

// (b) every definition with braces of its own (nothing to their left) is a kind
Bump:   {};                      // a kind, nothing written
origin: { x: 0, y: 0 };          // also a kind: origin == { x: 0, y: 0 } is false
area:   { p: { x: Int }, value: p.x * 2 };   // area.p is a kind
len:    { p: { x: Int }, value: p.x };       // len.p another: (len: { p: a.p }) is empty

// (c) keep `id` for kinds only
Bump:   { id };
counter: Counter: {};            // values by path, as in (a)
```

The rule of (a), exactly: **a definition whose braces narrow exactly the set `Kind` is a kind;
its values carry its path in the field `kind`**. "Exactly `Kind`" is a test on the set, not on a
name: `Event: Kind;` has no braces, so it reads `Kind` and is the same set, and `Bump: Event: {}`
narrows exactly `Kind`. `Mark: Bump: {…}` narrows `Bump`, a smaller set, so it is a refinement,
as `KeyDown: { key: "Enter" }` in an `on` is. The rule is a statement the prelude makes about
what `graphlang.graph` holds, at any depth, reading the program as data (each definition's path,
and what its braces narrow). `kind` is an ordinary field, so a struct walk shows it and `x is
Bump` is a structural test of it; a literal `{}` given where a `Bump` is wanted is narrowed by
`Bump` and becomes one, as with `{ id }` today.

**What other languages do.**

- *Haskell*: `data` and `newtype` make a new type per declaration (nominal); `type` makes an
  alias (the same type); refinements (LiquidHaskell's `{v: Int | v >= 18}`) are predicates over a
  type, structural. The keyword decides.
- *Elm*: custom types (`type Msg = Bump | Toggle`) are nominal; record type aliases (`type alias
  Point = { x : Int }`) are structural, and two aliases of one record are one type.
- *Rust*: every `struct` and `enum` is nominal; there are no anonymous structs, so "`{ x: Int }`
  written twice" cannot happen.
- *OCaml*: records and variants nominal; objects and polymorphic variants structural.
- *TypeScript, CUE*: structural throughout; kinds are told apart by a field written by hand
  (`kind: "click"`, a discriminated union).
- *Go*: a named type is its own; two struct literals with the same fields are one type.

**Options.**

- **(a) A kind narrows `Kind`** (with `Event: Kind`): one prelude set and one rule; every other
  set stays "every value that fits". Costs: `Bump: {}` written without `Event` is every struct
  (a lint when two alternatives of a choice are one set: "narrow `Event`"); a refinement of a kind
  is not a kind (`Mark` above), which is what filters need; a user field named `kind` meets the
  prelude's.
- **(b) Every definition with braces narrowing nothing is a kind** (Haskell's `data` with no
  keyword). Nothing written for `Bump`. But every value written with braces becomes a kind of its
  own: `origin` is not equal to `{ x: 0, y: 0 }`, the anonymous struct sets of two definitions
  (`area.p`, `len.p`) cannot take each other's values, and `{ x: 1, y: 2 } is Point` is false. It
  changes what `==` and `is` mean across the whole language, not only for events.
- **(c) Keep `{ id }` for kinds only.** Smallest change from today; values by path as in (a).
  One word remains whose value depends on where it is written, the primitive the designer asked
  to remove.
- **(d) Every named definition is a kind.** Breaks refinements and number patterns: a person
  made as a `Person` is never an `Adult`, `3` is not an `Int32` unless made as one. Weighed and
  rejected on the identity page (2026-11-30) for the same reasons.

**Recommendation: (a).** It keeps kinds identified by their path, as the designer was told, and
asks one word of the program where a kind is meant (`Event:`), which reads better than `{ id }`
("Bump is an event"). (b) is what "like Haskell's `data`" would mean taken literally, and it
makes every set of the language nominal.


**Decided (designer, 2026-12-04), after the page "Kinds and Tags"
(https://claude.ai/artifact/8it4tdLBo1Jfi8cm65CrrR) and a long conversation:**

- **`#Name: S` marks a statement as a kind.** It is short for `Name: { tag: #here.path }: S`: the
  values carry a field `tag` whose value is the statement's path. `#` marks the statement and is
  not part of the name: uses read `Name`, `TodoEvent.Add`.
- **`#here` is the one compile-time value**, with fields `path`, `line`, `file` (Swift's `#file`,
  `#line`; one reserved word instead of three). Inside braces, `#here.path` is the path of the
  definition whose braces it is written in (`Name: { tag: #here.path }` gives `"Name"`, not
  `"Name.tag"`), so the sugar and the hand-written form agree.
- **A group is a standard nested struct** whose elements are marked one by one; tagged and plain
  fields may sit together; the group itself is no kind ("an event isn't a struct of events"):

```graph
#Quit: {};                         // tag "Quit"
TodoEvent: {
    #Add:    { title: Str },       // tag "TodoEvent.Add"
    #Toggle: {},                   // tag "TodoEvent.Toggle"
    count:   Int32,                // a plain field beside them
};
Other: TodoEvent;                  // an alias: keeps every tag
TickAll: TodoEvent.Toggle: { all: Bool };   // a refinement: keeps Toggle's tag (no #)
```

- Kinds are apart by path (`TodoEvent.Add` and `ChatEvent.Add` never meet); the tag is ordinary
  data (a text), so `==`, `is`, `match` and printing are unchanged; Rust as today (an enum, tags
  constants never stored).
- **Replaces `{ id }` for kinds.** `id` for particular values and rows (`id[k]`, `Id`, `Entity`)
  stays until 136 B and C (parked) and DESIGN_EVENTS 10.5 decide places.
- Designs weighed and not taken: every definition a kind; the holder tags by key; keywords;
  `Enum`/`Tagged` group rules (a prelude rule cannot see the group's own name); `tag X { … }`
  group syntax (the designer: "it should be a standard nested struct with a way to tag each
  element"); `path[self]` (equal values share every path).

### B. Which places take events?

**What it is.** With `id`, only a value with one identity took events: `Counter` (a definition)
had "any identity" and so took nothing, while `counter: Counter: { id }` did. With paths, every
place has an identity, the definition `Counter` included: it is a field of the program like
`counter`. Something must say that `Thermostat` (the definition) is not a thermostat that takes
readings, sends at `Init` and gets a Rust input of its own, while `hall: Thermostat: {}` is.

**Examples.**

```graph
Thermostat: EventHandler: {
    on:    Reading,
    temp:  match latest { _: Init => 20, r: Reading => r.celsius },
    sends: match latest { _: Init => TickRequest: { ms: 60000 }, _ => None },
};
hall:    Thermostat: {};            // makes a thermostat
cellar:  Thermostat: {};            // makes another
spare:   Thermostat;                // reads the definition as a value (the trap)
```

Under (a): `hall` and `cellar` take readings (`In::Hall(Reading)`, `In::Cellar(Reading)`) and
each asks the clock for a tick at `Init`. `Thermostat` is only used to make them, so it takes
nothing. `spare` reads `Thermostat` as a value, so `Thermostat` runs too, as `spare`, and a lint
says "`Thermostat` makes `hall` and `cellar` and is read as a value by `spare`: write
`Thermostat: {}` to make one".

Under (b): `Thermostat` also takes readings (`In::Thermostat(Reading)`) and asks for a tick at
`Init`, which the clock carries out.

**What other languages do.** In Rust and Haskell a type does not run and a value does; the
syntax tells them apart (`struct` and `let`). In React a component (a function) never runs by
itself; `<Counter/>` makes one where it is written. In Erlang a module holds code and `spawn`
makes a process. In Smalltalk a class is an object, and runs as one (option (b)).

**Options.**

- **(a) A place used only to make others is a definition and takes no events.** Making a value
  (`hall: Thermostat: {}`, a copy) reads a place as a mould; showing it, reading its fields or
  naming it (`spare: Thermostat`) reads it as a value. A place takes events when the outside
  reaches it (the browser for what a page shows, Rust for a place whose `on` lists a kind by
  itself), unless it is only used to make others. Costs: whether a
  place runs depends on how others use it (adding `x: Thermostat: {}` elsewhere stops a running
  `Thermostat` that nothing read); the lint above covers the case of both.
- **(b) Every place runs**; the generator drops what nothing reaches. Simplest rule. But every
  definition with an `on` from Rust gets a Rust input, holds state in `App`, and sends what its
  `Init` sends (the tick above), unless the program wraps its definitions in a struct nothing
  reaches.
- **(c) A mark on what runs** (`hall: Running: Thermostat: {}`). Explicit, and close to `{ id }`
  again: one word on each running value, which the designer asked to drop.

**Recommendation: (a).** It is the reading of "dependencies are implied by what fields read"
applied to running: what nothing reads as a value costs nothing and does nothing, as a Rust type
nothing constructs.

### C. How does an event leave the program with no `to`?

**What it is.** `to: pager` read the pager's `id`, so the event knew where it went. A place is not
data a program can hold (no field holds an identity), so `to` cannot name one. Inside the
program, question 134's design A already needs no `to`: the value that cares reads
(`plus.events`, `in dialog.sent`). What is left is the outside: the pager Rust carries alerts to,
the clock, the files, the browser.

**Examples.**

```graph
alarm: EventHandler: {
    on:    Changed: { watched: too_hot },
    sends: match latest {
        Changed: { new: true }  => TooHot,
        Changed: { new: false } => Cooled,
        _                       => None,
    },
};

// (a) a door lists the kinds it carries out, from any place that takes events
pager: Outside: { on: TooHot | Cooled };            // Rust: fn pager(&mut self, e: Pager)

// (b) a door lists the places it reads
pager: Outside: { on: in alarm.sent };

// (c) no door: everything a running place sends goes to Rust, one method per place
//     Rust: fn alarm(&mut self, e: AlarmSends)

// (d) `to` kept for the outside only: a name read in `to` gives its place, not its value
TooHot: { to: pager }
```

Under (a) the library's doors are written the same way: `browser: Outside: { on: Patch }`,
`clock: Outside: { on: TickRequest }`, `files: Outside: { on: Read | Write }`. A reply (a `Tick`,
a file's contents) comes back into the events of the place that sent the request; the host is
given its path, as `In` names it.

**What other languages do.** Elm's ports: an outgoing port is named once (`port pager : Msg ->
Cmd msg`) and any part of the program may send through it; JavaScript subscribes to the port
((a)). Cycle.js: `main` returns its sinks, one stream per driver (`{ DOM, HTTP }`), and each
driver reads its own ((b)). Erlang: `Pager ! too_hot` names the receiving process ((d)). Rust: a
`Sender` per service handed to whoever sends.

**Options.**

- **(a) A door takes kinds.** `on` reads the same on both sides of the program's edge: what
  comes to a place from the other side (into a place inside, what Rust or the browser hands in;
  into a door, what the program's places send). One door per service, as Rust passes one channel
  per service; the library's doors need no list of the program's places. Cost: every `TooHot`
  any place sends goes to the pager; a program with two pagers gives them two kinds.
- **(b) A door reads places.** Most explicit; the library's doors (`clock`, `files`) cannot list
  the program's places, so they would need (a) anyway.
- **(c) No doors.** Nothing written, but every event any place sends becomes a Rust method,
  including ones only read inside (a dialog's `Confirmed`), and the program no longer says where
  its alerts go.
- **(d) Keep `to` for the outside.** Reads as today, but `to: pager` would give the pager's place
  where every other read gives a value: a rule for one field.

**Recommendation: (a).** One way to make an event (`sends`), one way to connect it (reading),
and the edge of the program said once per service.

**What follows from the recommendations together.** `id`, `id[k]`, `Id`, `Entity`, `to` and the
`target` of browser events go; `E-ID-KEY` and the depth rule of the book's Identity page go;
the book's Identity, Sameness and brands, and Handlers and topics pages are rewritten. Rust's
`In` is by path, a kind is a struct named from its path, a door is one `Outputs` method. Costs
common to every option: renaming or moving where a value is made changes its path (Rust that
uses the old `In` stops compiling; saved state needs a map from old paths to new), as today's
`id` paths already do.

## 137. What is an f-string: a finished text, or a template that keeps its holes? (raised and decided by the designer, 2026-12-01)

**What it is.** Today `f"<b>{name}</b>"` fills its holes at once and is a `Str` (a set of texts
when a hole is not known while compiling). A second literal, `t"<b>{name}</b>"`, keeps the
holes apart as `Template`/`Html: { text: "<b>{}</b>", with: [name] }`, so that `Html` can
escape a text hole and put an `Html` hole in as it is. Two literals for one idea, and the
template's fields (`text`, `with`) read like an element's own text next to `inner`.

**The designer's words:** "An f string shouldn't fill its holes immediately, it should turn
into a Template: {value: Str, template: Str, values: []} or something. You know, it should
follow the language. Or, it should be a leaf type - like int32 or something. A compile time
template should be the same as a runtime template. A template known at compile time turns
into a Str that you actually have a value to. A runtime one is a Str which you don't know the
value yet." Then, on the recommendation below: "yes do that template thing".

**Options.** (a) An f-string is a struct `Template: { template: Str, values: List, value: Str }`:
`value` is its finished text, a set like any value (one text when every hole is known, the
texts it can be otherwise); where a `Str` is wanted it gives its `value` (its `display`, as
`Template` already says); `Html` reads `template` and `values` to escape each hole by its kind,
so `t"…"` goes and `Html: f"…"` is safe. (b) A leaf, a `Str` like `Int32` is a number: simpler,
but the holes are gone, so `Html` could not escape them and `t"…"` would stay as a second kind.

**Decided: (a).** One template literal. `t"…"` is removed (a rename to `f"…"` everywhere).
`Template`'s fields are `template`, `values` and `value`; `Html` is a `Template` whose `html`
fills each hole as HTML does. An element's markup is written with it:
`Html: f"<{element}{attrs}>{inner}</{element}>"`. In Rust, a template only its `value` is read
of is `format!`; one `Html` reads keeps its parts (pay for what you use).

**Built** (branch `fstring-template`, with questions 138 and 139): `f"…"` is `Template: {
template, values }`, a `Str` (no member `value`: its finished text is the template itself,
`text` within); `t"…"` is gone; `Html: { content_type, template, values, html }` reads a
template's parts and is no `Str`; `Element` and `VoidElement` are written `Html: f"<{e.element}
…>{…}</{e.element}>"`. In Rust a template read as a text is `format!`; an `Html` keeps its parts.
DESIGN_TYPES §7, "Choices taken while building `fstring-template`".

## 138. Where a text is wanted, what is a template? And is HTML a text? (raised 2026-12-01 building question 137 on branch `fstring-template`; decided by the designer the same day with question 139: a template *is* a `Str`, `Html` is no `Str`; built, see the end)

**What it is.** Question 137 made `f"…"` a struct, `Template: { template, values, value }`,
which "where a `Str` is wanted gives its `value`", and `Html` "a `Template` whose `html` fills
each hole as HTML does". Building it raised two things the decision does not settle.

1. *How the language says "where a text is wanted".* The language had no such rule: a value
   is a text, a number, a list or a struct, and a struct is never in `Str`. Yet `f"…"` is
   read as a text everywhere today: `label: Str: f"{n} of {total}"`, `match f"{a}{b}" { "" =>
   … }`, `f"{p}{Str}" is set` (the lexer, thousands of times), `f"…".len`, `f"…" == "x"`,
   `(join: { parts: [f"…", …] })`, a field `body: f"Hello {name}"` that the HTML library
   matches with `words: Str`.
2. *Whether an `Html` is a text.* If every `Template` is a text and `Html` narrows `Template`,
   an element is a text: `nodes_of`'s arm `words: Str => [words]` would take a `p` for a text
   node and escape its markup, and `joined_texts` would glue an element to the text beside it.
   And if an element is made with `f"…"` it has `Template`'s field `value`, which meets the
   element's own `value`: the attribute of `input: { value: name }`, `option`, `progress`, a
   daisyUI `range`'s `value: 0`. The attribute would be lost, or the element would have none.

**What other languages do.** Python's t-strings (3.14) make a `Template` that is *not* a `str`:
it has no `__str__` that fills it, and a library fills it explicitly. JavaScript's template
literal is a string, and a *tagged* one (`html\`…\``) hands the parts to a function instead.
Rust's `format_args!` is an `Arguments` value that is `Display` but not a `String`. Swift
decides by the type wanted (`ExpressibleByStringInterpolation`): the same literal builds a
`String` or a type of the program's.

**Options for 1.**

- **(a) A template is a text.** The evaluator knows a value made with `Template` (by the
  library's provided `value` it holds, as it knows a list by `Empty` and `Cons`), and wherever a
  text is told apart from other values it is its `value`: a set of texts it is asked to be in
  or met with (a field's set, a `match` arm, `is`, `[Str; _]`), the comparisons, a field it
  does not have itself (`len`, `chars`, …), a hole of another template, what is shown of it,
  and what Rust is given. A set of structs (`{ template: Str }`, `Html`) has it as the struct
  it is. No field name is a rule, and an `f"…"` read only as a text is exactly what it was.
- **(b) Any struct with a `display` is a text where a text is wanted.** Wider: `money ==
  "3.00 EUR"` would hold, and every element (whose `display` is its `html`) would be a text.
- **(c) Nothing new: write `.value`.** No rule, but every `f"…"` read as a text changes
  (hundreds in the library and the examples), and question 137 says it gives its `value`.
- **(d) Decide by the set wanted, as Swift does.** The language has no such inference from
  where a literal is used.

**Options for 2.**

- **(i) `Html` has a template's parts, and is no `Template` of its own.** `Html: { content_type,
  template, values, html, display: html }`. `Html: f"…"` is both an `Html` and a `Template`;
  a template that gives a `display` of its own is written as that display and is not a text
  (HTML is not a text; its text is its `html`). An element or a component gives its parts as
  fields, `Element: e: Html: { element: Str, template: "<{}{}>{}</{}>", values: […] }`, as
  today with the new names, so its fields stay its attributes.
- **(ii) Call `Template`'s finished text something no element or component uses** (not
  `value`), so that an element can be `Html: f"<{element}{attrs}>{…}</{element}>"`. Keeps the
  element written as 137 shows, but renames a field 137 named.
- **(iii) `Html: Template: { value: never, … }`.** A struct with an empty field is empty, so
  every `Html` would have no value.

**Recommended at first: (a) and (i)**, and (a) was built: a template given where a text is
wanted became its `value`. The designer turned that down on review (below).

**Decided (designer, 2026-12-01, with question 139), and built.**

- *1:* none of (a) to (d). **A template is a `Str`.** `Str`'s set holds templates, and a
  template compares, matches, hashes and is shown by its finished text, so nothing is
  converted: narrowing a template by a set of texts gives the template back with its text
  narrowed (or no value), never a plain text. Native steps on texts read its finished text.
- *2:* **`Html` is no `Str`**: `Html: { content_type, template, values, html }` is markup. A
  struct set narrowed by a template takes the template's `template` and `values`, so
  `Html: f"…"` is an `Html` and no template; `words: Str` arms never take it, with no special
  case (the "own `display`" exception of (i) is gone).
- *3:* **`Template` has no member `value`** (question 139: no result field by convention);
  its finished text is the template itself, `text` within. So an element can be written
  `Html: f"<{e.element}…>{…}</{e.element}>"`, and an element's `value` attribute is its own.

Built on `fstring-template`: DESIGN_TYPES §7, "Choices taken while building
`fstring-template`"; the lexer and the parser measured in IMPLEMENTATION_LOG, 2026-12-01,
"f-strings are templates".

## 139. One read, the member at a key: `x.name` and `x[key]`, with computations as members given by a rule (raised and decided by the designer, 2026-12-01)

**What it is.** Getting something out of a value had four forms: a field (`s.len`), an index
(`xs[0]`), narrowing a struct with givens and reading a result field by convention
(`(replace: { text, this: "_", with: "-" }).value`), and operators that stand for the third
(`a + b` narrows `a.add` and reads `.value`). The third uses `:`, which should only narrow, to
pass inputs, and names its result `value` by habit; it clashed with an element's own `value`
and pushed f-strings towards an implicit conversion.

**Decided** (designer: "The [] syntax is approved and i think its very cool how it reads. It
makes so much sense."):

- **One read: the member of a value at a key.** `x.name` is that read with the key written as
  a name; `x[k]` is the same read with the key worked out (any value). `x["title"]` is
  `x.title`.
- **A value's members are given one by one (`title: "milk"`) or by a rule over a set of keys**,
  the form name-pattern fields already have, with any set as the keys:
  `{ k: BODY for k in S }`. Reading `[x]` of it, with `x` in `S`, is `BODY` with `k` standing
  for `x`.
- **A computation with inputs is such a member**: `double: { n: n * 2 for n in Int }`,
  `double[4]`; a type-class field with an input is one on the value:
  `Money: m: { plus: { other: Money: { cents: m.cents + other.cents } for other in Money } }`,
  `a.plus[b]`. Several inputs: the key is a struct, `text.replace[{ this: "_", with: "-" }]`.
- **Every operator stands for one such read**, as the operator table says which field:
  `a + b` is `a.add[b]`, `a ?? b` is `a.or[b]`.
- **`:` only narrows.** No result field named `value` by convention; no implicit unwrapping.

**Recommended, for the build:** a key no rule covers gives `None` (so `??` reads lists, maps and
structs alike; a literal name nothing defines keeps a lint); two rules covering one key meet,
as a field written twice does; a set as the key gives the set of members (lifting); a rule's
members are kept per key (a memo table, `build.memoize`); in Rust a member at a literal name is
a struct field, a rule over positions an index, a rule over inputs a `fn` or method
(`text.replace(this, with)`). Migration: every `(x: { … }).value` in the library, book and
programs becomes `x[{ … }]` or `x.op[…]`; library results named otherwise (`parts`,
`text_after`) become the member itself.

**Built (branch `member-reads`, 2026-12-02), phase 1, the evaluator:** a rule over any set
of keys that is not walked (numbers, a struct set such as `Money`, tags); `x[k]` at any key
reads the member its rules give (`double[4]`, `a.plus[b]`, `joined[{ parts, by }]`); a key no
rule is about gives `None`, and a literal name nothing gives keeps its error; two rules meet;
a set of keys gives the set of members; each rule keeps its members per key, so `fib[90]`
works out 91 members. Lists are untouched. A rule read at a key given by Rust lowers to Rust
inline where it does not read itself (`twice: { n: Int32, d: double[n] }` is `self.inputs.n
as i64 * 2`). Book page "Members at a key"; DESIGN_TYPES §7. Left: the library's
`(x: { … }).value` reads and the operators as `a.add[b]` (TODO), and the point below.

**What Rust type a member that reads itself gives** (raised by the build, 2026-12-02; decided
the same day, below). *What it is:* `fib: { n: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n -
2] } for n in Nat }` read at `n` given by Rust (`nth: { n: UInt8, v: fib[n] }`) must become a
Rust `fn fib(n: u8) -> ?`. The evaluator can make the `fn` the way it makes one for a struct
that combines with itself (`self_call`: a template, its recursive reads `Term::Call`s), but
it needs the set of the answer before the body is worked out, since the body reads its own
answer. Worked out from the body, `fib`'s answers are `0 | 1 | (answer + answer)`: a set
only induction says is `Nat`, and no Rust integer holds every `Nat`. *Other languages:*
Rust, Haskell and OCaml ask for (or infer by unification) the type of a recursive
function, and overflow is the program's own problem (`u64` wraps or panics); Lean and
Agda ask for the type and prove termination. *Options:* (a) the rule says the set of its
members, `{ n: UInt64: match n { … } for n in Nat }`, as a field that combines with itself
says its set; a member outside it (`fib[94]`) has no value, as any narrowing; the read is
refused until the set is said, with that help. (b) infer the set by iterating to a fixed
point over sizes, widening to the next Rust integer: no program text, but the set changes
silently with the body, and `Nat` has no Rust type to end in. (c) lower to `BigUint`:
always right, slow, and pays for what most programs do not use. *Recommendation:* (a): it
is what a field already does, no magic, and the Rust is the `fn` a Rust programmer would
write (`fn fib(n: u8) -> u64`, with the overflow check the set implies). Memoizing that
`fn` in Rust (a `HashMap` kept beside it) is then where the program says so
(`build.memoize`), never by default.

**Decided (coordinator, 2026-12-02, under the designer's "take every recommended path"): (a).**
A rule that reads its own members states the set of its members, as a field already does:
`fib: { n: UInt64: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] } for n in Nat }`.
Its Rust is a `fn`, memoized only where the program says so (`build.memoize`), as a struct
that combines with itself is.

**Built (branch `member-reads-2`, 2026-12-02), phase 2 step 1.** `fib[n]` with `n` from Rust
(`nth: { n: UInt8, number: fib[n] }`) is `fn fib(n: u8, answers: &mut HashMap<u8, u64>) ->
u64`, and `nth`'s `number` is `self.fib(self.inputs.n)` (target `rule_answers.rs`, written by
hand first; an agreement test runs it against the evaluator with `Memoized` and
`Recomputed`). The set the rule states is worked out as a field's is (`declare`: `match` is
`_`); the `fn`'s key is the set of the key it is first read at, narrowed to the rule's keys.
At a set of keys (`fib[Nat]`) the member is the set stated. A rule that reads itself and
states no set is refused there (`E-RULE`, with the form to write); before, that was
`E-UNSUPPORTED`. A read inside the `fn` at a key outside that first set (`fib[n + 1]`) is
still `E-UNSUPPORTED`.

**Open, for phase 2 step 2: what operators as member reads mean where 139 does not say**
(raised by the build, 2026-12-02; the designer's call, since (1) reverses option G).
*What it is:* "`a + b` is `a.add[b]`" reads only the left value's member. Three things follow
that today's operators do differently.

1. *The right side.* Today either side may answer (question 47, option G):
   `2 * trip` works because `Quantity`'s `mul` has an arm `[n: Number, a: Quantity]`, and an
   `F64`'s operators answer for a number on its left. A member of the right value cannot tell
   that it is on the right. *Other languages:* Rust writes `impl Mul<Quantity> for f64` in
   the right type's crate (an impl for the left type); Python asks `a.__mul__(b)`, then
   `b.__rmul__(a)`; Swift writes `static func * (lhs: Double, rhs: Vec2)` in either type's
   extension (both sides given, as today); Haskell's `Num` has one type on both sides.
   *Options:* (a) the left side only; the prelude says numbers' `mul` at a key that is no
   number is the key's own `mul` at the number (scaling commutes), and numbers' members over
   `F64 | F32` keys for floats; option G's "two answers, either of them" goes. (b) A
   reflected member named by the operator table (`rmul`), as Python. (c) Keep both sides
   given (`{ left, right }` as the key, Swift's form), which is not `a.add[b]`.
   *Recommendation:* (a).
2. *A key the operator's rules are not about.* A read there gives `None`, so `trip + 2`
   would be `None` where today it does not build ("neither side's `add` has a value").
   *Options:* (a) an operator whose left value has no member at the right value has no
   value, with today's error; (b) `None`, as any read. *Recommendation:* (a).
3. *`??` as `a.or[b]`.* Every value, structs included, would need a member `or`, and the
   prelude has no way yet to give every struct a member. *Recommendation:* keep `??` as the
   prelude's `otherwise` until that is settled.

Not begun: the rewrite (the prelude's operator structs, `Operator` and the families,
`EqualByFields`, units, `Money`, `Vec2`, about 40 test programs and 8 book pages) waits on
these.

**Decided by the designer (2026-12-02): (1) is option C of the three directions shown to the
designer: one table per operator, keyed by both sides** ("yes C is what I wanted"). `a * b`
is `mul[{ left: a, right: b }]`; `mul` is one member of the prelude, and any library adds rules
to it for the pairs of sets it knows (`Quantity` adds `{ left: Number, right: Quantity }`, so
`2 * trip` and `1 / trip` work). Neither side is favoured; two rules covering the same pair meet
(today's option G, "both answer, so they must agree"). A pair no rule covers is today's error.
The directions not taken: A, the left side only (`a.mul[b]`; `1 / trip` cannot be written), and
B, Python's reflected `rmul`. In Rust each rule is one `impl Mul<Rhs> for Lhs`. The same
mechanism, a library adding rules to a table another library owns, is what `htmx.graph` needs
for `html.graph`'s attributes. (2) and (3) take their recommendations. How a rule is written is
question 143.

**Built (branch `operators-c`, 2026-12-02): option C.** `a * b` is the member of the
prelude's table at the pair, `operators.mul[{ left: a, right: b }]`; `-x` is `operators.neg[{ right: x }]` (a struct key, so that a text is never read as a field's name);
`==` reads `operators.eq`, `<` and the others `operators.cmp`. What the build decided where C
did not say:

- **Where the tables are.** A library adds a rule with a statement about the table, and a
  statement about a name another file writes is a path (`a.b: X`): a plain `mul: …` in a file
  makes a new name that hides the prelude's (book, "Where a name is looked for"). A path needs
  a name to start at, and the root (`graphlang.graph`) has none, so the tables are fields of
  the prelude's `operators`, beside how each operator is written: `operators.mul: { pair: …
  for pair in { left: Number, right: Quantity } };`. `Fixity.field` names the table.
- **How statements in different files meet.** They did not: a path at the top of a file
  narrowed only a name of its own file, and one from an included name was only checked. Now a
  path narrows the name it starts at, found as any name is (the file's, an included file's, or
  the prelude's), for the whole program: one rule for every name, not one for operators
  (`eval.rs`, `compute_def`; book, "Conditions"). A library name is given the piece lazily, met
  where its field is read. `htmx.graph` adding attributes to `html.graph` is the same
  statement: `Element.hx_post: Str;` adds a typed attribute to every element; for a rule over
  names (`PatternAttributes`), `html.graph` would keep its rules in a struct with a field to
  write a path to, as `operators` holds the tables.
- **The prelude's rules** are over `NumberPair`, `FloatPair` (floats, IEEE's, written as
  before), `SameKindPair` and `IdPair`. Those over numbers, texts, Bools, lists and ids are the
  language's own, answered by the evaluator as before; a rule a file adds about such a pair is
  met with that answer (`+ - * / %` and `==`). No value has operator fields any more:
  `number_operators`, `text_operators`, `bool_operators`, `list_operators`, `id_operators`,
  `float_operators` and `Operator` are gone, `F64` and `F32` hold only `id` and `holds`, a
  field named `add` is data (`notation` is `repr`, `display`, `suffix`), and `2.mul` no longer
  reads.
- **The families** (`Addable` … `Comparable`) are sets by their `has`: a value is in one when
  the table has a member at the value on both sides (question 47's "sets that have an arm in
  `add`"). `EqualByFields` and `OrderedByFields` are question 146: a program writes the rule,
  reading the prelude's `equal_by_fields` and `ordered_by_fields`.
- **Not changed:** `:` and `|` still read a set's own `both` and `either` (`Within`,
  `Congruent`; DESIGN_TYPES §2); `??` is still `otherwise`. **Rust:** a struct's operators were
  already worked out when compiling and inlined, so the generated Rust is byte-identical; a
  rule read at a pair given whole by Rust as one `impl Mul<Rhs> for Lhs` is not built (TODO).

**Correction to 136 C (designer, 2026-12-02): `to` stays.** The designer never asked to remove
`to`; the design pass inferred it from "no `id`". With identity by path, `to: counter` still
works: it reads the value `counter`, and the runtime sends to the place where that value is
made. 136 C is therefore not a question of replacing `to`, only of whether an event with no
`to` goes anywhere by default.

**Decided by the designer (2026-12-02):** question 134, option 3 ("Lets do match for events"):
a value takes the events whose kinds its `match event` names, worked out by the compiler, and
nothing lists them a second time; a bare name in an event `match` that names no kind is an
error. Question 136 C, (b): an event sent with no `to` goes out to Rust (one method per kind),
as today; `TooHot: { to: pager }` goes to the pager.

## 140. The outside world: a request out, a stream of events back (raised and decided by the designer, 2026-12-02; built 2026-12-04, branch `outside-world`, see 165)

**Decided** ("Shouldn't all files arrive the same way, as a stream, and an init or a failure
event, or a state machine or something" / "Ya we should do that"): every interaction with the
outside world (files, the clock, the network, processes) is a request the program sends and a
stream of events back to the value that asked, ending in success or `Failed`. A read never
has an effect: no member read opens a file.

- Reading a file: `sends: files.read[{ path: "settings.toml" }]`; the file answers `Opened: { size }`,
  `Chunk: { text }` (or `Line: { text }`), then `Ended`, or `Failed: { reason: NotFound | Denied | … }`
  at any point. The value folds them with `match event`, as any handler does.
- The library writes the common folds in the language (`whole_text`, `lines`), each a small state
  machine ending in `Loaded` or `Missing`.
- Writing mirrors it: `files.write[{ path, text }]` answers `Written` or `Failed`.
- In Rust the lowering follows what the fold keeps: the whole text is `fs::read_to_string`; a
  count over lines a `BufReader` loop in constant memory.

**Recommended, for holding a file open** (asked the same day): a one-shot request opens the
file, streams it and closes it after `Ended` or `Failed`, as conduit's `sourceFile` does. A file
held open (a log appended to, a file tailed, a socket) is a value with an identity in the
program, `log: OpenFile: { path: "app.log", mode: Append }`: the runtime opens it when the value
is made and closes it when the value stops being part of the program (a row deleted, a page
gone), as Haskell's `withFile`/`bracket` and Rust's `Drop` tie a handle to a scope. Writes go
to it by path, `Write: { text, to: log }`; it answers `Opened`, `Written` and `Failed`; an
explicit `Close: { to: log }` ends it early.

**Decided as well (designer, 2026-12-02): nothing from outside is read freely**, environment
variables and arguments included ("we should accurately express the world and be like
haskell"; Haskell's `getArgs` and `lookupEnv` are `IO`). Every value the outside world gives is
asked for and arrives as events: `sends: env.get[{ name: "HOME" }]` answers `Found: { value }`
or `Missing`; `args.get` answers with the arguments. No snapshot rule, no free member read of
the world; the language says exactly what the world does (the environment can change while the
program runs, as `setenv` makes it).

**Built** (branch `outside-world`, 2026-12-04). `events.graph`, "the outside world": `files`
(`read`, `read_lines`, `write`), `env` (`get`) and `args` (`get`) are values outside the program
with rules for their requests; the answers are the library's kinds; `FileText`, `FileLines`
and `OpenFile` are folds and a held file written in the language. The host's side is
`graph_compiler::book::world` (`World::answer`), used by `cargo graph run` (real files beside the
program, the terminal's environment, the arguments after the file) and a notebook's page (its
tabs only; it writes nothing and has no environment). The Rust of `FileLines` is generated
(target `events/lines.rs`, agreeing with the evaluator). The names chosen, and what is left:
question 165; TODO, "The outside world".

## 141. When is the program subscribed to a changing part of the world? (raised and decided by the designer, 2026-12-02; built 2026-12-04, branch `outside-world`, see 165)

**What it is.** Under question 140 nothing from outside arrives unless asked for. A one-shot
request (`env.get`, `files.read`) gives its answer and ends. Wanting the changes of something
(an environment variable, a file, the clock) is a long-lived request, and the question is
when it starts and stops: the designer asked whether a UI that no longer shows a changing value
stops the events being delivered.

**Decided** (designer: "Yes" to the recommendation): **a subscription is a value with an
identity, live exactly while it is part of the running program**, as a held-open file is
(question 140):

```
home: EnvWatch: { name: "HOME" };    // while this value exists, its changes arrive as events
panel: match settings_open {
    true  => SettingsPanel: { home: EnvWatch: { name: "HOME" }, … },
    false => None,
};
```

- The runtime subscribes when the value appears and unsubscribes when it stops being part of
  the program (the panel's `match` gives `None`); appearing again makes a new subscription.
- "Not shown" is not "gone": a value that exists keeps its subscription whether or not a page
  shows it; to stop the events, the program makes the value conditional, so what is
  subscribed is visible in the program's structure.
- The optimizer may drop a subscription whose events nothing reads (no observable effect), as
  the keep policy drops history nobody reads.
- Elm recomputes `subscriptions : Model -> Sub Msg` and diffs them; React subscribes in an
  effect and unsubscribes on unmount; reflex's `widgetHold` tears a replaced widget's
  subscriptions down. This is the same, with the program's structure deciding.

**Built** (branch `outside-world`, 2026-12-04): `EnvWatch` subscribes at its first look
(`WatchEnv`) and writes `closing: Close: { to: env }`, which the runtime sends from it when a walk
of the program no longer reaches it (`events.rs`, `Stepping::closing`); `OpenFile` the same for
a file. How the closing is said, and a value that comes back at the same place: question 165,
B and C. The optimizer's dropping of a subscription nobody reads is not built.

## 142. What tells two watches apart: can an arm test a change's `watched`? (raised 2026-12-02 on branch `events-cleanup`; recommendation (a) taken by the coordinator's brief; not built yet, see the end)

**What it is.** A handler watches a value by naming a `Changed` in an arm of its `match event`
(question 134):

```graph
hot:  hall.reading > limit;
cold: hall.reading < 10f64;
watch: EventHandler: { id, send: match event {
    Changed: { watched: hot, new: true }  => Alarm: { to: alarms, text: "too hot" },
    Changed: { watched: cold, new: true } => Alarm: { to: alarms, text: "too cold" },
    _ => None,
} };
```

The runtime looks at `hot` and `cold` after each event, and when one is not what it was it adds
`Changed: { watched, old, new }` to `watch`'s `events`. The arm must take the changes of *its* value
only. Today (branch `events-by-match`) an arm tests every field the watch writes **but `watched`**:
`watched` says which value is watched and is no test. That is a rule for one field, which the
language does not otherwise have. Testing `watched` like any field was tried and fails twice:

- **A step seen again later.** A change's `watched` is the value as it was at its step (`true`). A
  copy of the handler one step ago (`state`, `states[k]`) works its fields out again with that
  old change, and `watched: hot` is then compared with `hot` *now*: once `hot` has moved on, no arm
  fits the old step ("stale step" errors).
- **When compiling.** With no event given (`cargo graph lint`, the generator), the compiler must
  see that the arm covers every change the handler takes. Both sides are "the value of `hot`",
  but values do not carry where they came from: `hot` read for the change and `hot` read in the
  arm are two unknowns of one set (`Closed | Open` and `Closed | Open`), and nothing says they
  are equal. Even made equal by construction (the change made from the watch's own braces, so
  that its `watched` is the watch's statement), the evaluator works one field out once per way of
  reading (plain, for Rust, sets only), and the two reads came out as two different choices of
  terms, so the test stayed one decided while running and the `match` did not cover.

And by value alone two watches cannot be told apart at all: when `hot` and `cold` are both
`false`, a change of `cold` *is* a `Changed` whose `watched` equals `hot`. That is why two watches
today must each narrow a field of their own (`which: "a"`) or the program does not build
(`E-EVENT-KIND`). The question is what the identity of a watch is, so that an arm can test it
like any other field, soundly, both while running and while compiling.

**What other languages do.**

- **Elm**: a subscription names the message it produces: `Time.every 1000 Tick`,
  `onResize Resized`. Two subscriptions produce two constructors, and `update` matches the
  constructor: which subscription a message came from is its kind, chosen by the program.
- **Vue / MobX**: `watch(source, callback)`, `reaction(() => expr, effect)`: each watch is
  registered with its own callback, so there is nothing to tell apart; the callback is the
  identity.
- **React**: `useEffect(effect, [deps])`: each effect is its own registration, by position in
  the component.
- **reflex (FRP)**: `updated dyn` is an event stream of its own; two dynamics give two streams,
  merged with tags the program picks (`leftmost [A <$ e1, B <$ e2]`).

In each, which watch a change came from is decided when the program is written (a constructor,
a callback, a stream), never by comparing the watched values.

**Options.**

- **(a) Each watch is a kind of its own, named by the program.** The program writes the kind of
  change it watches for, and arms name it as they name any kind:

  ```graph
  HotChanged:  Changed: { watched: hall.reading > limit };
  ColdChanged: Changed: { watched: hall.reading < 10f64 };
  watch: EventHandler: { id, send: match event {
      HotChanged: { new: true }  => Alarm: { to: alarms, text: "too hot" },
      ColdChanged: { new: true } => Alarm: { to: alarms, text: "too cold" },
      _ => None,
  } };
  ```

  The runtime makes each change as a value of its kind (`HotChanged: { old, new }`), so its `watched`
  is the kind's own statement, a statement the change shares with the set, which holds for it
  as for any value made from a definition: nothing is compared by value. Two watches are two
  kinds, told apart as `Click` and `Input` are, while running and while compiling alike; the
  generator already gives each watch its own path (`L::watching`). Costs: kinds must be told
  apart by something other than their fields (question 136 A: by path; or, before that,
  `Changed: { id: Id, … }` with each watch kind writing its own `id`); every watch is rewritten
  (some 130 places in 38 files: the State chapter, the events notebooks, the programs on
  events, `html.graph`'s page, whose parts are one kind, `PartChanged`, told apart by their `at`
  as now); generated Rust changes (a variant per watch kind).
- **(b) `watched` holds the watched place: read, it is the value there now.** A change is a value of
  its watch (`{ ..watch, old, new }`): its `watched` is the watch's statement, read where the watch
  is written, so it is always the watched value now, and `old`/`new` carry the step. Testing
  `watched: hot` is then testing `hot == hot`, true at every step, old ones too. Keeps the syntax
  decided in question 134, and is what the generator does (its change has no `watched`; the arm's is
  decided by which watch delivered it). Costs: two watches whose values can be equal are still
  told apart by nothing (the `which` field and `E-EVENT-KIND` stay); when compiling, the
  evaluator must know the two reads are one value, which it does not (above), so either every
  watch arm needs a `_` arm beside it, or the evaluator learns that a field read through the
  same statement of the same value is one value in every way of reading (a deep change to its
  memo, which keeps a field per way of reading).
- **(c) Keep today's rule**: `watched` names the value watched and is no test. Cheap; a special case
  for one field, which `CLAUDE.md` forbids.
- **(d) A field of its own for every watch** (`Changed: { watched: hot, which: "hot" }`), required
  always, and `watched` left out of the change. The name tells the watches apart; `watched` stays a field
  the arm writes and does not test, so (c)'s special case stays.

**Recommendation: (a).** It is the only option where which watch a change belongs to is decided
when the program is written, by the one rule every kind of event already follows, and the
evaluator and the generator agree on it without comparing values; it is what Elm does. (b)
keeps the syntax but cannot tell two equal watched values apart and needs the evaluator to see
one value through two ways of reading. Taken (the coordinator's brief: take the recommendation
and continue).

**Not built yet** (branch `events-cleanup`): (a) changes generated Rust (a variant per watch
kind), which that branch had to keep byte-identical, rewrites every watch, and wants question
136 A first (kinds told apart by path), so it is a branch of its own (TODO, "What a value
takes"). Until then today's rule (c) stays, written where it is used (`matching.rs`,
`within_set` and `pat_set`; `events::watch_in_pattern`). Tried on that branch and taken back:
the compiling half of (b) in the evaluator (what a watcher takes made from the watch's braces,
`events::heard_kinds`, and `watched` tested like any field): `a_watcher_takes_its_changes_and_init_when_compiled`
does not cover, `watched` of the step and `watched` of the arm being two choices of terms; reading the
watched value without the clean way of reading `heard_kinds` uses (`Ev::save`) made them one
term there, and broke `the_tree_of_a_handler_writes_its_earlier_steps_self` (`hall.reading`
read inside a copy one step ago).

## 143. How a rule is written: where its key, the key's set and its value's set go (raised by the designer, 2026-12-02; decided (d))

*What it is.* A rule says what a struct's member is at every key of a set (question 139). Today it
is written as a comprehension, `{ KEY: VALUE for KEY in SET }`, and a value's set goes before the
value: `fib: { n: UInt64: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] } for n in Nat }`.
The key is written twice (`n:` and `for n`), and whether `{ k: e for k in S }` is a rule or a
struct of fields depends on whether `S` can be listed. The designer asked to explore other forms,
starting from `{ value: n * q.value, unit: q.unit } for n: Quantity in Number`.

The same three examples in each form: `double`, `fib` (its value's set stated, as 139 requires
of a rule that reads itself), and one of question 139's operator rules (option C).

(a) Today: `double: { n: n * 2 for n in Int }`;
`mul: { p: Quantity: { value: p.left * p.right.value, unit: p.right.unit } for p in { left: Number, right: Quantity } }`.
One form for comprehensions and rules (Python's dict comprehension). The key repeats.

(b) The designer's sketch, the value's set on the binder: `fib: { match n { … } for n: UInt64 in Nat }`.
No repeated key. But everywhere else `x: T` says `x` is a `T`; here `n: UInt64` would say the
member at `n` is a `UInt64`, while `n` itself is a `Nat`.

(c) The key's set on the binder with `:`, the value's set before the value:
`fib: { UInt64: match n { … } for n: Nat }`. `n: Nat` reads as everywhere else. `for x in xs`
stays the walk of a list, `for n: S` is a rule over a set, so the two are told apart by what is
written, not by whether `S` can be listed.

(d) The key as a pattern in brackets, the way it is read: `fib: { [n: Nat]: UInt64: match n { … } }`,
or as one statement, `fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] };`.
The definition looks like the read (`fib[n]`); the key is a pattern as in a `match` arm, so a pair
key names its parts: `mul[{ left: a: Number, right: b: Quantity }]: Quantity: { value: a * b.value, unit: b.unit };`.
A library adding a rule to `mul` (option C) is one more statement about `mul[…]`, meeting the
others as any two statements about one field meet. TypeScript's index signatures
(`{ [k: string]: number }`) and Julia's methods (`*(a::Number, b::Quantity) = …`) look like this.
Two statements whose keys overlap must agree, so a base case and a general case need disjoint
keys (`fib[n: Nat: >= 2]`) or one `match`.
The set before the value is the language's ordinary chain (Narrowing: "the wider set comes
first", as `level: Int32: >= 0;`), and since statements combine, the set may stand alone as a
signature, Haskell's split: `fib[n: Nat]: UInt64;` and `fib[n: Nat]: match n { … };`.

(e) Arms, as a `match` over the key: `fib: { 0 => 0, 1 => 1, n: Nat => fib[n - 1] + fib[n - 2] }`.
Piecewise rules need no inner `match`; arms are tried in order as in `match`. Scala's
`{ case 0 => 0; case n => … }` and Haskell's equations look like this. Where the value's set goes
needs a place (`fib: UInt64 { … }`?), and arms in different libraries are not ordered.

*Consequences for Rust:* none; every form lowers to the same `fn` or `impl`.

*Recommendation:* (d). The definition mirrors the read the designer liked (`a.mul[b]`, `fib[n]`);
the key is a pattern, as in `match`; the value's set sits where every field's set sits; and
option C's rules from several libraries are plain statements that meet. Keep (a)'s comprehension
for building a struct from a list.

**Decided by the designer (2026-12-02): (d)** ("do d"). A rule is written with its key as a
pattern in brackets, `fib[n: Nat]: UInt64: match n { … };` or `{ [n: Nat]: … }` inside braces;
(a)'s comprehension stays for building a struct from a list.

**Built, then held (branch `rules-d-syntax`, 2026-12-02).** (d) was built whole: the parser
(`name[key]: value` the statement `name: { [key]: value }`, `[key]: value` a rule in braces,
`Entry::Rule`, the data form `SyntaxRule`, `parse.graph` agreeing), the evaluator (a rule's key
a pattern taken apart as an arm takes its value), every rule of the library, tests and book
converted, the old form refused with the new one in its help, and question 145 of that branch
(`[x]: xs` on the left is a rule's key). The designer is reconsidering it in favour of the
opposite unification, everything in today's trailing-`for` form (`{ n: UInt64: match n { … }
for n in Nat }`), so the conversion is held on that branch, not merged; branch `rules-d` keeps
today's form, with rules keyed by lists and structs (147 below).
**Resumed (2026-12-02)** with the design question 145 decided, which extends (d): see there.
**Built (branch `rules-d`, 2026-12-02)** as 145 has it: `name[pattern]: value` read by both
parsers, the key a pattern (a struct key naming its fields), the repository's rules moved where
they have such a form; what is left is in TODO, "Question 145: what is left".


## 144. Does `Recurrence` go, now that a rule can read itself? (raised by the designer, 2026-12-02; decided (a))

*What it is.* `Recurrence` (events.graph) is a struct over a list `steps`, newest first, whose
fields read their own earlier steps through `history[1]`, `history[2]`: `history` is
`[{ ..s, steps: ^steps[k..] } for k in 0..steps.len + 1]`, the same struct given shorter lists.
That is a rule keyed by the list, reading itself at its tail. With rules that read themselves
(139) it can be written without a library type:

```
// today
Monitor: Recurrence: {
    steps: [F64; _],
    pressure: match steps { [] => 50f64, [mean, ..] => (channel: { cal: calibration[0], count: mean }).pressure.amount },
    smooth:   match steps { [] => 50f64, [_, ..] => history[1].smooth + (pressure - history[1].smooth) * 0.25 },
    rate:     match steps { [] => 0f64, [_, ..] => pressure - history[1].pressure },
};
monitor: Monitor: { steps: means };

// as a rule (143 (d)), the base case once
monitor[steps: [F64; _]]: match steps {
    []             => { pressure: 50f64, smooth: 50f64, rate: 0f64 },
    [mean, ..rest] => {
        before:   monitor[rest],
        pressure: (channel: { cal: calibration[0], count: mean }).pressure.amount,
        smooth:   before.smooth + (pressure - before.smooth) * 0.25,
        rate:     pressure - before.pressure,
    },
};
now: monitor[means];
```

`history[k]` is `monitor[steps[k..]]`. *Other languages:* Haskell writes this as a fold
(`foldr step base`) or plain recursion on the list; Elm's `update` is the same fold, given one
message at a time; none has a separate "recurrence" type. *What it needs:* the folds pass
(DESIGN_OPTIMIZER §11) to take a list's tail as "one key back" (so the rule becomes one running
value, as `KeptValue` keeps `Recurrence` today) and members that are structs (built for numbers
and Bools only). `before` is an ordinary field of the result, so a reader can follow it back, as
`state` in a handler. *Options:* (a) `Recurrence` goes; every use (`Monitor`, `Board`, `Throttled`,
the State chapter's `ExpFilter`) becomes a rule keyed by its list. (b) Keep `Recurrence` as a
library name written as such a rule, for programs that like `history[1]`. (c) Keep it as is.
`EventHandler`'s `state`/`states` (135) are the same construction over `steps`; they keep their
names whatever is chosen here. *Recommendation:* (a), after 143 is settled.

**Decided by the designer (2026-12-02): (a), `Recurrence` goes** ("recurrance goes"). Built after
143 (d), with the folds pass taking a list's tail as one key back and struct-valued members.

**Partly built (branch `rules-d`, 2026-12-02), in today's form.** A rule keyed by lists
(`{ xs: … for xs in [F64; _] }`, question 148) reading itself at its key's rest is a fold in
the evaluator (`RuleReads` counts `rest` of `[x, ..rest]` and `xs[c..]` as keys back, the keys
counted by their lengths from `[]`), with struct members worked out as they are made: 20 000
members in 0.2 s, holding a window. **Not built:** its Rust (the generator has no rules over
lists, and `postlude.members` still gives a struct member `answers`), and the generator's and
the event runtime's way to step such a rule once per new member of a topic, which is what
`Recurrence` + `KeptValue` gives today; so `Monitor`, `Board`, `Throttled` and `ExpFilter` are
not rewritten and `Recurrence` stays, since rewriting them would make their Rust worse (TODO,
"Question 144: what is left").

**Built, the Rust half (branch `recurrence-rust`, 2026-12-04).** `Recurrence` is gone from the
library, the event runtime, the generator and the book. A rule over lists that reads itself at
its key's rest is, in Rust, the loop over the key's tails its fold is: read at a list Rust gives
(`total[xs]`), a `fn` over a slice, `for &x in xs.iter().rev() { back1 = … }` (`postlude.folds`
takes a list's `rest` as one key back, from 0); read at a list that grows as events arrive (a
topic, or a walk of one), one kept value stepped by each new member, and when its members are
structs of numbers, Bools and ids, a `Copy` struct named for the rule with `INIT` (the member at
`[]`) and `step` (the member at one more, `self` the member at the rest). `Monitor`, `Board`
(`arranged`), `Throttled` (`last`, the time of the newest that passed) and the State chapter's `ExpFilter` (`smoothed`) are such
rules; as every rule that reads itself at keys not known when compiling, each says the set of
its members (139). The sensor's Rust is generated and agrees with the evaluator. What is left:
TODO, "Question 144: what is left".

## 145. One form for rules and comprehensions (raised by the designer, 2026-12-02; decided the same day, see the end; built, branches `rules-d` and `old-forms`)

*What it is.* After 143 (d) the language has two forms that say "for each of these, this":
rules (`fib[n: Nat]: …`) and comprehensions (`[x * 2 for x in xs]`, `{ x: c[x] for x in xs }`).
The designer: "I kinda want one unified syntax for this." (d) alone covers struct comprehensions
whose keys are the members walked, but not lists: a filtered or flattened list's positions
depend on what came before, so it is no rule over positions.

*The one form proposed:* `[binding]: value`, where a binding is `p: S` (every value of the set
`S`) or `p in xs` (each member of the list `xs`, in order, duplicates kept), and several bindings
nest left to right. In braces, or as a statement `name[…]: …`, it gives the member at the key the
binding names. In a list, it gives one member per binding, in the order walked.

```
fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] };   // a rule over a set
mul[{ left: a: Number, right: b: Quantity }]: Quantity: { … };                      // a pattern key
counts:  { [x in numbers]: numbers.count[x] };    // a struct from a list (was { x: … for x in … })
doubled: [[x in xs] x * 2];                      // a list (was [x * 2 for x in xs])
big:     [[x: > 3 in xs] x];                     // a filter, by pattern
flat:    [[part in parts, m in part] m];         // nested walks flatten
around:  [0, [x in xs] x * 2, 99];               // with members before and after
pairs:   [[[k, v] in counts] [k, v]];            // walking a struct, as `for [k, v] in s` did
double:  { [x: Int]: x * 2 };                     // a rule as a value, with no name
sorted:  people.sorted_by[{ [p: Person]: p.age }];  // so a key computation is handed in as a value
```

`for` goes. A rule written with no name is a value like any struct, which settles how a
computation is handed to another (`sorted_by`, `min_by`, `map`). A struct whose key is computed
from the member (`{ p.name: p.age for p in people }`) is written through pairs
(`OrderedMap: { pairs: [[p in people] [p.name, p.age]] }`).

*A key computed from the member, without pairs* (the designer: "is there a syntax that makes map
to map or list to map comprehensions better"): the binding is a prefix of the entry it repeats.
In braces the entry is a statement, `key: value`; `[b]: value` is short for it with the key the
binding's name. In a list the entry is a member.

```
by_name: { [p in people] p.name: p.age };            // a list to a map, the key worked out
lengths: { [w in words]: w.len };                    // the key is the member itself
raised:  { [[k, v] in prices] k: v * 1.2 };          // a map to a map, same keys
renamed: { [[k, v] in prices] f"{k}_eur": v };       // a map to a map, new keys
index:   { [[i, w] in words.enumerated] w: i };      // each word to its position
by_city: { [p in people] p.city: [[q: { city: == p.city } in people] q] };   // grouping
```

*Where `:` goes* (asked by the designer): `:` only ever separates a key from its value. A
binding written where the key goes (`fib[n: Nat]: …`, `{ [w in words]: w.len }`) is the key,
so `:` follows it; a binding before a statement (`[p in people] p.name: p.age`) is followed by
the statement, whose own `:` follows its key; a list member has no key, so a binding before it
has no `:` (`[[x in xs] x * 2]`).

Two members given one key must agree, as any two statements about one field (Python's and Rust's
`collect` keep the last instead); `by_city` builds because every person of a city gives that
city the same list.

*Other languages:* Haskell's list comprehensions and Python's put the binding after
(`[x * 2 | x <- xs]`, `[x * 2 for x in xs]`); math writes the binding as an index
(`{ 2x : x ∈ xs }`, `a_n = …`); Mathematica's `Table[2 x, {x, xs}]`; TypeScript's index
signatures (`{ [k: string]: T }`) are this form for types only.

*Options:* (a) the one form above; (b) keep `[e for p in xs]` for lists only and (d) for the
rest (two forms); (c) rules only, lists built by prelude fields that take rules
(`xs.map[{ [x]: x * 2 }]`, `xs.only[> 3]`, `parts.flat`), with one walk left in the prelude.

*Recommendation:* (a). One form with one reading ("for each binding, this"), matching (d); the
list case keeps order and duplicates; rules become values for free. Cost: the doubled bracket
of a list (`[[x in xs] …]`), and every comprehension in the repository is rewritten.

## 146. How a struct says it is compared by its fields, now that operators are tables (raised 2026-12-02 on branch `operators-c`; recommendation (b) taken, as the brief says)

**What it is.** Before question 139's option C, `P: EqualByFields: { x: Int32 }` gave every `P`
a field `eq`, and `a == b` read the sides' `eq` fields. Under C a value has no operator fields:
`a == b` is the read `operators.eq[{ left: a, right: b }]`, the member of the prelude's table
at the pair, and a file adds a rule to the table for the pairs of sets it knows. A struct can
no longer get `==` by being narrowed by a set, because narrowing gives it fields, and `==` no
longer reads fields. What replaces `EqualByFields` and `OrderedByFields`?

**Other languages.** Rust: `#[derive(PartialEq, PartialOrd)]` on the type writes the `impl`
for it. Haskell: `deriving (Eq, Ord)`. Swift: declaring `: Equatable` with all stored
properties `Equatable` makes the compiler write `==`. Kotlin: a `data class` gets `equals`.
Each is said once, beside the type, and writes the comparison of the fields.

**Options.**

- **(a) A marker the prelude's rule is about.** `EqualByFields: { compared: ByFields }`, a
  field named in `notation` (behaviour, not data), and the prelude's `operators.eq` has a rule
  over `{ left: EqualByFields, right: EqualByFields }`. Programs keep writing `P:
  EqualByFields: { … }`. Cost: a field every such struct carries for no reason but to be found,
  which must be kept out of `data`, the view and Rust's struct by a list of names; and a user's
  own field of that name would silently stop being data.
- **(b) The program states the rule, and the prelude gives the member it reads.**
  `equal_by_fields` and `ordered_by_fields` are rules over pairs of structs whose member is the
  comparison of their data fields; a program writes `operators.eq: { pair:
  equal_by_fields[pair] for pair in { left: P, right: P } };`. No marker, nothing kept out of
  the data, and it is the same statement any other rule is (a rule may compare by an id, or by
  one field). Cost: one line longer than `P: EqualByFields: { … }`, and two `P`s.
- **(c) A struct that makes the rule:** `operators.eq: (EqualByFields: { of: P }).rule;`. Reads
  close to (a), but it is a narrowed struct read for one field, which `CLAUDE.md` keeps for work
  with no natural owner.

**Recommendation: (b).** It is option C as decided: what `==` means for a set is a rule of the
table, and the prelude only provides the member such a rule reads, as Rust's derive writes an
`impl`. Once question 143's decided form (d) is built (`operators.eq[{ left: a: P, right: b: P
}]: equal_by_fields[{ left: a, right: b }];`), it gets shorter with every other rule.
Taken and built (branch `operators-c`): `EqualByFields` and `OrderedByFields` are gone; the
book's pages, the prelude's examples and the tests write the rule.

**Decided by the designer (2026-12-02): the design on the page "Scopes and Rules"**
(https://claude.ai/artifact/AozXwzUHtdAPvAjLX7xVy8; "ok yeah I accept this design"). It replaces the
forms above:

- **Scopes.** Each `match` arm, `[ ]`, `{ }` and new struct opens a scope. Names new there are made
  and constrained; names from the scope above exist and are constrained further, for that scope
  only (the book's pattern rule, Taking apart). A struct's own fields are new names of its braces
  and hide outer ones; `^name` reaches the outer (choice 1 (b)). A bare name in a pattern that
  exists meets the outer value (`Init =>`, `limit =>`; choice 2 (a)). A struct pattern names its
  fields when new (`mul[{ left: Number, right: Quantity }]: … left * right.value`).
- **`:` only constrains.** The left of a statement is a pattern; the left makes every name, the
  right only uses them: nothing crosses `:` from right to left.
- **Rules:** `name[pattern]: value` (143 (d)): `fib[n: Nat]: UInt64: match n { … };`, several
  inputs as a struct key (`area[{ w: Number, h: Number }]: w * h`).
- **Walks inside brackets only:** `e for P in xs`. Alone, a list of members in walk order
  (`[x * 2 for x in xs]`); after a name on a statement's left, keys (`by_name[p.name for p in
  people]: p.age;`, `doubled[k for [k, v] in prices]: v * 2;`). Nested walks repeat `for`
  (`[m for part in parts for m in part]`; choice 7 (a)); the comma only separates members.
- **A struct is walked as `[key, value]` pairs**; `for k: v in s` goes (choice 4 (a)).
- **A computation handed in is named first** (`age[p: Person]: p.age; people.sorted_by[age]`;
  choice 3 (a)): a bracket alone on a statement's left takes a list apart.
- **Two statements about one key must agree** (choice 5 (a)); a walk with a worked-out key over an
  endless list does not build (choice 6 (a)).
- Next, by the designer: "adapt the event handler system to take advantage of this".

**Built (branches `rules-d` and `old-forms`, 2026-12-03).** Every use in the repository is in
the decided form: rules `name[k: S]: T` (a rule over a set of lists `name[xs: [Int; _]]: …`,
one in a chain two statements, the prelude's `Closed` `value: fields, value[k: Str]: …`), a
struct's members by a walk `name[k for p in xs]: v` (braces of no name `{ self[k for …]: v }`),
nested walks repeating `for`, a struct walked as `[k, v]` pairs (which read a value only where
it is used, as `k: v` did). The old forms are refused with the new one in the help: a walk in
braces and walks joined by a comma by both parsers, `for k: v in s` over a struct by the
evaluator (`E-WALK`; over a list `x: P in xs` is the member narrowed). A walk in a key read as a
value is refused too (question 153). Generated Rust is byte-identical.

## 147. A field of `None`, and what replaces `??` (raised by the designer, 2026-12-02; decided the same day; built, branch `no-silent-none`)

*What it is.* Today a field of `None` is `None` (the prelude, `otherwise`'s doc), so
`user.address.city` gives `None` when `address` is `None`, and `?? "unknown"` fills it in, as
JavaScript's `?.` and `??` do.

**Decided by the designer (2026-12-02):** "user.address.city shouldn't give None instead of an
error, you should be forced to match against what's possible". A field read of a value that may
be `None` does not build; the program matches (`match user.address { None => …, a => a.city }`)
or gives a default. Rust's `Option` and Elm's `Maybe` work this way. A key a read may miss (139:
"a key no rule covers gives `None`") is the same: its value is `T | None`, matched before use.

*Open: what replaces `??`* (the designer: "?? should go away and we should use a .or[Init] or
some syntax like that"). (a) A member `or` on every value (`events.last.or[Init]`): `None`'s
`or[d]` is `d`, every other value's is itself; needs every value given a member, which the
prelude cannot yet say. (b) The operator `or`, given rules for `None` beside its Bool rule
(`operators.or[{ left: None, right: d }]: d;`, `operators.or[{ left: v: != None: not Bool,
right: _ }]: v;`): `events.last or Init`, Python's `x or default` but only `None` falls
through. *Recommendation:* (b): no new syntax, no member every value must have, and `??` goes
from about 50 places.

**Decided (designer, 2026-12-02): (b), "for now, but I may reopen that later".** `??` goes; a
default is `x or d`, by the two `operators.or` rules beside the Bool one. Only `None` falls
through. A direction, open to (a) later.

**Extended (designer, 2026-12-02, after "imagine rust's Result type"): `or` falls through on any
`Failure`, not only `None`** ("lets do or for now... I still may re-open that discussion"). The
prelude has a set `Failure` that failure kinds join by a statement, never by their spelling:
`None: Failure;`, `Err: Failure: { error: _ };`, and a program's own (`ParseError: Failure: {
line: Int }`). The `or` rules: `operators.or[{ left: Failure, right: d }]: d;` and
`operators.or[{ left: v: not Failure: not Bool, right: _ }]: v;`. Reading into a value that may
be a `Failure` does not build until it is matched (the no-silent-absence rule, for every failure
kind alike). `if let` is a `match` with one pattern and `_`; no new syntax. In Rust a `T |
Failure kinds` value is an `Option` or a `Result`. Open to reopening.

**Built (branch `no-silent-none`, 2026-12-03).** The evaluator's answer for a field of `None`
is gone: a read that reaches a failure id, or a union or choice with a failure struct beside a
value that is none, is `E-MAY-FAIL` ("`.city` reads `user.address`, which may be `None`", with
the `match` to write). The prelude's `Failure` is `None | Missing | NotUnique | { failure: true
}`, which `Err: Failure: { error: _ }`, `parse.graph`'s `ParseFailure` and a program's kinds
narrow (question 151 (A): an id has no field to carry the mark, so the library's are listed).
`or` is the table `operators.or`, one rule with a `match` (151 (B): the language has no `not
Failure`), read when the left is no Bool; `??`, `otherwise` and the parsers' `??` are gone,
and `??` is refused with `or` as the help. In Rust `x or d` of an `Option` is its `unwrap_or`,
as `??` was: generated Rust is byte-identical. `EventHandler`'s `sent` matches `state`; a
non-`Init` arm reads `state.x`, since the arm shows `event` is not `Init`; `states[1].x`
does not build. What is left: TODO, "No silent `None`".

## 148. `{ xs: … for xs in S }` with `S` a set of lists: a rule over lists, or a walk of each list? (raised building 144 on branch `rules-d`, 2026-12-02; recommendation (a) taken)

*What it is.* A `for` in braces over a set that is not walked is a rule (139): `{ n: n * 2 for n
in Int }`. 144 needs rules keyed by lists, `{ xs: match xs { [] => …, [x, ..rest] => … } for xs
in [F64; _] }`. But a `for` in braces over a list writes a field for each member, and a set of
lists is what a list is before it is given: in `s: { names: [Str; _], seen: { m: None for m in
names } }`, `names` is the set `[Str; _]` while `s` is checked, and the list given later, whose
members `seen` is to have as names. Written alike, `for xs in Numbers` (with `Numbers: [Int; _]`)
must be a rule. Until now every set of lists was walked (each list's members), so `{ xs: … for xs
in Numbers }` was `E-NOT-PAIR` (a member `-1` is no name).

*What other languages do.* None has one form for both: Python's dict comprehension walks
(`{k: f(k) for k in xs}`), and a function over lists is a `def`; Haskell's `Map.fromList [(k, f k)
| k <- xs]` against `f :: [Int] -> Int`. TypeScript tells an index signature (`{ [k: string]: T }`,
a type) from a mapped object by where it is written.

*Options.*
- (a) **By what the `in` part reads**: a set of lists written there (`[Int; _]`) or named by a
  definition (`Numbers`) is a rule's keys; a field of a struct around, a member walked or a name
  a pattern made (a value given later) is walked as the list it will be. This is the same
  distinction a name already has (`Meaning::Def` against a field), not a spelling.
- (b) Every set of lists is a rule's keys. `seen` above is then a rule while `s` is checked and a
  map once `names` is given: two shapes for one field, and the check of `s` says nothing of the
  map.
- (c) A form of its own for a rule (143 (d), `name[xs: [Int; _]]: …`), which is held while the
  designer reconsiders it; with it the question goes away.

*Recommendation:* (a), until 143 is settled; (c) would replace it. Taken (branch `rules-d`).

**Settled by 145 (2026-12-02).** With walks only inside brackets, the two meanings are written
apart: a rule over lists is `product[xs: [Int; _]]: …`, and a field for each member of a list
given later is `seen[m for m in names]: None`. Until the conversion is done, today's form keeps
(a).
**Built in part (branch `rules-d`, 2026-12-02).** Read by the Rust parser and `parse.graph`:
`name[pattern]: value`, `name[k for p in xs]: v`, walks repeating `for`, `for [k, v] in s`; a
bracket alone on the left still takes a list apart. The rules are moved; struct comprehensions,
`for k: v` and comma-joined walks still read and are not moved yet (TODO, "Question 145: what
is left", which also lists what the decision leaves unclear).

## 149. `self` given by a rule of the prelude, and a pattern that begins a statement's path (raised by the designer, 2026-12-03; decided the same day; built, branch `self-rule`)

*What it is.* The designer's model of scopes: "in any scope (all scopes are structs) every value
starts with all values as any value. Then you're narrowing Struct to be just what comes after
the colon. Then, within struct, you have a whole new set of values to narrow down. You do get to
refer to stuff in scopes above." Read by it, the own name `Room: r: { … }` breaks what `:` means
(`r` would be a new name of the outer scope for the braces' set). The designer: "There can be a
rule written to provide the self field."

**Decided (designer, 2026-12-03: "ya i agree with the new form"),** as the design page "Self as a
Rule" (https://claude.ai/artifact/8AbaaXtiZn3zx7EU8b21pH; copy in the job folder,
`self-rule.decided.html`):

- **One new form:** a pattern may begin the path on a statement's left, and the names it makes
  range over their set as a key's do. `(s: {}).self: s;` reads "for each struct `s`, its `self`
  is `s`".
- **The prelude states `(s: {}).self: s;` once.** Every struct has a member `self`, the struct
  itself; programs write `self`, `self.x`, `{ ..self, f: v }`; `^self` is the struct one out
  (`^^self` two out). In Rust it is `self`.
- **`data` leaves out the keys every struct has,** found by walking `{}` (the set of all
  structs), so `==`, ordering and `repr` never follow `self`; no field name is spelt.
- **The own name `r:` goes** (17 uses, each rewritten on the page). Question 72's "no `self`" is
  reversed; its `Self`, the set, stays.
- The same form gives a struct a rule over its own keys (`self[k: …]: …`, the gap `rules-d`
  found) and gives every value of a set a member (`(f: Failure).or[d: _]: d;`), which reopens
  147 (a) as possible.

**Event handlers stay as they are (designer, 2026-12-03: "lets keep events how they are with the
new nice self rule for now").** The designs "Events as Rules" and "Events as a Fold" are not
taken. `EventHandler` keeps `event`, `events`, `state`, `states` and `Init` (135); its `h:` and
`..h` become `self` and `..self` under 149, and its `??` becomes `or` under 147. Open to reopening.

**Built (branch `self-rule`, 2026-12-03).** The Rust parser and `parse.graph` read a pattern at
the start of a statement's path, a rule after it too (`(f: Failure).or[d: _]: d`); the
evaluator gives the member to every value the pattern fits (`owners.rs`): read from outside,
walked, kept as a field, and, for a pattern over `{}`, a name in every braces, `^self` the
struct one out and `{ ..self, … }` keeping its outer meaning. What braces say of a member that
is the struct itself (`self: X`, `self[k: …]: …`) is a piece of the struct, read inside its
braces. A hole of `f"…"` is no struct: both parsers write a `self` in a hole with one `^` more,
as they write the braces' own `template` and `values` (the Rust parser's list checked against
the prelude's `every_struct`, as its operator tables are). The prelude states
`(s: {}).self: s;`, `every_struct` walks `{}`, and `data` leaves those names out. The own name
and its rule are gone; the 17 uses and the tests are rewritten; the book page is "The whole
value: `self`". Generated Rust is byte-identical for every target (todomvc's `Mark: { to:
^^self }` gives the Rust `todo` gave). Found while building: question 150 (a struct read as a
map), and that a member given to the structs of a set other than `{}` is read and walked but
is no name in their braces (TODO).

## 150. A struct read as a map, now that a walk lists `self` (raised building 149 on branch `self-rule`, 2026-12-03; recommendation (a) taken)

*What it is.* Question 149 decided that no walk skips `self`: `[k for k: _ in p]` lists it, as
it lists every member, and "the loop would come only from something that follows every value,
and those all read `data`". Building it found walks that follow no value deeply but still read
every member, because they treat a struct as a map of its names and values:

```graph
twice:    { k: v * 2 for k: v in point };                    // writes `self: point * 2`
cost:     { k: p * c for k: p in prices, k: c in counts };   // writes `self: …`
doubled[k for [k, v] in prices]: v * 2;                      // a member at "self"
selected: in [who for who: _ in users];                      // "self" is one of the users
dims:     { k: x + y for k: x in a.dims, k: y in b.dims };   // units.graph
parse_binary_ops: [k for k: _ in operators.binary];          // "self" became an operator
```

The first three write a struct whose `self` is not itself, which is empty: the program does
not build, with an error at the field. The last three are worse: `"self"` silently becomes a
name of the map, a user that may be selected, an operator the parser tries.

*Other languages.* Python's `vars(obj)` lists the instance's own attributes, not `self` or
methods. JavaScript's `Object.keys` lists own enumerable properties. Jsonnet's
`std.objectFields` leaves out hidden fields (`::`), and `std.objectFieldsAll` lists them too.
Nix's `builtins.attrNames` lists every attribute (a set has no `self`; `rec` is lexical).
Each has one listing for "the map's entries" apart from whatever the object carries.

*Options.*
- **(a) A struct read as a map reads its data:** `(data: { struct: point }).value` for the pairs,
  `.names` for the names. No rule changes: `data` already leaves out what every struct has.
  Cost: longer to write, and a walk written the short way still meets `self` (loudly where it
  writes a struct, silently where it collects names).
- **(b) Walks skip what every struct has.** Ruled out on 149's page: an exception to walking.
- **(c) A member every struct has for its data,** given by 149's form (`(s: {}).entries: …`),
  so a map reads `point.entries`. Shorter, and the form allows it; but it is a second member
  every struct has, which 149 did not decide, and it waited on the renaming of `data`'s `of`
  (now `struct`, question 152).
- **(d) A `for` in braces skips a member every struct has.** A rule about one member's name.

*Recommendation:* (a), now: it is what 149 says (`data` is what follows a struct's values),
and nothing new is added. (c) is the shorthand to consider once `data` is renamed. **Taken**
(branch `self-rule`): the library (`parse.graph`'s operator lists, `holds`, `units.graph`),
the book (Walking with for, Members at a key, Reading a field by its name, Values that may be
missing, Rules) and the tests read `data` where they read a struct as a map.

## 151. How a kind joins `Failure` by a statement, and how `or`'s rule is written (raised building 147 on branch `no-silent-none`, 2026-12-03; recommendations taken; (B) reversed by the designer and built, branch `lazy-or`)

*What it is.* Question 147 decided a prelude set `Failure` that failure kinds join "by a
statement, never by their spelling": `None: Failure;`, `Err: Failure: { error: _ };`, a
program's `ParseError: Failure: { line: Int }`; and two rules for `or`,
`operators.or[{ left: Failure, right: d }]: d;` and `operators.or[{ left: v: not Failure: not
Bool, right: _ }]: v;`. Building it met two things the language cannot say as written.

**(A) What `X: Failure` gives `X`.** `:` narrows: `ParseError: Failure: { line: Int }` is the
values of `Failure` that also have a `line`. For `e is Failure` to be true of a `ParseError`
and false of a plain `{ line: 3 }`, a `ParseError` must carry something a plain struct does not:
the language tells structs apart only by their fields (`Entity` is every struct with an `id`).
And `None`, `Missing` and `NotUnique` are bare ids (`None: id;`), which have no fields at all:
`None: Failure;` with `Failure` a struct set leaves `None` empty.

```graph
Failure: None | Missing | NotUnique | { failure: true };
Err:        Failure: { error: _ };        // { failure: true, error: _ }
ParseError: Failure: { line: Int };       // { failure: true, line: Int }
k1: (ParseError: { line: 3 }) is Failure; // true
k2: { line: 3 } is Failure;               // false
```

*Other languages.* Rust: a type implements a trait by an `impl`, written anywhere (nominal).
TypeScript: a discriminant field (`kind: "error"`). Haskell: a class instance. CUE: a field.

*Options.*
- (a) **A field the statement gives:** `Failure` is the library's ids, listed, and every struct
  with `failure: true`; narrowing `Failure` gives a kind the field, so it joins by its
  statement. A bare id of a program cannot join (`Oops: id; Oops: Failure;` is empty); it is
  written `Oops: Failure: { id }`. `None: Failure;` holds, and says nothing `Failure` does
  not, so the prelude does not write it.
- (b) **The compiler gathers** every definition whose statement narrows the prelude's
  `Failure`, and `x is Failure` asks that list. `None: Failure;` then does the joining, for ids
  too. But `Failure` would mean one thing on the left of `:` (any value, so that narrowing it
  is not circular) and another as a test: a rule the compiler keeps, not one written.
- (c) Wait for question 136's kinds (a kind carries its path, `Kind: { kind: Path }`), and test
  a failure kind by the kinds its definition narrows.

*Recommendation:* (a): written in the language, structural as every other set, and the forms
147 decided (`Err: Failure: { error: _ }`, `ParseError: Failure: { line: Int }`) mean what they
say. **Taken** (branch `no-silent-none`).

**(B) `not Failure` is no set.** `not` combines Bools; the language has no complement of a set,
so `v: not Failure: not Bool` cannot be a rule's key, and two rules about one key both answer
(a rule cannot be "the rest"). Options: (a) one rule whose value is a `match`, as a `match`'s
last arm is the rest: `or[{ left: l, right: r }]: match l { b: Bool => b or r, Failure => r, v
=> v }`, the Bool arm the language's own `or`; (b) add complements of sets to the language.
*Recommendation:* (a), nothing new. **Taken.** The rule sits in the prelude's `operators`
braces beside `add` … `cmp`, which needed one change to both parsers: a word of the language
is a rule's name before its key (`or[…]: …`), as it is a name before `:` (`{ for: "email" }`);
the library reads no statement on a path (`operators.or[…]: …;` at its top), as a program does.
`a or b` reads the table only when `a` is no Bool; of two Bools it is the language's own `or`,
as `add` over two numbers is the language's own sum. `b` is worked out when the pair is made
(a struct with an empty field has no value), where `??`'s `b` was worked out only where it was
read.

## 152. A name for every field that was called `of` (raised by the designer, 2026-12-03; names chosen, for the designer to confirm; built, branch `rename-of`)

*What it is.* `of` was the name of the one field many structs are given: the value a
computation is about (`(power: { of: 2, n: 10 }).value`, `Changed: { of: too_hot }`,
`(data: { of: point }).value`). It says nothing of what the field holds: a reader has to know
the struct to know whether `of` is a base, a number, a float, an element or a watched value.
The designer: a field is named for what it holds, never `of` or another word that only says
"the thing this is about" (CLAUDE.md). Every field called `of` now has a name of its own,
chosen use by use: one name wherever the role is the same, another where it differs. Nothing
was redesigned: a computation that was `(name: { of: x }).value` is still a narrowed struct
read for `value`, with its field renamed (none was turned into a rule).

*What other languages do.* Named arguments carry the role (`Math.pow(base, exponent)`,
Python's `round(number, ndigits)`, Swift's `round(_:toNearestOrAwayFromZero)`); a positional
`self`/`x` is only used where the receiver is the whole point. A name like `of` or `arg`
appears in none of their standard libraries.

*The names* (how each was chosen):

| Where | `of` was | Now | Why |
|---|---|---|---|
| prelude | `power: { of, n }` | `base` | `base` to the `n`; `floor_log`'s `base` is the same thing |
| prelude | `floor_log`, `valuation`, `valuation_from`, `denominator`, `binary_of`, `binary_near`, `binary_scaled`, `binary_whole`, `binary_fraction`, `decimal_of`, `nearest`, `nearest_size`, `nearest_above`, `nearest_at`, `round`, `shortest`, `reads_as`, `shortest_digits`, `shortest_at`, `number_f64`, `number_f32`, `number_zero` | `number` | each holds the exact number it works on |
| prelude | `float_display`, `float_repr`, `float_abs`, `float_floor`, `float_ceil`, `float_round`, `float_zero`, `float_f64`, `float_f32` | `float` | the `F64` or `F32` whose field it is |
| prelude | `ieee_neg`, `ieee_abs`, `ieee_negative`, `ieee_whole`, `ieee_narrow`, `ieee_compared`, `float_display_text`, `float_repr_text` | `holds` | what a float holds (`F64`'s own `holds`, and `float_of`'s), a number or `MinusZero`, `Infinity`, … |
| prelude, Rust | the own fields above (`library::OWN_FIELDS`) | `number` / `float` | given the field named for the value's kind, so `x.abs` is `(float_abs: { float: x }).value` |
| prelude | `either_all: { of }` | `sets` | the list of sets joined with `\|` |
| prelude, Rust | `operators.neg[{ of: x }]`, `neg[one: { of: Number }]` | `right` | the side of the sign `x` is written on, as `a * b` is `{ left: a, right: b }`: one scheme for every operator table |
| prelude | `holds: { of }` (the laws checked on samples) | `structure` | the algebraic structure whose laws are tried (`integers`, `Field: { ..integers }`) |
| prelude | `html_part: { of }` | `part` | a part of HTML: a text, a number, an `Html`, a list of them |
| prelude | `html_text: { of }` | `markup` | an `Html` value (`html` is the field it gives) |
| prelude | `esc: { of }` | `text` | the text escaped |
| prelude | `data: { of }` | `struct` | the struct whose data is listed (`struct` is no reserved word) |
| prelude | `Closed: { of }` | `fields` | the fields allowed, and no others: `(Closed: { fields: { x: Int32, y: Int32 } }).value` |
| prelude, parsers, tree-sitter | `SyntaxSpread: { id, of }` (`..xs` in a list) | `list` | the list spread; `SyntaxClause`'s list walked is `list` too |
| prelude (tooling) | `tool_field_use`'s own `of` | `base_defs` | the definitions of the name before the dot |
| prelude (parse) | `parse_last_len: { of }` | `lines` | the lines whose last is measured |
| events library, Rust | `Changed: { id, of, old, new }` | `watched` | the value watched (`c: Changed: { watched: too_hot }`) |
| `extern` (Rust's functions) | `(f: { of: [a, b] }).value` | `inputs` | the list of what the function takes |
| `html.graph` | `attr_name: { of }` | `field` | the field's name made an attribute's |
| `html.graph` | `attr_value`, `attribute_value`, `plain_field` | `given` | the value given at that field (the walks already name it `given`) |
| `html.graph` | `attributes_of`, `attrs_of`, `inside_of`, `inside_members` | `el` | the element, as `plain_element: { el }` already named it |
| `html.graph` | `shown_of`, `nodes_of`, `plain_node`, `members_of` | `content` | what a `body` holds: a member, or a list of them |
| `html.graph` | `plain_nodes`, `htmls` | `nodes` | the list of nodes |
| `html.graph` | `known_by`, `node_html` | `node` | one node |
| `html.graph` | `unplaced: { of }` | `commands` | a hook's commands (`hook` is the field it gives) |
| `html.graph` | `keyed_row: { key, of }` | `row` | the row known by `key` |
| `html.graph` | `variant: { name, of }` | `choice` | the variant chosen (`"primary"`, `"sm"`) |
| `html.graph` | `spaced: { of }` | `words` | the class written with its space (`text` is the field it gives) |
| `notebook.graph` | `json: { of }` | `written` | the value written as JSON |
| `notebook.graph` | `json_text: { of }` | `words` | the text quoted (`text` is the field it gives) |
| `notebook.graph` | `json_struct: { of }` | `record` | the struct written, as `json`'s arm names it |
| `notebook.graph` | `measure: { of }` | `column` | one column of the plotted data |
| `display.graph` | `subtract: { of, cut }` | `rect` | the rectangle cut from |
| book, tests | `quarter`, `double`, a test's `nodes`, `shown`, `len_of` | `n`, `point`, `content`, `view`, `text` | each for what it holds (`quarter`'s `n` as `half`'s) |

Left alone: Rust's own identifiers named `of` (the evaluator's `Narrowing`, `graph-ui`'s
editors, codegen helpers), which are no field of the language, and the history files
(IMPLEMENTATION_LOG, DESIGN_ANALYSIS, NUMBERS_PROPOSAL, older proposals quoted in this file),
which record what was written then.

*Options.* (a) These names. (b) One name for all (`value`, `x`): shorter to learn, but says no
more than `of` did, and `value` is already the field read. (c) Turn each into a member of its
value's kind (`x.abs`, `n.power[k]`): the decided syntax allows some, but it is a redesign of
each computation, not a rename.

*Recommendation:* (a), for the designer to confirm or change any one name (each is one
name to change wherever it is written).

**151 (B) reversed by the designer (2026-12-03): `or` skips its right side.** "of course or should
skip its right side, the whole language should be lazy". `x or d` works out `d` only where `x`
is a `Failure`, as `??` did. And the direction for the whole language: nothing is worked out
unless it is read.

**Built (branch `lazy-or`, 2026-12-03).** The rule stays as written (`or[{ left: l, right: r
}]: match l { b: Bool => b or r, Failure => r, v => v }`); what changed is how the evaluator
reads a key. `a or b` with `a` no Bool makes the key with `b` as written, a field worked out
in its scope where it is first read (`Piece::Later`); a rule whose key pattern takes a struct
apart into new names (`{ left: l, right: r }`) gives each name the key's field, worked out
where the name is read (`Frame::Member`, as a walk's member already was); and a key is in the
pattern's shape when it has the fields, a field the pattern asks nothing of (`r`) not read
(in a `match` arm too). So
`r` is worked out only in the arms that read it: `2 or never` is `2`, `2 or x` takes the steps
of `2 or 3` whatever `x` costs, `None or x` is `x`. A left that arrives (`Int32 | None`) reads
`r` in its `Failure` arm, which Rust writes as `unwrap_or_else(|| …)` (`unwrap_or(…)` for a
constant), as before. The rule change applies to every rule with such a key, not to `or` alone;
only `or` makes a key with a side not worked out, since the other operators read both sides to
decide whether the language answers them itself. Two Bools are the language's own `or` and
still read both sides (TODO, "Laziness"). Whether an unread field that can never have a value
still fails the build (the Narrowing page) is not touched: open with the designer.

## 153. A walk in a key read as a value, `x[k for p in xs]` (raised finishing 145 on branch `old-forms`, 2026-12-03; recommendation (a) taken)

*What it is.* Question 145 put walks inside brackets only. After a name on a statement's left,
a walk in the key gives the keys: `by_name[p.name for p in people]: p.age;` gives `by_name` a
member for each person. The same text can be written where a value is read, not on a
statement's left:

```graph
people:  [{ name: "ann", age: 3 }, { name: "bo", age: 5 }];
by_name[p.name for p in people]: p.age;
v:       by_name[p.name for p in people];   // ?
```

Both parsers read `v`'s key as the list the walk makes, so `v` is the member of `by_name` at
the key `["ann", "bo"]`, which it has none of. Nothing in the text says a list is meant: on the
left the same brackets mean "each of these keys", and a reader who sees them on the right
expects the same, the members at each key (`[3, 5]`). Elsewhere a list written as a key has
brackets of its own, `x[[a, b]]`, and a walk is a list written `[… for …]`, so the list key a
walk makes is `x[[k for p in xs]]`.

*What other languages do.* Python's `d[k for k in ks]` is a syntax error (a generator needs its
own parentheses, `d[(k for k in ks)]`, and is then one key). NumPy reads `a[[0, 2]]` as the
members at each position ("fancy indexing"), and `a[(0, 2)]` as one place. Haskell and Rust
have no comprehension in an index. Mathematica's `Part[x, {1, 3}]` is the members at each.

*Options.*
- **(a) Refuse it where a value is read.** A walk in a key is only on a statement's left; a list
  key a walk makes is written `x[[k for p in xs]]`. One meaning for the form, the one 145 gave
  it, and the help says what to write. Cost: none in the repository (no program reads one).
- **(b) The members at each key,** `[x[k] for p in xs]`, as NumPy's fancy indexing: reads like
  the left. Cost: a second meaning of `x[…]` (one member, or a list of members) told by the
  form of the key; and `[x[k] for p in xs]` already says it.
- **(c) Keep today's reading** (the member at the list): one key, as any other index, but the
  text says nothing of it and it reads as (b).

*Recommendation:* (a). Taken (branch `old-forms`): the Rust parser refuses a walk in a key
anywhere but a statement's left (`E-SYNTAX`, its help `x[[k for p in xs]]`), checked over the
whole tree once a file is read; `parse.graph` refuses one not followed by the statement's `:`
(so a chain `a: x[k for p in xs]: Int`, which the Rust parser refuses, it reads; no program
writes one). Error corpus: "walk in a key read as a value".

**Laziness decided (designer, 2026-12-03): (a), lazy work, strict checks.** Nothing is worked out
unless it is read (`or`'s right side, unread fields, endless lists), but a field that can never
have a value is still a build error whether or not anything reads it, as a type error is in
unused code (the book's Narrowing rule stands). A placeholder is written `_`.

## 154. Two conventions from the designer (2026-12-03): capitalized HTML elements, and `event:` to say what a value takes (built 2026-12-03, branch `caps-events`; see the end)

- **HTML elements are capitalized** (designer: "I think the html lib elements should be
  capitalized since they act as types you instantiate - this is just convention but we should
  follow it"): `Div`, `Button`, `Li`, `Input`, … in `html.graph` and every program
  (`Row: Li: { … }`). A convention only: no rule depends on a name's spelling, and the tag
  written is the element's `element` field, never its name.
- **A value says the events it takes by narrowing `event`** (designer: "shouldn't a user specify
  event: Init | Toggle | Mark instead of the events list, it's less ergonomic to define the list
  type"): `event: Init | Toggle | Mark` in place of `events: [Toggle | Mark; _]`. What a value
  takes is `event`'s set without `Init`, together with the kinds its `match event` arms name
  (134). `events: [K; _]` as a declaration goes.

Both to build after `components` (133) merges, since it rewrites `html.graph` and every page.

**Built** (branch `caps-events`, 2026-12-03).

*Capitalized elements.* Every element and component of `html.graph` is capitalized (`Div`,
`Span`, `Button`, `Input`, `Li`, `Ul`, `A`, `P`, `H1`…; daisyUI's `Btn`, `Card`, `Badge`,
`DataTable`, `TextInput`, `SelectInput`, `ProgressBar`…; `KeyedRows`, `Frame`, `Document`), and
every use moved: the programs and notebooks (then `cargo graph program`), the book, the tests,
the codegen targets, graph-web's examples and the error corpus. The tag written is the
`element` field, as before; nothing derives a tag from a name (`cargo graph html-attributes`
reads each definition's name and tag from its line, `Name: Element: { element: "tag" };`, and
writes `A: AAttributes;`). The helpers that work something out (`attrs_of`, `node_html`,
`keyed_row`, …) are no sets one makes values of and keep their names. The collisions, each
resolved so that no name means two things:

| Element | Collides with | Resolved |
| --- | --- | --- |
| `html` | the prelude's `Html`, the set of every HTML value | the element is `HtmlRoot` (the standard calls it the root element) |
| `template` | the prelude's `Template`, which every `f"…"` is (the parser writes the name) | the element is `HtmlTemplate`: as `Template` it would have taken every text with holes in a page |
| `path` (SVG) | `html.graph`'s `Path`, where a command acts | the element is `SvgPath`, as SVG's `text` and `title` were already `SvgText` and `SvgTitle` |
| `input` | the browser's event `Input` (`html.graph`) | the event is `InputEvent`, the DOM's name for its kind; `graph_html::InputEvent` in Rust. The host and `listen.js` had found the browser's name by lowercasing a kind's name; both now have a table of the seven kinds with their names (`input` for `InputEvent`), so no name's spelling is read |
| `svg` | `notebook.graph`'s `Svg`, an SVG text a notebook shows as an image | that one is `SvgImage`; the element is `Svg` |
| `span` | the prelude's `Span` (`{ lo, hi }`, the base of `Within`) | the element is `Span`: in a file that includes `html.graph` it hides the prelude's, as any included name hides one outside (book, "Where a name is looked for"); no library file or program that includes the HTML library reads the prelude's, and one that does includes the library `as` a name |
| daisyUI's `toggle` | the program's own event `Toggle` (TodoMVC, the todos, the htmx board), which would hide it where both are wanted (TodoMVC's theme switch) | the component is `Switch` (its class stays `toggle`) |
| `mark` | TodoMVC's own event `Mark` | none needed: the program's `Mark` hides the element there, and the program writes no `<mark>` |

A program that defines a name an element now has (a book example's `P: { x, y }`, `Rect`,
`Circle`, `Label`, `Small`) and does not include the HTML library is unaffected; one that
includes it hides the element, as before for lowercase names. The old note in `html.graph`
that patterns there must not use `a`, `b`, `i`, `p`, `q`, `s`, `u` (they were elements) is gone:
lowercase pattern names are new names now, here and in a program that includes the library.
The Style page says the convention.

*`event:` says what a value takes.* A value narrows its `event` (`event: Init | Toggle |
Mark`); what it takes is that set without `Init`. Its `match event` arms name kinds of that
set; with no `event` written, the arms say what it takes, as in 134. Decided while building:

- an arm that names a kind outside the set does not build (`E-EVENT-KIND`, "`Reset` is no
  event this value takes: its `event` is `Init | OnClick`"): the narrowed `event` could never
  be that kind, so the arm would be dead and the kind silently not taken;
- a set without `Init` does not build (`E-EVENT-KIND`, help `event: Init | …`): `event` is
  `Init` at the start, and the statement would be false there;
- `events: [K; _]` as the declaration does not build (`E-EVENTS-LIST`, help `event: Init |
  K`, a narrowed kind written in parentheses, `Init | (KeyDown: { key: "Enter" })`, since `:`
  binds looser than `|`); `events` itself stays the list of what was taken, and `events:
  alarms`, a list the value steps over, stays as it was;
- the library's own `Debounced` says `event: Init | Tick`; `EventHandler` still writes `events:
  [Event; _]` and `event: Init | in steps[0..1]`, the definition of both fields.

The evaluator (`inputs.rs`, `hearing`) and the generator (`events.rs`, `takes`) work it out
from the same statement, so `LISTEN` and the `In` enums come from the set `event` is narrowed
to; every declaration in the repository moved (the programs, notebooks, book, tests and
targets), and the generated Rust is byte-identical but for the element names in the targets'
program text.

## 155. Braces whose walk gives a name two values: `NotUnique`, or empty? (raised on branch `self-walk-unique`, 2026-12-03; open, for the designer)

*What it is.* A walk after a name gives that name a member for each member walked, and when
two members give one name different values the result is the tag `NotUnique`, not a struct
(book, "Walking with for" and its page "Structs"):

```graph
m[k for [k, v] in [["a", 1], ["a", 2]]]: v;   // NotUnique
rates[k for [k, v] in incoming]: v;           // incoming from Rust: a map, or NotUnique
```

Braces with no name write the same walk on `self`, `{ self[k for [k, v] in xs]: v }`, and
"Walking with for" says they "write the struct they make as `self`", as if the two forms were
one. They are not. Both parsers read `self[k for …]: v` as the statement `self: W`, `W` being
the walk's value, and the page "The whole value: `self`" says what such a statement means:
"`self: X` in braces narrows the whole value by `X`, as a chain `X: { … }` does", and "`{ self:
3 }` says the struct is `3`, and is empty". Braces are a struct; `NotUnique` is an `id`, no
struct. So:

| Written | Pairs known while compiling, a name twice | Pairs from Rust, a name twice |
| --- | --- | --- |
| `m[k for [k, v] in xs]: v` | `NotUnique` | `NotUnique` (the set is "a map \| NotUnique") |
| `{ self[k for [k, v] in xs]: v }` | empty: does not build | no value: those inputs are not in the struct's set (the set is "a map") |

The second row is what the book's two pages give together, and the evaluator does exactly
that (`E-NEVER` while compiling; "may have no value" from Rust). Two things went wrong because
of it: the reactive page was written `match ({ self[who for …]: name }) { NotUnique => {}, … }`,
whose `NotUnique` arm can never be taken (`old-forms-fix` gave it a named helper, `by_id`); and
`left.rs` wrote the run-time test "no name has two values" as `not ({ self[…] } is NotUnique)`,
which is never false (now written `[k for [k, _] in xs.distinct].is_unique`). A third is a bug
whatever the answer, below.

*What other languages do.* Python's `{k: v for k, v in xs}` and Rust's `collect` into a
`HashMap` keep the last value; Clojure's `into {}` too. Haskell's `Map.fromListWith` takes a
function to join two values; `Map.fromList` keeps the last. SQL's `PRIMARY KEY` refuses the
second row (an error, not a value). None has two forms that differ only in whether the result
is named.

*Options.*
- **(a) Keep both pages as they are: the anonymous walk is a struct or nothing.** `{ self[…]: v
  }` with a repeated name does not build when it is seen, and a struct Rust runs refuses the
  pairs that repeat one (book, Narrowing: "those givens are simply not in the struct's set").
  A map that may be `NotUnique` is named (`by_id: { users, db[who for …]: name }`). "Walking
  with for" says so. Cost: two forms that read alike and differ on the one case where it
  matters; a `match` on `NotUnique` of the anonymous form is an arm that is never taken (it
  could be refused, as an empty pattern is).
- **(b) A walk on `self` gives the braces their members; it is not a statement `self: W`.**
  Like a rule on `self` (`self[k: S]: T`, a rule over the struct's own keys), the walk is a
  piece of the braces: the struct the braces make has a member for each pair, and when two
  pairs give one name different values, the braces are `NotUnique`, the walk's rule. The
  named form is then the same form, `m: { self[k for …]: v }`, as `m[k: S]: T` is `m: { [k: S]:
  T }` already, so the two cannot differ. Beside other statements (`{ unit: "km", self[k for
  …]: v }`) the members meet as a map and a struct of known fields meet today: a name given
  two values is `NotUnique` ("Values that may be missing"). `{ self: 3 }` stays empty: a
  statement about `self` still narrows. Cost: a walk on `self` is a piece of its own in the
  evaluator (not a `self:` statement), and braces are a struct *or* `NotUnique`, which the
  "self" page must say.
- **(c) Braces are any value their statements fit.** `{}` is every value, not every struct,
  so `{ self: X }` is `X` for any `X` (and `{ self: 3 }` is 3). The two forms agree because
  nothing narrows to structs. Cost: it is the open TODO "whether a struct pattern should test
  the members of any value" (`3` in `{ abs: _ }`), and it changes `(s: {}).self: s` (every value
  would have `self`) and `data`'s walk of `{}`.

*Recommendation:* (b). It is what "Walking with for" already says ("the struct they make"),
it makes the two forms one by construction rather than by a rule about failures, and it keeps
149's `{ self: 3 }`. Until it is decided: the anonymous form stays as the book's two pages
give it (a), `page.graph` keeps `by_id`, and the prelude's `counts` (its names come from
`distinct`, so never twice), `view.rs`'s and `graph-web`'s texts of inputs (written only with
each name once) and the parsers' help are right under either answer.

*Found while looking, a bug under every option.* A field whose value is a map only where its
pairs are unique (`{ self[…] }` from Rust, a value with a test) lost that test on its way to
the outputs: the reactive page in the self form compiled to Rust that kept one of the two names
(`reactive_page::an_id_given_twice_with_two_names_leaves_nobody_known` failed) instead of
refusing the users, as Narrowing says a struct Rust runs does. The lowering makes the test
for an output whose own value carries it (`lower.rs`, `empty_tests`); where it is dropped on the
way from `db` through `match` and `get` to `top` is not found yet. Under (b) the walk carries no
such test, but any other value that has one may lose it the same way (TODO).
(Branch `unique-names`, 2026-12-04: with (b) built for pairs from Rust too, the page is in the
`self` form again and its Rust agrees with the evaluator; the lowering's lost test is still in
TODO.)

**156, decided by the designer (2026-12-03): (a), members every struct has reserve their names**
("ya its reserved, a"). `self` and `entries` are taken on every struct; a struct's own field of
that name meets the prelude's member and, disagreeing, does not build. Keep the set small.

**150 and 156, revised by the designer (2026-12-03): a walk of a struct omits `self`, for now.**
"we could just simply omit it for now and come up with a justification for it." A walk lists a
struct's own members, those beyond what every struct has (`{}`), so a struct read as a map is
walked directly (`for [n, c] in counts`) and `entries` is not needed: it goes. `self` stays
readable by name and is the only reserved name (156). The justification is open: the
candidate is "a walk lists what a struct has beyond what every struct has", defined by `{}`,
not by a name.
## 156. Names chosen during the `.value` migration (raised on branch `no-value`, 2026-12-03; built as below, for the designer to confirm any name)

*What it is.* Question 139 decided one read, the member at a key, with computations as members
given by a rule, and "no `.value`": a computation that was a struct narrowed with its inputs and
read for its answer (`(power: { base: 2, n: 10 }).value`) is now a member of its type where it has
a natural owner (149's form, `(s: Str).split[by: Str]: …`, or a member written in a type's braces), or otherwise a rule read with `[ ]` (`power[{ base: 2, n: 10 }]`).
A computation keeps its name where the name says what it holds; it is renamed where it did not
(a verb such as `insert`), or where it now holds something else.

*How a rule names the steps of its work.* A narrowed struct named its steps as fields
(`nearest_at`'s `unit`, `places`, `whole`, `rest`, `size`). A rule's member is one value, so its
steps are written as braces taken apart by a `match`, the braces' fields reading each other as
any struct's do, and the arm writing the member from the names it takes:

```graph
nearest_at[{ number: Number, to: BinaryFloats, at: Int }]: match ({
    unit:   power[{ base: 2, n: at }],
    places: number / unit,
    whole:  places.floor,
    rest:   places - whole,
    size:   match rest > 1 / 2 or (rest == 1 / 2 and whole % 2 == 1) { … },
}) {
    { size } => match size >= to.top { true => Infinity, false => size },
};
```

One step is `match E { name => … }`. Nothing new: braces are data and a `match` takes them apart;
the braces are needed as the narrowed struct was (every step worked out), so the answers and their
cost are the same. (The braces after `match` are in parentheses: a `{` right after the value a
`match` looks at opens the arms.) Other languages: Haskell's `where`/`let`, Rust's `let` in a block;
the language has neither, and these two forms say it with what it has. *For the designer:* whether
a `where`-like form is wanted later; nothing here needs one.

*The names* (old form, new form):

| Old | New | Why |
|---|---|---|
| `(data: { struct: s }).value` | a walk of `s`, `[[k, v] for [k, v] in s]` | 150, revised by the designer: a walk leaves out what every struct has (`self`), so a struct read as a map is walked as it is; `data` goes (an `entries` member every struct had was built first, then dropped) |
| `(data: { struct: s }).names` | `[k for [k, _] in s]` | the same |
| `(Closed: { fields: S }).value` | `Closed[S]` | a rule whose member is a set ("p is `Closed[{ x: Int32 }]`"); `Closed` completes "x is …" |
| `(zip: { left: xs, right: ys }).value` | `zip[{ left: xs, right: ys }]` | a rule: written as a member of `Cons` (`xs.zip[ys]`, on `first` and `rest`) it gave no member to a list that arrives while the program runs, which the range it is written with does |
| `xs.counts` (a struct keyed by the members) | `xs.counts` (a list of `[member, count]`, in the order the members first appear) | the brief; any member, `-2` included |
| `(insert: { x, into }).value` | `inserted[{ x, into }]` | named for what it holds: the list with `x` put in |
| `(insert_by: { x, into, key }).value` | `inserted_by[{ x, into, key }]` | the same |
| `(order: { a, b }).value` | `order[{ a, b }]` | kept |
| `(law: { name, over, a, b, c }).value` | `law[{ name, over, a, b, c }]` | kept |
| `(holds: { structure: s }).value` | `laws_hold[s]` | named for what it holds; `holds` was also `F64`'s field. (As a member of every structure, `(structure: { samples: List, laws: {} }).laws_hold`, every walk of a struct asked whether it is a structure, which doubled the prelude's parse.) |
| `(holds: { structure: s }).broken` | `broken_laws[s]` | the same |
| `(holds: …).tries`, `.failures` | `law_tries[s]`, `law_failures[s]` | each a rule of its own |
| `has: { x: S, value: E }` | `has[x: S]: E` | a type's `has` is a rule; the evaluator reads it at the value (`setkinds.rs`) |
| `both: { left, right, value: E }`, `either: …` | `both[{ left, right }]: E`, `either[{ left, right }]: E` | the same, read at the pair (`opfields.rs`) |
| `(over.has: { x: v }).value` | `over.has[v]` | |
| `power`, `floor_log` (`_up`, `_from`, `_down`), `valuation` (`_from`), `denominator_from`, `binary_near`, `binary_whole_at`, `binary_scaled`, `binary_whole`, `binary_fraction`, `nearest` (`_size`, `_above`, `_at`), `round`, `end_further`, `ends_apart`, `congruent_both`, `class_holds`, `euclid`, `euclid_s`, `pos_from`, `place_from`, `list_moves` | the same name as a rule, `name[{ … }]` | kept: each names what it holds |
| `(denominator: { number: x }).value`, `(end_place: { end: e }).value`, `(either_all: { sets: xs }).value` | `denominator[x]`, `end_place[e]`, `either_all[xs]` | a rule of one input is read at it, no braces |
| `float_of`, `float_answer`, `ieee_add`, `ieee_mul`, `ieee_div`, `ieee_rem`, `ieee_signed`, `ieee_whole`, `whole_of`, `ieee_narrow`, `reads_as`, `reads_back_as`, `shortest_digits` | the same name as a rule | kept |
| `(ieee_abs: { holds: h }).value`, `ieee_negative`, `ieee_compared` | `ieee_abs[h]`, … | one input |
| `(float_compared: { left, right }).eq` and `.cmp` | `float_compared[{ left, right }]`, the pair IEEE compares, read by `operators.eq` and `operators.cmp` with `ieee_eq` and `ieee_cmp` | one answer per rule |
| `(shortest: { number, to }).text`, `(decimal_text: …).text`, `(decimal_place: …).text`, `(split_from: …).parts`, `(list_moves: …).moved` | `shortest[{ number, to }]`, … | the result field is the member itself (139) |
| `(shortest_at: { … }).reads_back`, `.choice` | `shortest_at[{ … }]`, a struct `{ reads_back, choice }` | two answers of one piece of work: a struct member, read as data |

*Names renamed on the way and kept.* While `entries` was a member every struct had, the fields
of that name were renamed: `SyntaxBraces`'s `entries` is `statements` (as `SyntaxFile`'s; the data
form `Braces` too, `graph_syntax::book::data`), and `tooling.graph`'s `entries` (a file's
`ToolEntry`s) are `file_entries`. Each reads as well as the old one, so they stay. A walk leaves
out what every struct has; `every_struct` is written out (`["self"]`), since a walk of `{}` now
lists nothing, and the parser's `EVERY_STRUCT` agrees with it.

*Not migrated on this branch, and why* (TODO, "Question 156: what is left"):

- **The provided computations** (`join`, `split`, `replace`, `format`, `same`, `get`,
  `starts_with`, `ends_with`, `contains`, `ieee`, `ieee_eq`, `ieee_cmp`, `ieee_neg`,
  `float_display_text`, `float_repr_text`, `program_of`, `program_errors`): the evaluator
  attaches their Rust answers to a definition's field by the definition's name
  (`library::provided_fields`), and the generator recognises `format` and `same` by their
  literal (`graph-codegen/src/events.rs`). As rules or members (`parts.joined[by]`,
  `text.replaced[{ this, with }]`, `text.contains[this]`, …) the evaluator must give a rule's
  member its provided answer, and the generator must read the rule: an evaluator change beyond
  naming, left for its own branch.
- **A number's and a float's own fields** (`binary_of`, `decimal_of`, `number_f64`,
  `number_f32`, `number_zero`, `float_abs`, … `float_repr`): `library::OWN_FIELDS` names them by
  kind; as 149's members (`(number: Number).binary: …`) the table goes, an evaluator change.
- **Literal makers** (`numeral`, `Literal`, `f64`, `f32`, a program's `km: { ..Literal, suffix,
  value }`): `5km` is `(km: { text: "5" }).value` by the language's own sugar (`literals.rs`).
  A maker as a rule (`km[text: Str]: …` with its `suffix`) is a design of its own. `numeral`'s
  steps stay narrowed structs with it: as rules, a literal read while a definition's set is
  declared needs the set of a rule that reads itself (`E-RULE`), which a literal never states.
- **The postlude's passes** (`folds`, `answers`) and `run`'s `update`: read by the evaluator
  through `value` and `now` (`passes.rs`, `settings.rs`); protocol, as `has` was, for their own
  step.
- **`parse.graph`, `tooling.graph`, `lsp.graph`, `tree_sitter.graph`**: converted by script and
  held back. A rule read at a struct key that the evaluator cannot keep by (a long list of
  characters) is taken as a set of keys, so a rule that reads itself there asks for the set of
  its members (`E-RULE`), where the narrowed struct worked its value out (TODO).
- **HTML** (`html_part`, `html_text`, `esc`, `html.graph`, the pages), waiting on `components`
  (133); the notebooks, `display.graph`, `units.graph` and the remaining programs and book
  pages.

*Found and changed in the evaluator* (each small, in `rules.rs`, `twins.rs`, `opfields.rs`,
`setkinds.rs`, `eval.rs`): a struct key of one value is a key as a number is, its member kept per
key (`kept_structs`; it went the way of a set of keys before, and a rule reading itself there was
refused); a type's `has`, `both` and `either` are read at the value or the pair; a walk leaves
out the members every struct has (`owners.rs`, `walked_fields`, the designer's revision of 150);
and a struct the collector forgets keeps the fields that hold plain data (`collect.rs`, so that a
lexer step read again does not work its text out again from the start: the ceiling).

## 157. Is `(name: { … }).value` refused once nothing writes it? (raised on branch `no-value`, 2026-12-03; recommendation taken, to build when the count reaches 0)

*What it is.* After question 139 a computation is a member or a rule. `(name: { … }).value` is
still legal data: narrowing a struct and reading a field of it is what `:` and `.` do, and a
struct may have a field named `value` (an element's `value`, a reading's). What is to decide is
whether the old habit, a narrowed struct read for a field named `value`, gets a word from the
compiler.

*Other languages.* Rust's clippy warns on code that is legal but has a better form
(`clippy::redundant_closure`, with the form in its help); Go's `vet` likewise. None refuses a
field read.

*Options.* (a) Nothing: it is legal data. (b) A warning `W-VALUE-READ` where a definition that
writes `value` and other fields is narrowed in place and read for `value`, its help the rule form
(`name[{ … }]`) or the member form where the definition is a type's. (c) An error.

*Recommendation:* (b): it keeps `value` an ordinary field name (an element's `value` is read as
`input.value` and is no narrowing), and points a reader at the form 139 decided. It is to be built
when no library file, program or book page writes the old form (the library still does: question
156's "not migrated"), so that the warning is never one the library itself gives.
**Taken** (as the brief says). **Built (branch `no-value-2`, 2026-12-04)** once no library file,
program, example or book page wrote the old form (168): `W-VALUE-READ` where a read `(D: { …
}).value` narrows a definition of the program or of a file it includes that writes `value` and
other fields, its help the rule form with `D`'s other fields as the key. Not given for an event
handler (a definition in `EventHandler`: its `value` is its state, not an answer), for a read
the language makes itself (a literal's maker, a pass), nor in the library (`lints.rs`,
`lint_value_read`).

## 158. Printing as operator tables, not fields of the value (raised by the designer, 2026-12-03; open: proposed by the coordinator, not yet decided)

*What it is.* `repr`, `display` and `suffix` are fields a type writes on its own values
(`Vec2: { x, y, repr: f"({x}, {y})" }`), so walking a value lists them and equality and printing
filter them by the prelude's `notation` list. The operators moved to tables (139 C); printing
did not. The designer, on `for [k, v] in v` listing `repr`: "that's the one that bothers me".

**Proposed (not decided; the designer said only that `repr` in a walk bothers them):** printing follows the operators into tables keyed by the value's set:
`operators.repr[v: Vec2]: f"({v.x}, {v.y})";`, `operators.display[m: Money]: …;`,
`operators.suffix[…]`. A value's walk is then only its data; the `notation` list goes; several
libraries may add rules for one set, which meet as any statements do; in Rust they are
`impl Debug` / `impl Display`. To build after the `.value` migration merges.

## 159. Brackets read a value's entries, not its fields (raised and decided by the designer, 2026-12-03; partly reverses 139; the rest open, see below)

**What it is.** Question 139 made `x.name` and `x[key]` one read: `x["title"]` *was* `x.title`.
A value used as a map then collides with its own fields: `m["len"]` is `m.len`, and
`m["self"]` is `m` itself (149). The maps study (artifact "What a Map Is For") asked when a map
is needed at all. The designer proposed a map built like a list:
`Map: { entries: {…}, len, keys, values }`, read `m[key]` as a list is read `xs[1]`.

**Decided (designer, 2026-12-03):** "`x["title"]` is not `x.title` anymore, just like `x[0]`
is not `list.0`." Brackets read a value's **entries**; `.` reads its **fields**; the two never
meet. A list's entries are its positions (as today: `xs[0]` is no field of `Cons`).

**Consequences that follow directly:**
- A rule `name[k: S]: T` writes `name`'s entries, and `name[x]` reads one; `double[4]` is
  unchanged.
- A member every value has (`self`, and printing's `repr` while it is a field) is a field, so
  no key a rule or a map is read at reaches it: `operators.repr["self"]` and `m["self"]` read
  data.
- The book's "Reading a field by its name" (`point[which]`, 139's table) no longer holds as
  written.

**Decided (designer, 2026-12-03, after the design page "Entries and Fields",
https://claude.ai/artifact/WgGxP8ETLiRZxer2GE2zPe):** "I think it's worth committing to the
self[]: rule - it's pretty neat." A record has **only the entries it writes**: a rule or walk in a
key after a name (`name[k: S]: T`), or `self[…]: v` inside braces. A record may have fields and
entries side by side, and they never meet; this is how a record has keys and values from data
"just like maps" (the designer's aim). A record that writes none has no entries: `point["x"]` does
not build, and its help names `point.x`. There is no separate map kind, no `()` literal and no
`Map` declaration needed to tell one apart.

```graph
stock: {
    owner: "Ann",                               // a field
    self[item for [item, n] in counts]: n,      // entries, from data
};
stock.owner;      // the field
stock["owner"];   // the data at "owner", if any: never the field
```

**And (designer, the same day): "for lists, iterables, maps".** The `self[…]` rule is how all
three are written:
- **Lists** are records whose entries are at `0..len`, in place of `Cons`/`Empty`:
  `List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..] }`. `[a, b]` is short
  for `{ len: 2, self[0]: a, self[1]: b }`; `[x, ..rest]` stays as a pattern (len at least 1, `x` at
  0, `rest` the slice); a slice must be a view, not a copy.
- **Iterables:** `for` walks a value's entries (a list's in position order, any other's as
  `[key, value]` pairs), never its fields.
- **Maps** are records with entries; there is no separate map kind.

**What `self[…]` means (designer's words, the same day):** "self[] which essentially says -
iteration and the [] operator on self use this, like an iterator." A value's `self[…]` statements
are the one place that says what `for … in x` walks and what `x[k]` reads, as `Index` and
`IntoIterator` together are in Rust, or `__getitem__` was Python's first iteration protocol.

**Fields by a worked-out name (designer, the same day: "I think b ... for now"):** `fields`, a
field every struct has that the core provides: a struct's fields seen as entries. It is the one
exception to CLAUDE.md's "no compiler-provided fields", because seeing a struct's field names
cannot be written in the language. `self` stays the prelude's rule `(s: {}).self: s`. `fields` is
now a reserved name on every struct, beside `self` (156). Taken over `.*` (notation, reserving no
name) and over a prelude `fields` on top of `.*`.

```graph
[k for [k, _] in point.fields];                          // walk the fields
point.fields[which] or 0;                                // one by a worked-out name
GlobalAttributes: { fields[k: "class" | "id" | …]: … };  // a rule over field names
Point3: { fields[axis for axis in ["x", "y", "z"]]: F64 };      // fields written by a walk
```

**Built, phase 2 (branch `lists-entries`, 2026-12-04):** lists are records with entries at
`0..len`, `List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..], … }` and
`NonEmpty: List: { len: > 0 }`; `Cons` and `Empty` are gone; `rest` is a view. Taken along the
way: a record is a list only when `List` made it (163 (a)), `min` and `max` of `[]` do not
build (164 (a)), lists compare by their entries (161). IMPLEMENTATION_LOG "Lists on entries".

**Still open after that** (the designer has not answered them):
- Whether `Map` is a prelude set giving `keys`, `values` and `len` to a value with entries.
- 150, 155, 156 and 158, as the page sets out.

**The original open points:**
1. What a plain struct's entries are: none unless it says so, or its fields, written where.
2. What `for [k, v] in x` walks: entries (as a list walks positions), and then how a struct's
   fields are walked for reflection (CLAUDE.md: `for [name, value] in s`).
3. How a field is read by a name worked out while the program runs (`point[which]`, html
   attributes, Rust names), if it still can be.
4. Whether `Map` is its own type (`entries`, `len`, `keys`, `values`) or any value with
   entries, and how one with keys like `-2` or a struct is written.
5. What this leaves of 150's stopgap (walks omit `self`), 155 (NotUnique), 156 (reserved names)
   and 158 (printing as tables).

## 160. An included library's check: made in every program, made once and kept, or skipped where unused? (raised by branch `eval-memory`, 2026-12-03; DESIGN_OPTIMIZER §12.12; open, for the designer)

*What it is.* Question 151 decided **lazy work, strict checks**: nothing is worked out unless
it is read, but a field that can never have a value is a build error whether or not anything
reads it (book, "Everything is lazy": "Every value is checked, not just the ones that are
reached"). The compiler does this by checking every name of the program and of every file it
includes (`check_names`, `check_one` in `book/mod.rs`): each is worked out far enough to see
that it is not empty.

For a library that is most of the cost. `include "html.graph";` and `x: 1 + 2;` take 165 ms to
check, where the target is under 20 ms. About two thirds of it (some 110 ms) is checking
html.graph's own ~290 definitions (`html_attributes`, `is_attribute`, `attrs_of`, `variant`,
`keyed_row`, `keyed_changes`, the element kinds `Button`, `Input`, `Table`, …), none of which
this program reads, and the same check is done again in every program that includes the file.
html.graph's text is the same each time, so in most programs the answer is the same each time.

Getting near 20 ms needs one of two changes:

- the library's check is **made once and kept**, and each program reuses the answer; or
- the definitions of an included library that a program **does not use are not checked**.

Neither is enough alone: with no library check at all, about 55 ms of other work is left (the
reading, the lowering, the evaluator's general cost, §12.8). But without one of them the target
cannot be reached. The question is which of the two is allowed under "strict checks".

*What exists today.* A per-thread record, `CHECKED` (`book/mod.rs`), already keeps the answer for
an included file within one process. The key (`Ev::scope_key`) is the file's text, the names it
makes and the files it includes. In another program in the same process that includes the same
file, its names are not checked again. The answer is kept only if the check said nothing: a file
that gave a warning is checked each time, so the warning is said again. This helps the web REPL,
the language server and the test binaries. It does not help `cargo graph lint`, which checks one
program and exits, and that is where the 165 ms was measured. The prelude is already outside
every program's check: `check_names` walks only the program and its included files (`n_user`),
and the library is loaded after them.

*Examples.*

1. **A slip in the library.** Say html.graph's author writes `variant` with a field that can
   never have a value:

   ```graph
   variant: { name: Str, choice: Str,
       class: name + 1,          // a text plus a number: no value, for any name
   };
   ```

   Under strict checks this is an `E-NEVER` at `variant`, whatever reads it. If unused
   definitions are skipped, a static page that writes no styled button builds without
   complaint. A second program that writes `Button: { look: "outline", … }` reads `variant`
   and fails with an error inside html.graph. That program's author did not write the error,
   and it appeared when they changed one field of their own program.

2. **A library changed by the file that includes it.** A path statement adds a piece to a name
   of another file "for the whole program" (book, "Where a name is looked for"). htmx.graph
   includes html.graph and does exactly this:

   ```graph
   html_attributes.hx_get:   {};
   added_attributes.hx_get:  Str;
   ```

   In a program that includes htmx.graph, html.graph's `html_attributes` and `added_attributes`
   hold more than they do in html.graph alone. So do the definitions that read them:
   `attribute_names`, `added_attribute_names`, `AddedAttributes`, `is_attribute`, and `Element`,
   which `AddedAttributes` narrows. An answer kept from checking html.graph alone does not
   cover those definitions in this program. If the program adds `added_attributes.hx_get:
   Int32;`, the field meets `Str` and is empty, so `added_attributes` has a field that can
   never have a value. Strict checks refuse this program even if it writes no element. Skipping
   unused definitions builds it, because nothing reads `added_attributes`. `variant`,
   `keyed_row` and `keyed_changes` read none of the narrowed names, so the same program
   changes nothing about them.

3. **A tiny program.** `include "html.graph"; x: 1 + 2;` reads no definition of html.graph.
   Skipping unused definitions makes its check cost nothing. A kept answer makes it cost
   nothing too, because no statement of the program narrows an html.graph name.

*What other languages do.*

- **Rust.** A crate is checked in full once, when it is compiled. Every item is type-checked
  and borrow-checked, used or not; dead code only gives a warning. Its interface (`.rmeta`,
  `.rlib`) is kept in `target/`, and crates that depend on it read the interface without
  checking its bodies again. `std` comes already compiled with the toolchain. Generic code is
  also checked once, but a few errors appear only when the code is instantiated with a
  dependent's types ("post-monomorphization errors"). This is the closest analogue to example
  2: a library definition whose meaning depends on what the program says. Cargo hides a
  dependency's warnings (`--cap-lints allow`), so they reach the library's author, not its
  users.
- **TypeScript.** A library ships `.d.ts` declaration files, so its bodies are never checked
  again. `skipLibCheck: true` also skips checking the `.d.ts` files themselves, and it is widely
  turned on for speed. It is the one common opt-out here, and it has a known cost: two
  conflicting `@types` versions, or a declaration broken by a newer compiler, pass silently
  until a program uses the broken part, and then the error points into `node_modules`.
  Incremental builds keep answers in `.tsbuildinfo`.
- **Haskell (GHC).** Compiling a module writes a `.hi` interface (types, exports, unfoldings),
  and importers read only that file. GHC decides when to recompile from fingerprints of each
  entity a module uses: a module is checked again only when something it actually uses has
  changed. That is per-definition invalidation. Installed packages, `base` among them, come
  compiled.
- **OCaml.** A `.cmi` is the compiled interface; importers check against it. Each `.cmi`
  carries a digest, and a stale one is refused ("inconsistent assumptions over interface"),
  never used silently. dune can also share a cache of results across builds.
- **Elm.** Each package version is compiled once into `~/.elm/…/artifacts.dat` (typed
  interfaces and code) and shared by every project on the machine; a project's own modules are
  kept in `elm-stuff/`. Every module is type-checked in full. Elm removes dead code only from
  the JavaScript it writes, never from what it checks.

Common ground: each of these checks a library **in full, once**, keeps an interface, and checks
it again only when something it depends on changes. Removing unused code is a code-generation
step, never a checking step. The only exception, `skipLibCheck`, is opt-in and is known for
hiding errors until a user reaches them. What is particular to this language is example 2: a
program can narrow a library's names, so whether a library checks cleanly can depend on the
program, as a generic's instantiation can in Rust.

*Options.*

- **(a) Check every included definition in every program (today).** This is strict, and the
  answer never depends on anything earlier. Errors: a library slip is reported in every program
  that includes the library, at the `include` that brought it in (`check_one` moves the place
  there). The REPL pays the whole library on its first round and then uses `CHECKED`. Speed:
  about 110 ms of the 165 ms stays, so the 20 ms target is out of reach. Self-hosting: nothing
  to add. The cost is only "fixed" by the evaluator becoming 5 to 8 times cheaper (§12.8), which
  is needed anyway but is far off.

- **(b) Skip the definitions of an included file that the program does not use.** "Used" means
  reached from the program's names by reads, through the rules that narrow what it reaches
  (`GlobalAttributes` and `AddedAttributes` narrow `Element`), through its exports, and through
  whatever the postlude's passes read through `main`.
  - **This weakens "strict checks".** A library definition that can never have a value builds
    in every program that does not read it (example 1), and so does one emptied by the
    program's own narrowing (example 2). It is 151's laziness (b), the option the designer
    turned down, applied to libraries only.
  - It needs a rule that treats a file differently depending on where it comes from: the
    program's own file is checked whole and an included one only where it is read. CLAUDE.md
    says "There is no special module rule" and "No special-case rules".
  - Whether a program builds would depend on what it reads. Adding one read can surface an
    error in code the user never wrote, as with `skipLibCheck`.
  - Variant (b2): the library is also checked in full on its own (its tests, its author's
    lint), so only example 2 is lost. That is narrower, but it is still a weakening, and it is
    the case where the user, not the library's author, caused the error.
  - Speed: proportional to what is used, so near zero for a tiny program; a real page reaches
    the rendering core and the element kinds it writes.
  - REPL: a card's library error appears and disappears as the cell's reads change.
  - Self-hosting: a reachability pass over `file.program`. Because it changes which programs
    build, it is a rule of the language, not a pass: passes may change cost, never meaning (§4).

- **(c) Check each library once, keep the answer, and check again in a program only what the
  program changes.** A library's check is made with nothing outside it but the prelude, and its
  answer is kept per definition (it said nothing, or what it said). In each program, a
  definition is checked again only if it is in the slice the program changes:
  - the names that statements from outside the file narrow (`html_attributes`,
    `added_attributes` in example 2);
  - every definition that reads one of them, transitively (`attribute_names`, `is_attribute`,
    `AddedAttributes`, `Element`, …);
  - anything a rule of an enclosing file states about what it holds at any depth, if such a
    rule can reach an included file's definitions.

  The rest keep the kept answer and are worked out only where read.
  - **This does not weaken "strict checks"**, as long as the slice is found completely: each
    program gets exactly the answer (a) gives, so an agreement test can compare (c) with (a)
    on every program in the repository, as CLAUDE.md asks of every shortcut.
  - The kept answer must be keyed by everything that went into it: the library's text, the
    texts of what it includes, and the prelude (or the compiler's version). A mismatch means
    checking again, never reusing silently (OCaml's digests).
  - Errors: a slip of the library alone is reported once, at the library's statement, to
    whoever checks the library first. A program that includes a broken library fails at the
    `include` with the library's error, as Cargo stops on "could not compile `dep`". An error
    caused by the program's own narrowing (example 2) is reported at the library definition,
    with the statements that emptied it as the reason (the program's `added_attributes.hx_get:
    Int32;` beside `htmx.graph:30`). Sub-choice: a library's
    warnings go to its author, not to every program (Cargo's `--cap-lints`), instead of today's
    "checked again each time, to say it again".
  - Where the answer is kept is a second, smaller choice:
    - **(c1) per process:** what `CHECKED` does now, made per definition with the slice. This
      helps the REPL, the language server and the tests, but not `cargo graph lint`.
    - **(c2) when the library is built:** for the libraries that ship with the compiler (the
      prelude, html.graph, htmx.graph, the events library). Either a crate's build checks
      them, or a fast-tier test checks each one in full and the compiler trusts a shipped
      text only when its hash matches the tested one. This is how `cold-speed` already reads
      the library's tree when the compiler is built, and how `std` ships with rustc. It counts
      as compiling from zero, because nothing depends on an earlier run of the user's.
    - **(c3) on disk, keyed by the library's text,** for a user's own libraries (like
      `target/` or `~/.elm`). The ROADMAP records the designer's direction that compiling
      from zero must be fast and that "caching earlier results does not count", so (c3) can be
      a convenience but cannot meet the target.
  - Speed: a program that narrows no library name pays nothing for the library's check. A
    program that includes htmx.graph pays for its slice of html.graph.
  - REPL: its first round is free under (c2). A cell that narrows a library name re-checks only
    that name's slice, correctly; today's per-file key re-checks the whole narrowed file (see
    below).
  - Self-hosting: keeping a check is memoizing a computation that depends only on its inputs,
    `check` of a file in its context. That is what `build: { memoize }` already says about any
    value (§5): it changes how the answer is reached, not what it is. The slice is the
    "what each definition reads" relation that `file.program` and `tooling.graph`'s references
    already compute. Only (c3) needs the language to read and write files (question 140's
    outside world).

- **(d) The prelude made explicit too.** Whatever is chosen, the prelude already sits under
  (c2) or (b2) by default: no program checks it. Its strictness rests on whatever checks it
  whole, and this question should name that place (a fast-tier test that every prelude name
  has a value, or the build).

*Which options weaken "strict checks":* (b) and (b2) do: a field that can never have a value
builds when nothing reads it. (a), (c) in all three placings and (d) do not. (c) weakens
strictness only if its slice is found wrong, and the agreement test against (a) is what guards
that.

*Recommendation:* (c), kept per process (c1, extending today's `CHECKED` from per file to per
definition with the slice) and when the library is built (c2) for the libraries that ship with
the compiler. Add an agreement test that (c) gives (a)'s errors on every program in the
repository, including one that narrows an html.graph name to empty, as in example 2. Send a
library's warnings to its own check, not to every user. Leave (c3) for later, as a convenience.
Do not take (b): it is 151's rejected option in another form, and it needs a rule that depends
on where a file comes from. Take (d) along with (c). The rest of the gap to 20 ms (about 55 ms)
is the evaluator's cost (§12.8), whichever is chosen.

*Found while looking, since fixed (branch `checked-key`).* `CHECKED`'s key for a file was its
text, its names and what it includes, so a path statement from another file that narrows one of
its names was not part of it, and a definition reading the narrowed name below its top level was
skipped in a process that had checked the file alone (the htmx case itself was caught, by the
program's statement checked as a condition). The key now also holds every file outside it whose
statements narrow what it holds; a file the program's own file narrows has no key and is checked
every time. That is (c1) at the grain of files, not definitions.

## 161. How library code that takes any value sees its entries (raised building 159 on branch `entries`, 2026-12-03; recommendation (a) taken for now, for the designer)

**What it is.** Since 159, a walk lists a value's entries and `s.fields` its fields, and a walk
of a struct that writes no entries does not build. Some library code is written for *any*
struct and wants everything the value holds: `same` and `equal_by_fields` (comparing two
values), `ordered_by_fields`, `json_struct` in `notebook.graph` (a value as JSON), a page's plain
copy of an element. Before 159 they walked `s`, which listed every member. Now they walk
`s.fields`, which never lists an entry, and they cannot also walk the entries: for a value
with none that walk does not build, and nothing in the language asks whether a value has
entries.

```graph
a: { self[k for [k, v] in [["x", 1]]]: v };
b: { self[k for [k, v] in [["x", 2]]]: v };
s: (same: { a, b }).value;   // true today: `same` compares fields, and neither has any
```

**What other languages do.** Rust's `#[derive(PartialEq)]` compares every field, a `HashMap`
field included, because the map is a field; a type with an `Index` of its own compares only
what its own `PartialEq` says. Python's dataclass `__eq__` compares fields; a `dict` subclass
compares its items. JavaScript's structural comparisons (`node:assert.deepStrictEqual`) walk
own properties and, separately, a `Map`'s entries, telling the two apart by the kind.

**Options.**
- (a) Library code over any struct compares and writes fields only; a kind whose entries matter
  says how its values compare with a rule of `operators.eq`, as any kind may (146). Nothing new;
  two maps with different entries compare equal under `same` until such a rule is written.
- (b) A walk of a struct that writes no entries gives `[]`, not an error. Generic code walks
  both. This takes back point 3 of 159 ("a value with no entries does not build when walked")
  and its help, which catches `for [k, v] in point` written for fields.
- (c) A test in the language for "writes entries" (`x is Keyed`, a set the prelude writes): it
  cannot be written today, since only the core sees which members are entries, so it would be
  a second core-provided member beside `fields`.
- (d) Values with entries compare by their entries in the core (as the evaluator's own
  `known_same` already does when it asks whether a walk gave one key two values).

**Consequences.** (a) is silent for maps compared by `same`; (b) loses an error that catches a
common slip; (c) widens the one exception CLAUDE.md made for `fields`; (d) is magic the
language does not state.

**Recommendation.** (a) for now, the conservative one: nothing is added, and the gap is written
down (book, "Built, with limits"). Revisit with phase 2, when lists are rebuilt on entries and
`same` must compare a list's entries anyway: (b) or (c) then has a second user.

**Phase 2 (branch `lists-entries`, 2026-12-04): lists compare by their entries, and (a) stays
for every other value.** A list is now a record whose entries are at `0..len` (159), so
comparing two lists by their fields alone would compare `len` and nothing else. The
conservative choice that works needs nothing new: a list is told apart from other records by
what made it (the prelude's `List`, as before by `Cons` and `Empty`), and both ways of
comparing already read a list's entries:

- `==` (and `<`, `is_unique`, `distinct`, `count`) compares two lists position by position, as
  it did: the members kept at each position, which are the list's entries. A record written
  out as a list, `List: { len: 2, self[0]: 10, self[1]: 20 }`, compares as the list `[10, 20]`.
- `same` keeps its arm `[_: List, _: List]`, which compares `len` and then `first` and `rest`,
  that is the entries at `0`, `1`, … in turn; the arm for any other struct still compares
  fields only.

So (b) and (c) still have no second user: generic code meets a list through `List`'s own arm,
never through `.fields`. Two other records with different entries still compare equal under
`same` until a kind says how its values compare (a rule of `operators.eq`), as (a) says.

## 162. `{}` read at a key: `None`, or "does not build"? (raised building 159 on branch `entries`, 2026-12-03; recommendation (a) taken for now)

**What it is.** 159 decided that a struct that writes no entries has none, and that
`point["x"]` does not build, its help naming `point.x`: the error catches a field read with
brackets. A component that is given a map later declares the field as braces that say
nothing, `db: {}` (the reactive page's `UserProfile`, `db[user_id] or Missing`), and is checked
before it is given one. Under the rule as written, `db[user_id]` does not build there.

```graph
UserProfile: Span: { db: {}, user_id: Str, user: db[user_id] or Missing, … };
```

**Other languages.** TypeScript's `{}` type has no index signature: `db[k]` is an error until
`db: Record<string, string>`. Python's `{}` is an empty dict and `d.get(k)` is `None`.

**Options.**
- (a) `{}` (no field, no entry, nothing said) is read at any key as `None`: the error is the
  help for a field read with brackets, and braces with no field leave nothing to confuse. A
  map given later replaces it.
- (b) The rule as written: the field is declared as a set of maps, `db[who for [who, name] in
  [[Str, Str]; _]]: name` (what a walk of pairs gives). It builds in the evaluator, but the
  Rust for the reactive page does not yet lower a read of such a field met with a map from Rust
  (`E-UNSUPPORTED`, "a position that is a set of many positions").
- (c) A prelude set for "any value with entries", read `None` at every key until given.

**Recommendation.** (a) for now: it keeps the reactive page and its Rust as they were, and
reads the same as any key with no entry. (b) or (c) once a set of maps is told apart from a
rule (TODO, "Build 159, phase 2").

## 163. A record that writes a list's `len` and entries without `List:`: is it a list? (raised building 159 phase 2 on branch `lists-entries`, 2026-12-04; recommendation (a) taken for now)

**What it is.** 159 decided that a list is a record whose entries are at `0..len`, `List: { len:
Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..] }`, and wrote "`[a, b]` is short for
`{ len: 2, self[0]: a, self[1]: b }`", without `List:`. Every field a list has besides its `len`
and its entries (`first`, `rest`, `sum`, `sorted`, …) is written in `List`. Braces that say
only `len` and two entries are open like any struct, and nothing in them says they are in
`List`. So either the record becomes a list by its shape, or it is a list only when it says so.

```graph
a: { len: 2, self[0]: 10, self[1]: 20 };
b: List: { len: 2, self[0]: 10, self[1]: 20 };
a.sum;          // (a): does not build, `a` has no `sum`; (b): 30
b.sum;          // 30 either way
a == [10, 20];  // (a): does not build, `a` has no `==`; (b): true
```

**Other languages.** Python and JavaScript make a sequence by its kind, not its shape: a dict
`{0: "a", 1: "b", "length": 2}` is no list, and JavaScript's "array-like" objects need
`Array.from` to get the array methods. TypeScript types structurally, so an object with
`length` and numeric keys fits `ArrayLike<T>` but not `T[]`, whose methods it lacks. Go and
Rust need the type named.

**Options.**
- (a) Only a record `List` made is a list (`b`), as before only a struct `Cons` or `Empty`
  made was ("a struct with `first` and `rest` and nothing else is not a list"). Brackets are
  short for the record of `List`, `[a, b]` for `List: { len: 2, self[0]: a, self[1]: b }`.
  Nothing is decided by a shape; a program's own record with a `len` field and entries keeps
  its meaning.
- (b) Any record whose fields are only `len` and whose entries are at `0..len` is a list. It
  takes a rule that looks at which fields a record writes (a rule over shapes), and a record
  a program means as a map with a `len` field would become a list.

**Recommendation.** (a), the conservative one: it is what the old shapes did, adds no rule,
and the evaluator tells a list by what made it (`struct_is_list`). The book (Lists) writes
the shorthand with `List:`.

## 164. `min` and `max` of the empty list, now that `List` is one definition (raised building 159 phase 2 on branch `lists-entries`, 2026-12-04; recommendation (a) taken for now)

**What it is.** Before 159 the empty list was `Empty`, which wrote no `min`, `max`, `min_by` or
`max_by`, so `[].min` did not build, and a list that may be empty (`xs: [Int32; _]`) had to be
narrowed to `Cons` first. Now one definition, `List`, writes every field, so each has to say
what it is for a `len` of 0. The designer's `first: self[0]` makes `[].first` `None`, the entry
at a position the list does not have. `min` has no such entry to read.

```graph
[].min;                                 // (a): does not build; (b): None
g: { xs: [Int32; _], low: xs.min };     // (a): does not build; (b): `low` is Int32 | None
h: { xs: NonEmpty: [Int32; _], low: xs.min };   // Int32 either way
```

**Other languages.** Rust's `Iterator::min` gives `Option<T>`; Haskell's `minimum []` is an
error at run time, and `Data.List.NonEmpty` gives a total `minimum`; Python's `min([])` raises
`ValueError` unless given a `default`.

**Options.**
- (a) `min: match len { 0 => never, … }`: the empty list has no `min`, as before. `[].min` and
  `min` of a list that may be empty do not build ("needs a list known not to be empty"), and
  `xs: NonEmpty` is how a program says it is not empty.
- (b) `min: match len { 0 => None, … }`, as `first`: `xs.min or 0` reads a list that may be
  empty, and `None` must be matched before anything reads into it (147).

**Recommendation.** (a) for now: it keeps what programs and tests already rely on, and moves
nothing from "does not build" to "a value to match". (b) reads like `first` and like Rust's
`Option`, and is a small change if the designer prefers it: the four fields' arm `0 => never`.

## 165. The outside world as built: the names, how a held value is let go, and a value that comes back (raised building 140 and 141 on branch `outside-world`, 2026-12-04; recommendations taken, for the designer to confirm)

**What it is.** Questions 140 and 141 decided that the outside world is asked, never read: a
value sends a request to a value outside the program (`files`, `env`, `args`, `clock`) and the
answers come back to it as events; a value that holds something open (a file written to, a
watched variable) is a value with an identity, opened when it is made and closed when it stops
being part of the program. Building it (`events.graph`, "the outside world"; the hosts' side,
`graph_compiler::book::world`) needed four choices the decisions do not make.

```graph
settings: FileText: { id, path: "settings.toml" };       // asks at its first look
log:      FileLines: { id, path: "app.log" };            // `log.count` keeps no line
out:      OpenFile: { id, path: "out.log", mode: Append };
home:     EnvWatch: { id, name: "HOME" };
Note:     { id, text: Str };
writer:   EventHandler: { id, send: match event { n: Note => Write: { to: out, text: n.text }, _ => None } };
panel:    match switch.on { true => { home: EnvWatch: { id: id[switch.events.len], name: "X" } }, false => None };
```

**A. The names.** 140 wrote the protocol's events (`Opened`, `Chunk`, `Line`, `Ended`,
`Failed`, `Written`, `Found`) and its members (`files.read`, `files.write`, `env.get`,
`args.get`); the rest was named while building, each for what it is:

| Decided | Built |
| --- | --- |
| `sends: files.read[{ path }]` | `send: files.read[{ path }]`: `send` is the handler's field (`sends` would be a field nothing reads); the member is a rule of `files`, giving `ReadFile: { to: files, path }` |
| `Chunk: { text }` (or `Line: { text }`) | both, by two requests: `files.read` answers `Chunk`s, `files.read_lines` (`ReadLines`) a `Line` each, read one at a time by the host, so a count over lines is a loop in constant memory |
| `Failed: { reason: NotFound \| Denied \| … }` | `Failed: { reason: NotFound \| Denied \| Missing \| IoError, message: Str }`: the reasons are plain ids (an `enum` in Rust); `message` is what the system said, for a person (`""` when nothing) |
| `env.get` answers `Found: { value }` or `Missing` | `Failed: { reason: Missing }`: an event is a struct with the id of its kind, and the prelude's `Missing` is a bare id; a fold's value is `Missing` itself (`EnvWatch`'s `value`) |
| `args.get` answers with the arguments | `Arguments: { list: [Str; _] }` |
| the folds `whole_text`, `lines` | `FileText` (`text`, `status`, `reason`) and `FileLines` (`lines`, newest first as `events` is; `count`; `status`; `reason`); `status` is `Waiting`, then `Loaded` or `Missing` |
| `OpenFile: { path, mode: Append }`, `Write: { text, to: log }`, `Close: { to: log }` | as decided; it opens with `OpenRequest: { to: files, path, mode }`; modes `Append` and `Replace` |
| `EnvWatch: { name }` | as decided; it subscribes with `WatchEnv: { to: env, name }` |

`html.graph`'s SVG element `Line` became `SvgLine` (as `SvgPath`, `SvgText` were, question 154):
a program that includes the HTML library would otherwise hide the file's `Line`.

**B. How a held value is let go.** The decisions say the runtime closes a held value when it
stops being part of the program. Something must say *what* closing it sends.

- (a) **The value writes it**: `closing: Close: { to: files }`, a field of `OpenFile` and
  `EnvWatch` in the library. The runtime works it out each time the value looks, and when a
  walk of the program no longer reaches the value, sends what it was, from the value. Opening
  is the value's first look (`Init => OpenRequest: { … }`), so both ends are written in the
  language and the host carries out ordinary requests.
- (b) **The runtime tells the host a value is gone** (one event of the runtime's own for every
  handler gone), and the host lets go of what it holds for it. Nothing is written, but every
  row deleted sends it, and the host must know what each kind held.
- (c) **A last step**: a handler gone takes one more step with an event of the library's
  (`Gone`), as `Init` is its first, and its `send` says what to send. Symmetric with `Init`,
  but the step is worked out for a value no longer in the program.

React's effect returns its cleanup beside its setup (a); Rust's `Drop` is the type's own (a);
Elm diffs the subscriptions (b, the runtime knows each kind). **Recommendation: (a)**: built.

**C. A value that comes back at the same place.** 141 says appearing again makes a new
subscription. A value's identity today is its path (`panel → home`), and a value that comes
back at the same path is the same value: its input still holds what it took, so it takes no new
first look and asks for nothing. Options: (a) wait for question 136 (identity by path), and
meanwhile key the id by what brings it back (`id[switch.events.len]`, as in the example): a new
id is a new value, which subscribes; (b) the runtime empties the input of a value gone, so that
it comes back with nothing taken (every value gone forgets, rows included). **Recommendation:
(a)**: built that way; the book says how.

**D. Who hears a held file's answers.** `Write: { to: out }` goes into `out`, which sends it on to
`files`; the answers (`Written`, `Failed`) come back to `out`, the value that sent the request
on (its `written`, `open` and `reason`), not to the value that wrote. An event carries no
`from` a program can read, so the writer cannot be answered without one. **Recommendation:**
keep it; a writer reads `out.written` or `out.reason`.

## 166. How does a page program know that a browser left? (raised moving htmx-demo onto the current runtime, 2026-12-04; open, for the designer)

**What it is.** A page program hears a browser arrive: the host hands a `Connected` into
`html.graph`'s topic `connected`, and `BrowserPage` sends that browser the page. Nothing tells
the program that a browser went away (a tab closed, a laptop asleep). The htmx demo shows
"Watching: 2", how many browsers have the page open, and gets it by a topic of its own that its
hand-written host fills (`Watching: { now: 2 }` into `watching`, counted in Rust as server-sent
event streams open and close). A generated page app (`graph!`, served by `graph_html::serve`)
has no such host: `serve` hands the program the browser's events and `Connected` only, so the
demo cannot move there with its count, and no page program can say "who is here" in the
language.

```graph
// what the demo writes today, the count made in Rust
Watching: { id, now: Int32 };
watching: [Watching; _];
viewers:  { now: match watching { [w, ..] => w.now, [] => 0 } };

// with the browser's leaving handed in by the host (option (a) below)
viewers: { now: [c for c: Connected in connected].len - [d for d: Disconnected in connected].len };
```

*Other languages.* Phoenix LiveView's `Presence` sends a diff of joins and leaves per topic,
and a LiveView's `terminate` runs when its socket closes; Elm has no server side; a Rust
WebSocket server (axum) sees a stream end and drops its state.

*Options.*
- (a) **A kind for leaving**: `html.graph` gains `Disconnected: { id, conn: Id }`, handed into
  `connected` by the host when the stream of the browser `conn` ends; the program counts or
  matches them as any events. Symmetric with `Connected`; `serve` and every browser host send it.
- (b) **A browser is a held value** (question 165 B, the outside world): a `Connected` is a
  value the host holds, and its going is that value's `closing`. Fits 165, but a browser is not
  opened by the program, so there is nothing of the program's to hold it.
- (c) **The program's own topic, filled by Rust** (as the demo does): `serve_with` gains a way
  for the user's Rust to hand in events of the program's own kinds (a channel the loop reads
  between requests). Nothing in the language changes; every program that wants a count writes
  the counting in Rust.

*Consequences.* (a) changes `html.graph` and every browser host (the REPL's pages too), and a
program reading `connected` must say how long it keeps it (a count keeps two numbers). (c) keeps
the knowledge of the connection in Rust, against "do as much as possible in the language".

*Recommendation:* (a), with (c) as well for events a page program's host hands in that are not
the browser's (a clock, a message queue).

## 167. A rule's key tests what it is given; a narrowed struct narrowed it (raised on branch `no-value-2`, 2026-12-04; recommendation (a) taken for now, for the designer)

*What it is.* A computation written as a struct narrowed with its inputs narrowed each input by
the set the definition wrote: `(parse_first_char: { t }).value` with `parse_first_char: { t:
ParseToken, value: … }` made `t` a `ParseToken` (and gave it the computed fields `ParseToken`
says, as `file: ToolFile` gave a `{ path, statements, outside }` the fields `names`, `index`,
…). Written as a rule, `parse_first_char[{ t: ParseToken }]: …`, the key is a *pattern*, and a
pattern tests: read at a key it does not fit, the member is `None` (139: "a key no rule covers
gives `None`"), and with 147 every read of a member that may be `None` must be matched first.
In `parse.graph` most inputs come from untyped lists (`[t, ..] => parse_first_char[{ t }]`), so
every such read became `SyntaxPlace | None` and did not build (`E-MAY-FAIL`). Two smaller
findings of the same kind: a name in a key pattern that is a name visible around (a library
name: `esc`, `files`, `order`) is read, so the key is tested against that value instead of
naming the field; and (found while converting, not understood) a struct key walked by a typed
pattern sometimes did not fit where each of its fields fit, from one run to the next (TODO).

*Examples.*

```graph
// before: the struct narrows t to a ParseToken
parse_first_char: { t: ParseToken, value: SyntaxPlace: { lo: t.lo, hi: … } };
x: (parse_first_char: { t: some_token }).value;
// as a rule with a typed key: `None` where `some_token` is not known to be a ParseToken
parse_first_char[{ t: ParseToken }]: SyntaxPlace: { lo: t.lo, hi: … };
// as built: the key names its fields; what is given is what the body reads
parse_first_char[{ t }]: SyntaxPlace: { lo: t.lo, hi: … };
```

*Other languages.* Rust and Haskell check an argument's type where the function is called;
nothing is narrowed and nothing is `None`. Clojure's spec and Python's annotations do not
narrow either. Pattern-matching function heads (Erlang, Elixir, Haskell's equations) test, and
a call no head matches is an error at run time.

*Options.* (a) Keys by their names only, the sets said in the doc comment, callers that need a
narrowed value narrowing it themselves (`file: ToolFile: { … }`); taken for the five tool files
and `html.graph`. (b) Typed keys, and every caller proves its key fits (a `match` first), as 147
asks of any `None`. (c) A key pattern that narrows instead of testing, `[{ t: ParseToken }]`
meeting what is given with `ParseToken` as a narrowed struct did: a language change to 139.
(d) Rename around the test-by-name hazard only, keeping types where callers are typed.

*Consequences.* (a) loses the check a typed input gave (a wrong key is found where the body
reads it, not at the read) and the computed fields a narrowing gave; it is what the language
says today, and the `{ a, b }` form is also the one the value interpreter reads as a use
(`interp.rs`, `irule_read`), so it is as fast as the narrowed struct was. (b) is verbose in a
parser whose lists are untyped. (c) keeps the old meaning but makes a key pattern unlike every
other pattern. *Recommendation:* (a) for now; the designer to say whether (c) is wanted.

## 168. Names and forms chosen in the second stage of the `.value` migration (raised on branch `no-value-2`, 2026-12-04; built as below, for the designer to confirm any name)

*What it is.* Question 156's table, continued: what replaced each `(name: { … }).value` that
stage 1 left (156, "not migrated"). The conservative option is taken everywhere: a name is kept
where it says what it holds, the form is the rule or member 139 decided.

| Old | New | Why |
|---|---|---|
| `(format: { text, with }).value` | `format[{ text, with }]` | kept; a rule the provided part answers (`RuleV::provided`), as its field was. A member of every text (`"{} of {}".filled[[a, b]]`) would read better and is for the designer |
| `(same: { a, b }).value` | `same[{ a, b }]` | kept; no value owns a comparison of two |
| `(starts_with: { text, this }).value`, `ends_with`, `contains` | `text.starts_with[this]`, … (members of every text, over the rules `starts_with[{ text, this }]`, …) | 156's plan; `"main.rs".ends_with[".rs"]` |
| `(ieee: { op, a, b, to }).value`, `ieee_eq`, `ieee_cmp`, `ieee_neg` | `ieee[{ … }]`, `ieee_neg[{ holds }]`, … | kept; a provided rule's key is a struct of the fields its provided answer reads |
| `(program_of: { path, statements }).value`, `program_errors` | `program_of[{ … }]`, `program_errors[{ … }]` | kept |
| `(total: { inputs: [a, b] }).value`, a Rust function (`extern`) | `total[[a, b]]` | a rule read at the list of its inputs |
| `(numeral: { text }).value` written in the library | `number_written[text]`, the number a numeral writes | named for what it holds. A literal is still the language's sugar: the maker narrowed with its `text` and its `value` read (`literals.rs`), a protocol as a pass's is; the maker `numeral` works its value out itself, not through `number_written`'s member (a literal read while that member is worked out, such as a rank of `operators.binary` when a program adds a rule to `operators.add`, would need itself) |
| makers (`km: { ..Literal, suffix: "km", value: … }`) | unchanged | a maker as a rule (`km: { suffix: "km", self[text: Str]: … }`, read at the digits) is a design of its own |
| `(folds: { build, reads }).value`, `(answers: { build, calls }).value` in `postlude.members` | `folded[{ build, reads }]`, `answers_keeping[{ build, calls }]`, rules beside the passes | the pass protocol (the compiler narrows a pass with what it asks, reads its `value`) is unchanged; the work two passes share is a rule each reads |
| `html.graph`'s `is_attribute`, `known_by`, `keyed`, `same_element`, … | the same names as rules keyed by their names (167) | kept; `text_among`'s `texts` is `among` (`texts` is a prelude name, and a key's name visible around is read) |
| `parse.graph`, `tooling.graph`, `lsp.graph`, `tree_sitter.graph`, `repl_tools.graph` (311 definitions) | each a rule keyed by its names, steps as braces taken apart by a `match` (156) | `esc` is `escaping`, `parse_inclusion`'s `files` is `paths`, `tool_index`'s step `order` is `in_order` (each a library name) |
| the examples' lexers | `token_count[{ cs, count }]`, `next_size[{ cs }]` | named for what each holds (the forked agent's choice) |
| `units.graph` | `convert[{ from, to }]`, `close[{ a, b, within }]` | kept |

*Left as written, and why.* An event handler's `value` read where the handler is narrowed
(`(ExpFilter: { … }).value` in `crates/graph/tests/programs/events/filter.graph`) is its state,
not a computation's answer: naming the handler instead changes the Rust the test compares, and
`W-VALUE-READ` does not warn on a handler. History files (OPEN_QUESTIONS, IMPLEMENTATION_LOG,
the DESIGN files, ROADMAP, NUMBERS_PROPOSAL, docs/notes, the codegen targets' notes) and
CLAUDE.md's rule keep the old form as text. Rust test sources keep the old form where a test is
about it (the narrowed struct is still legal data); every one that read a library computation
reads the new one.

*For the designer:* whether `format` becomes a member of every text and under which name;
whether makers become rules; whether a one-arm `match` that names steps should stay on several
lines when `cargo graph fmt` lays it out (`close` reads badly on one).
