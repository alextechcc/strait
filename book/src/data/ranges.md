# Ranges

Lists of whole numbers in a row, written with `..`.

`a..b` is the list of the whole numbers from `a` up to `b`, without `b` itself. `a..=b` is
short for `a..b + 1`, so it has `b` in it:

```graph
upto:  0..5;                 // [0, 1, 2, 3, 4]
days:  1..=7;                // [1, 2, 3, 4, 5, 6, 7]
none:  3..3;                 // []
```

A range is a list like any other. It is what is walked to do something a number of times
([Walking with for](../for/README.md)). In the brackets after a list it says which positions to keep: `xs[1..=3]` is
the members at positions 1, 2 and 3. Only there may an end be left out, since the list has
ends of its own: `xs[..3]`, `xs[2..]`.

The set of a range's members is written with `in`, like the set of any list ([Basic syntax](../getting-started/basic-syntax.md)). That
is how a range of whole numbers is written as a set:

```graph
Digit: in 0..=9;                     // the whole numbers 0 to 9
Month: in 1..=12;
Port:  in 0..65536;
Hand:  [Str; in 1..=5];              // one to five texts: the count `>= 1 & <= 5`
date:  { month: Month, day: in 1..=31 };
```

`in 0..=9` is the same set as `Int & >= 0 & <= 9`. The compiler keeps it as its two ends, so
asking whether a value is in a long range costs no more than in a short one, and a value that
arrives while the program runs is tested against the two ends, not looked for in a list. It
holds whole numbers only, where the bounds `>= 0 & <= 9` alone also hold a half. And as it is
made from a list, it can be listed: `Digit.len` is 10 ([Sets, and names that mention themselves](../sets-and-self/README.md)).

A range has both ends, because every list ends ([Sets, and names that mention themselves](../sets-and-self/README.md)). The whole numbers from 1 up are
not a range but a bound: `Int & >= 1`. A range goes up by one; for any other step, walk a
range and write what is wanted: `[i * 5 for i in 0..=4]` is `[0, 5, 10, 15, 20]` ([Walking with for](../for/README.md)).
