# Lists

The shape of struct this chapter is about: the list. The examples use `point` from [Structs say what is known](../structs/structs-say-what-is-known.md) only in passing.

A list is a struct of one of two shapes, which the library names ([The library](../library/README.md)). The empty
list is `Empty`, whose `len` is 0. Any other list is a `Cons`, with three fields: `first`,
its first member; `rest`, the list of the others; and `len`, which is `rest.len + 1`.
Brackets are the short way to write one:

```graph
pair:   [10, 20];        // Cons: { first: 10, rest: Cons: { first: 20, rest: Empty } }
empty:  [];              // Empty
longer: [1, 2, ..pair];  // 1, 2, 10, 20
```

`len` is computed, so it is never written out: `pair.len` is 2 because its `rest` has
one member, whose `rest` is empty. The order of a list is in how it nests, so walking it
is following `rest` until the empty list. A list whose length arrives while the program
runs has a `rest` not known yet. Every list that is kept ends; a list may be described with
no end, and is then read a member at a time ([below](#lists-with-no-end)).

`first`, `rest` and `len` are how the language looks at a list, not how it is kept. The
library keeps lists in a Rust `Vec`, with the members side by side ([The library](../library/README.md)), so
reading position 5 of such a list is one step, not five.

Everything said about structs in [Structs](../structs/README.md) and [Operations on sets](../set-operations/README.md) holds for lists, since a list is one:

- **Each position has its own set.** `[Str, Int32]` is a text followed by a number.
- **`:` works position by position**, because it works field by field.
  `[10, _]: [_, 20]` is `[10, 20]`.
- **Length is ordinary narrowing.** `[10, 20]: [10, 20, 30]` leaves nothing: one says
  `len` is 2 and the other 3.
- **A position can be read only when the list is known to have it.**

The rest of the list notation is short for something about `first` and `rest`:

| Written | Means |
| --- | --- |
| `xs[i]` | the member at position `i`, counted from 0: `rest` `i` times, then `first` ([a field read by its name](reading-a-field-by-its-name.md) is the same brackets with a text) |
| `xs.len` | how many members there are: a whole number |
| `[1, 2, ..pair]` | `pair` is the rest after 2: `[1, 2, 10, 20]` |
| `[0, ..xs, 9, ..ys]` | the members of each in turn ([Walking with for](../for/README.md)) |
| `[p, ..more]` as a pattern | `Cons: { first: p, rest: more }` |
| `[0; 4]` | `0` written out 4 times: `[0, 0, 0, 0]` |
| `[p, q; n]` | `p, q` written out `n` times over; `[p, q; 0]` is `[]` |
| `[p, q; _]` | the set `R` of `R: [] \| [p, q, ..R];` ([Sets, and names that mention themselves](../sets-and-self/README.md)), without a name |
| `[i for i in 0..5]` | the list `0, 1, 2, 3, 4`: a walk of the set `0..5` ([Ranges](ranges.md)) |
| `xs[2..5]`, `xs[..3]`, `xs[2..]` | the part of the list at those positions; the first three; all but the first two |
| `xs[2..=5]`, `xs[..=3]` | the same, with the last position included |

`..` before a list in brackets puts its members there; at the end, that list is the rest.
`[a, ..xs, b, ..ys]` is short for the walk that writes the members of each part in turn,
`[m for part in [[a], xs, [b], ys], m in part]` ([Walking with for](../for/README.md)). What follows `..` may be a set
of lists, anywhere in the brackets: `[Str, ..Ints, Bool]` is a text, then any list in
`Ints`, then a Bool. `..` between or before numbers, as in `0..5` and `xs[..3]`, is a range,
which is something else ([Ranges](ranges.md)).

A list whose length and members are fixed is what other languages call a tuple.

## Lists with no end

A list may be described as if all of it were there, with no end: a walk of a range with no
end, or a list that mentions itself after a member written first.

```graph
naturals: [n for n in 0..];                // 0, 1, 2, 3, …
squares:  [n * n for n in naturals];       // 0, 1, 4, 9, …
first5:   squares[..5];                    // [0, 1, 4, 9, 16]: five members, kept
ones:     [1, ..ones];                     // 1, 1, 1, …
powers:   [1, ..[p * 2 for p in powers]];  // 1, 2, 4, 8, …
```

Nothing is worked out until it is read, and reading a member works out that member and no
more. The rule is **every read ends, and everything kept ends**: a value stored while the
program runs, handed to Rust or put in a store ends, and a read that needs the end of a list
with no end has no answer, so it does not build.

| Read | On a list with no end | Why |
| --- | --- | --- |
| `xs.first`, `xs.rest`, `xs[i]` | works | reads `i` steps |
| `xs[..k]`, `xs[a..b]` | works, and ends: a `List` | this is how a part is kept |
| `xs[a..]` | works, with no end | `rest`, `a` times |
| `[f for x in xs]`, `[a, b, ..xs]` | works, with no end | member `i` is worked out from `xs[i]` |
| `match xs { [h, ..t] => … }` | works | an arm `[]` is never taken |
| `[.._, last]`, `[a, b]` as patterns | do not fit | they ask for an end |
| `xs.len`, `sum`, `min`, `max`, `sorted`, `reversed`, `enumerated`, `is_unique` | refused | they read to the end |
| `xs == ys`, `xs < ys` | refused | "equal" is never reached |
| `xs is [T; _]`, `xs is List`, any set of lists | refused | every set of lists holds lists that end |
| `[x for x: < 5 in xs]`, a pattern that may not fit | refused | the next member kept may never come |
| a kept field, or handed to Rust | refused | everything kept ends |

The refusal says what to do instead:

```text
error[E-NO-END]: `len` reads to the end of a list, and this list has no end
  = because: every read ends (section 8)
  = help: take a part first: `xs[..n].len`
```

`[n for n: < 5 in naturals[..100]]` builds: the part ends, so the filter does too.
A set that mentions itself still holds only lists that end ([Sets, and names that mention
themselves](../sets-and-self/README.md)), and a list that mentions itself with no member
written first (`xs: [..xs]`) has no value: asking for its first member never ends.

In Rust, a part worked out when compiling is a constant (`first5` is
`const FIRST5: [i64; 5]`); `squares[k]` with `k` from Rust is `k * k`, with no list made;
`squares[..k]` is the range `0..k` mapped, collected where it is kept. A list with no end is
never stored, so it has no Rust form of its own: exporting it is refused ("export a part").
