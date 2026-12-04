# Lists

The shape of struct this chapter is about: the list. The examples use `point` from [Structs say what is known](../structs/structs-say-what-is-known.md) only in passing.

A list is a record whose entries are at its positions, `0` up to its `len`
([Members at a key](members-at-a-key.md)). The library writes it
([The library](../library/README.md)):

```graph
// not in the example: the library's own definition (`lists.graph`), its first line
List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..] };
```

What a list holds is its `len` and an entry at each position below it, and nothing else:
every key in `0..len` has a member, and no other key does, so a list has no holes. `first` is
the entry at 0, and `rest` the part of the list after it. Brackets are the short way to write
one:

```graph
pair:   [10, 20];        // List: { len: 2, self[0]: 10, self[1]: 20 }
empty:  [];              // List: { len: 0 }
longer: [1, 2, ..pair];  // 1, 2, 10, 20
```

`[10, 20]` is the record `List: { len: 2, self[0]: 10, self[1]: 20 }`, and the two are one
value: written out, it has every field of a list (`.sum`, `.sorted`, …), is `==` to the
brackets, and fits the same patterns. A list whose length arrives while the program runs
has a `len` in `Nat`, a set of numbers. Every list that is kept ends; a list may be described
with no end, and is then read a member at a time ([below](#lists-with-no-end)).

`first` of the empty list is `None`, the entry at a position it does not have, and its `rest`
is the empty list. A list known not to be empty is in the library's `NonEmpty`,
`List: { len: > 0 }`: its `first` is a member, and it has a `min` and a `max`.

The library keeps lists in a Rust `Vec`, with the members side by side
([The library](../library/README.md)), so reading position 5 of such a list is one step, and
`rest` is a view of the same members, never a copy: a field that reads itself at `rest`
(`sum: first + rest.sum`) walks the list once.

Everything said about structs in [Structs](../structs/README.md) and [Operations on sets](../set-operations/README.md) holds for lists, since a list is one:

- **Each position has its own set.** `[Str, Int32]` is a text followed by a number.
- **`:` works position by position**, because it works field by field.
  `[10, _]: [_, 20]` is `[10, 20]`.
- **Length is ordinary narrowing.** `[10, 20]: [10, 20, 30]` leaves nothing: one says
  `len` is 2 and the other 3.
- **A position past either end is `None`.** `pair[2]` and `[][0]` are `None`, so a member
  read at a position that may be missing is matched, or given a default with `or`, before
  anything reads into it ([Values that may be missing](../library/values-that-may-be-missing.md)):
  `xs[0] or 0` is the first member, or 0 for an empty list, and `xs[0].name` does not build
  while `xs` may be empty.

The rest of the list notation is short for something about its entries and its `len`:

| Written | Means |
| --- | --- |
| `xs[i]` | the member at position `i`, counted from 0, its entry there, or `None` where the list ends first: a list's entries are its positions ([Members at a key](members-at-a-key.md)), and its fields are read with `.` (`xs["len"]` does not build; `xs.len` does) |
| `xs[-1]`, `xs[-2]` | counted from the end: the last member, the one before it; `xs[-k]` is `xs[xs.len - k]`, and `None` when the list is shorter than `k` |
| `xs.len` | how many members there are: a whole number |
| `[1, 2, ..pair]` | `pair` is the rest after 2: `[1, 2, 10, 20]` |
| `[0, ..xs, 9, ..ys]` | the members of each in turn ([Walking with for](../for/README.md)) |
| `[p, ..more]` as a pattern | a list whose `len` is at least 1, with `p` the entry at 0 and `more` the part after it, `xs[1..]` |
| `[p, ..]`, `[.., p, ..]` | `..` with nothing after it is any list, `.._`: `p` and any rest; some member that fits `p` ([below](#any-rest)) |
| `[0; 4]` | `0` written out 4 times: `[0, 0, 0, 0]` |
| `[p, q; n]` | `p, q` written out `n` times over; `[p, q; 0]` is `[]` |
| `[p, q; _]` | the set `R` of `R: [] \| [p, q, ..R];` ([Sets, and names that mention themselves](../sets-and-self/README.md)), without a name |
| `[i for i in 0..5]` | the list `0, 1, 2, 3, 4`: a walk of the set `0..5` ([Ranges](ranges.md)) |
| `xs[2..5]`, `xs[..3]`, `xs[2..]` | the part of the list at those positions, as many as it has (`xs[..3]` of a list of two is both); the first three; all but the first two (ends worked out as the program runs: [Walking a set of lists](../for/walking-a-set-of-lists.md)) |
| `xs[2..=5]`, `xs[..=3]` | the same, with the last position included |

`..` before a list in brackets puts its members there; at the end, that list is the rest.
`[a, ..xs, b, ..ys]` is short for the walk that writes the members of each part in turn,
`[m for part in [[a], xs, [b], ys] for m in part]` ([Walking with for](../for/README.md)). What follows `..` may be a set
of lists, anywhere in the brackets: `[Str, ..Ints, Bool]` is a text, then any list in
`Ints`, then a Bool. `..` between or before numbers, as in `0..5` and `xs[..3]`, is a range,
which is something else ([Ranges](ranges.md)).

A list whose length and members are fixed is what other languages call a tuple.

## Any rest

A `..` with nothing after it, before a comma or the closing bracket, is any list: it is
`.._`, written short. In a pattern it takes the rest and names nothing:

```graph
newest: match [7, 8, 9] { [e, ..] => e, [] => 0 };        // 7: the first, and any rest
step:   match [7, 8, 9] { [b, a, ..] => b - a, _ => 0 };  // -1: the first two
ends:   match [7, 8, 9] { [a, .., b] => a + b, _ => 0 };  // 16: the first and the last
some:   [5, 0, 6] is [.., 0, ..];                         // true: some member is 0
Named:  [Str, ..];                                        // lists starting with a text
```

`[b, a, ..]` fits a list of two members or more, as Haskell's `b : a : _` and Rust's
`[b, a, ..]` do. A `..` written on both sides of a member, `[.., 0, ..]`, fits a list with
that member anywhere in it ([Again and again](again-and-again.md)).

**`[e..]` is not `[e, ..]`.** With no comma, `..` straight after a member is a range
([Ranges](ranges.md)): `[e..]` is a list of *one* member, at least `e`. In a pattern that is
seldom what is meant, so the compiler warns about it and gives the comma
(`W-RANGE-MEMBER`, [Warnings](../left/when-a-program-does-not-build.md#warnings)). One
member in the range is written `[_: e..]`, which it does not warn about.

## Positions from the end, and past the ends

Any position below 0 counts from the end, as in Python, whether it is written or worked out:

```graph
xs:     [5, 6, 7];
last:   xs[-1];      // 7
before: xs[-2];      // 6
none:   xs[3];       // None: past the end
far:    xs[-4];      // None: past the start
first:  [][0] or 0;  // 0: an empty list has no member
```

A position is the member there or `None`, so a position worked out as the program runs
(`xs[i]` with `i` given by Rust) is a value or `None`, and is read with `or` or a `match`.

**Watch a position worked out by subtracting.** `xs[i - 1]` reads the member before `i`, but
at `i = 0` it is `xs[-1]`, the *last* member, not `None`. Treating a written `-1` and a
computed one differently would be a rule about how a number was arrived at, which the
language does not have. A list that reads its earlier members therefore writes its first
member on its own, and walks the rest from 1 (or reads `i` steps back from `i` at least that
far in):

```graph
ys:    [1, 4, 9, 16];
facts: [1, ..[facts[n - 1] * n for n in 1..10]];  // 1, 1, 2, 6, …: n - 1 is never below 0
diffs: [ys[i] - ys[i - 1] for i in 1..ys.len];    // [3, 5, 7]
```

Walked from 0, `diffs` would start with `ys[0] - ys[-1]`, `1 - 16`.

In Rust a position worked out as the program runs is `xs.get(i)`: an `Option`, read where it
is kept.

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
| `xs[-1]` | refused | it counts from the end |
| `xs[..k]`, `xs[a..b]` | works, and ends: a `List` | this is how a part is kept |
| `xs[a..]` | works, with no end | `rest`, `a` times |
| `[f for x in xs]`, `[a, b, ..xs]` | works, with no end | member `i` is worked out from `xs[i]` |
| `match xs { [h, ..t] => … }` | works | an arm `[]` is never taken |
| `[.., last]`, `[a, b]` as patterns | do not fit | they ask for an end |
| `xs.len`, `sum`, `min`, `max`, `sorted`, `reversed`, `enumerated`, `is_unique` | refused | they read to the end |
| `xs == ys`, `xs < ys` | refused | "equal" is never reached |
| `xs is [T; _]`, `xs is List`, any set of lists | refused | every set of lists holds lists that end |
| `[x for x: < 5 in xs]`, a pattern that may not fit | refused | the next member kept may never come |
| handed to Rust | refused | everything kept ends |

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
never stored, so it has no Rust form of its own: making it visible to Rust is refused
("make a part of it visible").
