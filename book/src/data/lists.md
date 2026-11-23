# Lists

The first of the two shapes a struct takes in this chapter: the list. The examples use `point` from [Structs say what is known](../names/structs-say-what-is-known.md) only in passing.

A list is a struct of one of two shapes, which the library names ([The library](../library/README.md)). The empty
list is `Empty`, whose `len` is 0. Any other list is a `Cons`, with three fields: `first`,
its first member; `rest`, the list of the others; and `len`, which is `rest.len + 1`.
Brackets are the short way to write one:

```graph
pair:   [10, 20];           // Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } }
empty:  [];                 // Empty
longer: [1, 2, ..pair];     // 1, 2, 10, 20
```

`len` is computed, so it is never written out: `pair.len` is 2 because its `rest` has
one member, whose `rest` is empty. The order of a list is in how it nests, so walking it
is following `rest` until the empty list. A list whose length arrives while the program
runs has a `rest` not known yet. Every list ends ([Sets, and names that mention themselves](../sets-and-self/README.md)).

`first`, `rest` and `len` are how the language looks at a list, not how it is kept. The
library keeps lists in a Rust `Vec`, with the members side by side ([The library](../library/README.md)), so
reading position 5 of such a list is one step, not five.

Everything said about structs in [Narrowing, combining and copying](../names/README.md) holds for lists, since a list is one:

- **Each position has its own set.** `[Str, Int32]` is a text followed by a number.
- **`&` works position by position**, because it works field by field.
  `[10, _] & [_, 20]` is `[10, 20]`.
- **Length is ordinary narrowing.** `[10, 20] & [10, 20, 30]` leaves nothing: one says
  `len` is 2 and the other 3.
- **A position can be read only when the list is known to have it.**

The rest of the list notation is short for something about `first` and `rest`:

| Written | Means |
| --- | --- |
| `xs[i]` | the member at position `i`, counted from 0: `rest` `i` times, then `first` |
| `xs.len` | how many members there are: a whole number |
| `[1, 2, ..pair]` | `pair` is the rest after 2: `[1, 2, 10, 20]` |
| `[0, ..xs, 9, ..ys]` | the members of each in turn ([Walking with for](../for/README.md)) |
| `[p, ..more]` as a pattern | `Cons & { first: p, rest: more }` |
| `[0; 4]` | `0` written out 4 times: `[0, 0, 0, 0]` |
| `[p, q; n]` | `p, q` written out `n` times over; `[p, q; 0]` is `[]` |
| `[p, q; _]` | the set `R` of `R: [] \| [p, q, ..R];` ([Sets, and names that mention themselves](../sets-and-self/README.md)), without a name |
| `0..5` | the list `0, 1, 2, 3, 4` |
| `1..=5` | `1..5 + 1`: the list `1, 2, 3, 4, 5` |
| `xs[2..5]`, `xs[..3]`, `xs[2..]` | the part of the list at those positions; the first three; all but the first two |
| `xs[2..=5]`, `xs[..=3]` | the same, with the last position included |

`..` before a list in brackets puts its members there; at the end, that list is the rest.
`[a, ..xs, b, ..ys]` is short for the walk that writes the members of each part in turn,
`[m for part in [[a], xs, [b], ys], m in part]` ([Walking with for](../for/README.md)). What follows `..` may be a set
of lists, anywhere in the brackets: `[Str, ..Ints, Bool]` is a text, then any list in
`Ints`, then a Bool. `..` between or before numbers, as in `0..5` and `xs[..3]`, is a range,
which is something else ([Ranges](ranges.md)).

A list whose length and members are fixed is what other languages call a tuple.
