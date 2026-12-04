# Built, with limits

What is built, and how far it goes.

- **Doc comments** are kept on statements, ids and the fields of a struct written in
  braces; one before an `extern` or `include` line, or anywhere else, is a plain
  comment. `//!` documents the file wherever in it it is written. In an example, a question
  that is checked is one line.

- **The check that `match` arms are apart is as strong as the prover**, which handles
  ranges, comparisons, lengths, shapes, literals, ids, regexes and sets of lists (the last
  two exactly, with automata).
  Arms it cannot tell apart are refused even when they are in fact apart, and regexes with
  `\b` or look-around cannot be told apart at all.
- **Sets of lists against each other** (`:`, whether two share a list, whether one lies
  inside another) are exact when every count repeats from some point on: a number, a range,
  a list of numbers, and `:` and `|` of these, worked through one copy at a time up to 4096
  copies. Past that, for a count such as `in powers`, and for a name that mentions itself
  between other members (`S: [] | [0, ..S, 1];`), the compiler cannot tell, and a question
  it must answer does not build. A known list is always checked exactly. Whether one set
  lies inside another is seen when each member set of one is inside or apart from each of
  the other's (`Int32` and `_`, `Int32` and `Str`); a member set that overlaps another only
  in part (`> 0` and `< 10`) leaves it unseen.
- **Sets of exact numbers are exact; sets of floats are not yet.** A set of exact numbers is
  kept in one form (intervals and a step of remainders), and `:`, `|`, "inside" and "apart"
  on it are exact, except that a step needing more than 4096 remainders (`% 99991 == 0` with
  `% 99989 == 1`) is kept as its two parts, which the compiler then sees no further into.
- **`Float64`, `Float32`, `Dyadic` and `Decimal`** (sets of exact numbers written with a
  number's `binary` or `decimal`) are worked out for numbers known when compiling; a number
  of one of them that arrives from Rust has no Rust form yet (an `F64` is what a program
  takes for Rust's `f64`). An `F64` that arrives is tested against what a set says it holds
  (`F64: { holds: (Float64: >= -273.15) | MinusZero }`, `match f.holds { NotANumber => … }`)
  where that set is the four values that are not numbers and bounds on the number; the
  number it holds is compared as the program runs, but exact arithmetic on it is not built
  (take the `F64` itself).
- **Exact numbers that are not whole, in Rust**, are a `Ratio` where the compiler can bound
  their numerators and denominators through `+`, `-`, `*`, `/`, negation, `abs` and `match`,
  and a `BigRational` elsewhere: a value read from a struct's field, kept across steps, or
  given by Rust as `Rational` is not followed, so what is made from it is a `BigRational`
  even when it is in fact small. The bound is the largest any term of the same set needs, so
  one wide term widens the others of that set. A known one whose numerator or denominator
  needs more than 128 bits is refused when Rust sees it (a `BigRational` cannot be made in `const`
  code). `.f64`, `floor`, `ceil` and `%` of such a number as the program runs are not built
  yet beyond a whole number over a whole number.
- **A test with its subject left out** (`% 2 == 0`, `.len <= 80`) is reasoned about only in
  the shapes [Patterns](../getting-started/patterns.md) lists; `.len` bounds above 4096 are
  only worked out. Any other test is worked out on a value, and a `match` whose arms are
  such tests needs a `_` arm.
- **A set that mentions itself with nowhere to start, but not alone** (`X: X: Int32`) is
  not seen to be `never`, so it builds; asking whether something is in it gives `false`.
- **`self`** ([The whole value: `self`](../names/naming-the-value.md)) is a member of structs only: a set of numbers
  cannot name its own member (`Up: Int: > self - 1` does not build). A walk that names the
  whole pair (`for pair in self.fields`) reads every value, the field being worked out among
  them, so from inside the value it has none (one written `[k, v]` still reads every value,
  open question 145). A member every struct has is a name in braces only when `{}`, braces
  that say nothing, is written as its set: one given to the structs of another set is read
  as a field (`p.norm`) and listed by `p.fields`, but is not a name in their braces.
- **A list in `List` given some of its fields** (`List: { first: 10 }`) does not build: the
  compiler cannot see that the `rest` whose `max` it would read is not empty. A list in
  `List` that is given nothing (`xs: List`, or a field `xs: List`) builds, and its `len` is
  a whole number.
- **The operator sets as the set of a field.** `x: Addable` (and the others) says that the
  operator's table has an answer for `x` on both sides; an operator on `x` while `x` is any
  value of that set does not build: the set is the values a rule is about, worked out by
  asking the table of each value, and the compiler does not yet see which rules are about
  every value of it. `is Addable` and the others, asked of a known value, are built
  ([Operators and their families](../operators/families.md)).
- **A rule a file adds about pairs the language answers itself** (two numbers, two texts,
  two Bools, two lists, an id beside anything) is met with the language's answer for `+ - * /
  %` and `==` only; for `<` and the others the language's answer is the one read.
- **A literal maker is found by the `suffix` written in its own braces**
  ([Literals](../operators/literals.md)), as a text: `{ ..Literal, suffix: "km", … }`. A
  maker that has its `suffix` only from a copy or a narrowing, or works it out, is not
  found. A number written out with no suffix is the library's `numeral` in every case.
- **Laws are tried on samples**, by `holds`, when the program is compiled; nothing proves a
  law of every value. `law` knows the laws the prelude names, and no others.
- **Solving backwards.** `b + 1: 10` is a condition that must hold. The compiler does not
  work out from it that `b` is 9.
- **Go-to-definition from a library name** lands on an item in `graph::library` whose
  documentation is the library's statement, not on the statement itself.
- **Texts made by `format`** while the program runs use the heap, even in a program whose
  lists are kept in fixed pools.
- **The REPL** writes what is left of a value that is a set of many values as the expression
  typed, with names in it that are one value not replaced by their values.
- **`Diff` is given no page as `[]`.** `Diff: { from: Shown | [], to: Shown }`: written with
  `List: { len: 0 }` (`Shown | List: { len: 0 }`), a page given as `from` is not taken apart ("more
  `in` parts when walking a set of lists"), so the empty list is written as the value `[]`,
  which is the same set.
- **Fields written by a walk take values, not sets.** A walk in a key whose values are whole
  sets, `fields[axis for axis in ["x", "y", "z"]]: F64`, gives fields whose values are not
  worked out, so a struct narrowed by it has no value: `P: { fields[a for a in ["x"]]: Int };
  p: P: { x: 1 }` does not build. Say the same with a rule over the field names,
  `fields[k: "x" | "y" | "z"]: F64` ([Reading a field by its
  name](../data/reading-a-field-by-its-name.md)).
- **An entry written by a walk is at a text or a number.** A struct or a tag as the key of an
  entry a walk writes (`m[p for p in points]: …`, `p` a struct) is not built; a rule takes
  any key (`area[{ w: Number, h: Number }]: w * h`).
- **Comparing two values with entries** (`same`, and `==` by fields with `equal_by_fields`)
  compares their fields only: two values whose fields are equal and whose entries differ are
  told the same.
