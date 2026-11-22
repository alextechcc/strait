# Open questions

Places where the book (`Language.md`) does not say clearly what a program means, found while
building it. Nothing that depends on an answer has been built; each question says what is on
hold. The most important come first. Section numbers are the book's.

Each question stands on its own: it gives a small program, says what is unclear about it, and
lists the possible answers.

---

## 1. Does a list or struct written with set names hold sets, or members of them?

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

## 13. The example of a value that fits two arms is itself empty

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
- `[].sum`: 0, or does it need a list not known to be empty?
- the order of Bools and of texts for `cmp`; lists of different lengths (`[1, 2] < [1, 2, 0]`);
- "alphabetical" order in `fields` with capital letters (section 11's `Dims` has `A` and `K`);
- may a `Float32` be compared with a `Float64`? (Section 2 only says they do not meet in
  arithmetic.)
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

Section 10: "no struct of yours may have a field called `type`, `min`, `fields` or any other of
them". The same section writes "`3` is not in `{ abs: _ }`". The build refuses a reserved name
only when the field is narrowed to something (so `{ abs: _ }` is allowed). Options: keep that;
or change the example.

---

## 23. `for` details

- **Walking a set with a name.** "`[Int32 for _ in List]` is as long as any list."
  What is `x` in `[x * 2 for x in List]`? Built: only `_`, or a name standing for anything.
  (Question 48 makes `[Int32; _]` the way to write such a set; the walk keeps its meaning.)
- **A condition written `name: set`.** In `[x for x in xs, x: > 1]`, the build reads `x: > 1`
  as one more statement about `x`, so a member is left out when nothing is left. Should it
  instead be refused, or read as a condition like `x > 1: true`?
- **Rust's rule for pattern names meets `for`.** Under question 20's decision, a program with a
  top-level `x` turns the `x` in `[x * x for x in 1..10]` into a test against that `x`, not a new
  name. This is the cost of Rust's rule that was accepted; it is noted here because it is easy
  to trip over (one of the target tests did).

---

## 24. `format` with a precision on an exact number

`(format & { text: "{:.2}", with: [1 / 3] }).value`: Rust has no exact numbers. Built: the
number is turned into a float first, giving `0.33`. Options: write the exact decimal rounded to
the precision (same answer here, but different for large numbers), or refuse.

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
`#[derive(Debug)]`), which needs a way for the struct to name itself (see below).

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
different derives meeting give `never`. Either way a derive must walk the struct's own fields,
and a struct has no name for itself; the shape that works is the operators' one:
`derive_repr: { repr: { of: _, text: … of.fields … } }`, with `v.repr` meaning
`(v.repr & { of: v }).text`. Nothing about derives is built.

---

## 30. `display` of an exact number, and small `repr`/`display` points

- `(1 / 3).display`: built as the language writes it, `1 / 3`. Should `display` (text for
  people) give a decimal instead (`0.333…`, to what precision?), or refuse?
- A float's `display` is Rust's (`2.5`); its `repr` is the language's (`2.5.float`).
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

Note: a plain map whose names arrive while the program runs (section 10's `rates`) is not built
yet either; it is queued (default store `graph_std::HashMapStore`, replaceable with `extern` on
a named set of maps).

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

## 40. A tag's `eq`

Section 9 says tags have `eq`, and section 4 that a tag is "a value equal only to itself". Built:
a tag compared with anything is answered by the compiler (true only with itself, false with
anything else, including `3`), but `Leaf.eq` cannot be read as a field, because the language
has no name for "any tag" with which to write that field's definition in the library. Options:
(a) keep it provided as now; (b) a tag's `eq` knows only pairs of tags, so `Leaf == 3` is `never`
(this would break comparing a value that may be `None` with `None`); (c) a library name for "any
tag".

Also noted while fixing: under Rust's rule (question 20), in `{ a: Int8, b: Int32, w: a is b }`
the `b` after `is` is a field of the struct around it, so it makes a new name that fits anything
and `w` is always `true`; testing against the value of `b` is written `a is == b`.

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
  Recommended: (a).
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

## Decided 2026-11-21: the "total" design (design analysis, Part A)

You accepted the four rules: (1) an empty value is an error where it is written, read or not;
(2) a struct with an empty field is empty; (3) a name that mentions itself holds only what can be
built in finitely many steps, so there are no endless values; (4) Rust's inputs are checked at
the door for every reason. This settles questions 2, 3, 9, 12, 13, 21 and 41, and most of 43 (a
list's `len` is always a whole number; `Finite` is the same set as `List`). Being written into
the book and built, with a test file per rule.


---

## 45. Is `next` magic? (raised by you, 2026-11-21)

`next` is how a struct Rust runs keeps something from one settle to the next (section 12): the
fields named inside `next` are kept, Rust gives their first value, and at each settle each one
becomes what `next` said at the settle before. Inside the language `next` is an ordinary field;
what makes it special is a rule only the Rust boundary knows, tied to the spelling `next`
(a reserved name, section 10). Something must state the link "the next state becomes the
current state", because time between settles is outside the language (Rust decides when to
settle) and, under rule 3, a program cannot describe an endless sequence of states.

Options: (1) keep `next` (short, built, but a magic name); (2) state it in the export line:
`export counter keeps count from new_count;`, with `new_count` an ordinary computed field — no
magic field, and the one thing outside the language is said where the program meets Rust;
(3) a library definition `Kept` — the same magic under a library name. Recommended: (2).

## Decided 2026-11-21: names and scopes (design analysis, Part B)

Accepted: `^name` (the `name` the nearest one hides) and Rust's shorthand `{ x }` (Q37); a field
from the other side of `&` is mentioned with `name: _` to be used (Q19); pieces narrow a copied
field, as built (Q4); the left of `:` is a pattern and a condition binds nothing; `..` copies
conditions too (Q5); each included file is its own scope (Q38); `^b` in a pattern means the set
`b` already is, and an unused pattern name that hides another is refused (Q40, refining Q20);
the library's helper fields go, and there is no `self` (Q33). Being written into the book and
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

## 47. What replaces `NotMine`? (decided 2026-11-21)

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

**Built later** (refused with "not built yet", never silently): the Rust forms of point 5 other
than `Vec<T>` (arrays, tuples, `Vec` of groups, a struct of parts, the two `enum`s), which need
new stores in `graph-std` and new store kinds in `lower.rs` and the code generator; a list from
Rust checked against a set made of parts at run time (the automaton as a loop); taking such a
list apart with `..` before the end; and a set-of-lists count written by arithmetic
(`Even: 0 | Even + 2`), which waits for sets built from themselves by arithmetic (section 16).
A `for` with two `in` parts over a set of lists (`[m for _ in List, m in [A, B]]`) stays
`E-UNSUPPORTED`; `[A, B; _]` says it.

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

## 58. May a list go on without end? (`1..`, endless ranges, lists made by repeating a step)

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
| events that keep arriving | Rust settles the struct as often as it likes; `next` keeps what must be kept (section 12) |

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

**Not proposed: a shorthand for "this, or that when it is missing"** (`v else d`, Swift's
`??`, Kotlin's `?:`). "Missing" is not one thing here: the library's tags that mean "no
value" are `None`, `Missing`, `NotANumber` and `NotUnique`, and a program has its own. A
shorthand would need a list of which tags count, kept in the compiler. The `match` says which:
`match v { Missing => d, found => found }`.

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
