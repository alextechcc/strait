# Built, with limits

What is built, and how far it goes.

- **Doc comments** are kept on statements, tags and the fields of a struct written in
  braces; one before an `extern`, `export` or `include` line, or anywhere else, is a plain
  comment. `//!` documents the file wherever in it it is written. In an example, a question
  that is checked is one line.

- **The check that `match` arms are apart is as strong as the prover**, which handles
  ranges, comparisons, lengths, shapes, literals, tags, regexes and sets of lists (the last
  two exactly, with automata).
  Arms it cannot tell apart are refused even when they are in fact apart, and regexes with
  `\b` or look-around cannot be told apart at all.
- **Sets of lists against each other** (`&`, whether two share a list, whether one lies
  inside another) are exact when every count repeats from some point on: a number, a range,
  a list of numbers, and `&` and `|` of these, worked through one copy at a time up to 4096
  copies. Past that, for a count such as `in powers`, and for a name that mentions itself
  between other members (`S: [] | [0, ..S, 1];`), the compiler cannot tell, and a question
  it must answer does not build. A known list is always checked exactly. Whether one set
  lies inside another is seen when each member set of one is inside or apart from each of
  the other's (`Int32` and `_`, `Int32` and `Str`); a member set that overlaps another only
  in part (`> 0` and `< 10`) leaves it unseen.
- **Sets of exact numbers are exact; sets of floats are not yet.** A set of exact numbers is
  kept in one form (intervals and a step of remainders), and `&`, `|`, "inside" and "apart"
  on it are exact, except that a step needing more than 4096 remainders (`% 99991 == 0` with
  `% 99989 == 1`) is kept as its two parts, which the compiler then sees no further into. A
  float set's bound (`Float64 & > 0`) is kept beside the set, as before.
- **A test with its subject left out** (`% 2 == 0`, `.len <= 80`) is reasoned about only in
  the shapes [Patterns](../getting-started/patterns.md) lists; `.len` bounds above 4096 are
  only worked out. Any other test is worked out on a value, and a `match` whose arms are
  such tests needs a `_` arm.
- **A range is written out before `in` reads it**, and a list of more than ten million
  members is refused, so `in 0..5000000000` does not build: write the bounds,
  `Int & >= 0 & < 5000000000`. Up to that length the set is kept as its two ends.
- **A set that mentions itself with nowhere to start, but not alone** (`X: X & Int32`) is
  not seen to be `never`, so it builds; asking whether something is in it gives `false`.
- **A list not known when compiling, given some of its fields** (`List & { first: 10 }`)
  does not build: the compiler cannot see that the `rest` whose `max` it would read is not
  empty. A list not known that is given nothing (`xs: List`, or a field `xs: List`) builds,
  and its `len` is a whole number.
- **Solving backwards.** `b + 1: 10` is a condition that must hold. The compiler does not
  work out from it that `b` is 9.
- **Go-to-definition from a library name** lands on an item in `graph::library` whose
  documentation is the library's statement, not on the statement itself.
- **Texts made by `format`** while the program runs use the heap, even in a program whose
  lists are kept in fixed pools.
- **The REPL** writes what is left of a value not known as the expression typed, with known
  names in it not replaced by their values.
