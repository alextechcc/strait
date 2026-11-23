# Ranges

Sets of whole numbers in a row, written with `..`.

`a..b` is the set of the whole numbers from `a` up to `b`, without `b` itself. `a..=b` is
short for `a..b + 1`, so it has `b` in it. `a..` has no end: every whole number from `a` up.

```graph
Digit:   0..=9;              // the whole numbers 0 to 9
Month:   1..=12;
Port:    0..65536;
Natural: 0..;                // 0, 1, 2, … with no end
date:    { month: Month, day: 1..=31 };
Hand:    [Str; 1..=5];       // one to five texts: the count is `>= 1 & <= 5`
```

A range is a set like any other, so it is a pattern as it stands: `n is 0..=9`,
`match n { 0..=9 => "digit", _ => "more" }`, `day: 1..=31`. `0..=9` is the same set as
`Int & >= 0 & <= 9`. The compiler keeps it as its two ends, so asking whether a value is in
a long range costs no more than in a short one, and a value that arrives while the program
runs is tested against the two ends, not looked for in a list. It holds whole numbers only,
where the bounds `>= 0 & <= 9` alone also hold a half.

`in` of a set is the set, so `in 0..=9`, as programs wrote it when a range was a list, is
still `0..=9`; the book writes the range alone.

## Walking a range

Whole numbers have an order, so a set of them is walked from its least member up
([Walking with for](../for/README.md)). That is how a list of them is made, and how something
is done a number of times:

```graph
upto:  [i for i in 0..5];             // [0, 1, 2, 3, 4]
days:  [d for d in 1..=7];            // [1, 2, 3, 4, 5, 6, 7]
none:  [i for i in 3..3];             // []: 3..3 has no members
fives: [i * 5 for i in 0..=4];        // [0, 5, 10, 15, 20]
```

A range has no step: for any other step, walk a range and write what is wanted, as `fives`
does. The members of a range that ends, as a list, are also its `members`, and its `len`
counts them: `Digit.len` is 10 ([Sets, and names that mention themselves](../sets-and-self/README.md)).

A walk of `a..` has no end either: `[n * n for n in 0..]` is the squares, worked out as they
are read. What may be read of such a list is in [Lists](lists.md#lists-with-no-end).

## Parts of a list

In the brackets after a list, a range says which positions to keep: `xs[1..=3]` is the
members at positions 1, 2 and 3. There an end may be left out, since the list has ends of its
own: `xs[..3]` is the first three, `xs[2..]` all but the first two.
