# Walking with for

`for p in xs` walks a list: its `first`, then the `first` of its `rest`, and so on until
the empty list. `xs` must be known to be a list. Lists are the only thing `for` walks, and
the program always says which list: `for x in xs`, `for x in bag.items`, `for u in
users.members`. Nothing else is walked by a rule of its own. What is around it says what it
writes:

| Written | Writes |
| --- | --- |
| `[e for p in xs]` | a list: `e` for each member kept, in order |
| `{ e for p in xs }` | a struct: each `e` is a `[name, value]` pair, and gives that field |

A struct is not walked: a list it holds is, or its `fields`, a list of `[name, value]`
pairs ([The library](../library/README.md)). A text is not walked either: its `chars` are.

```graph
xs:      [3, 1, 2];
doubled: [x * 2 for x in xs];             // [6, 2, 4]
```

What stands between `for` and `in` is a pattern, as in [Taking apart](../data/taking-apart.md).
Members that do not fit it are left out, so the same form chooses as well as changes:

```graph
big:    [x for x & > 1 in xs];            // [3, 2]

pairs:  [[1, "one"], [2, "two"]];
firsts: [a for [a, b] in pairs];          // [1, 2]
```

After the `in` part may come conditions, written as they are in a struct. A member is
kept only if they hold:

```graph
evens: [x for x in xs, x % 2: 0];         // [2]
```

Two `in` parts give every combination, the second inside the first:

```graph
grid: [[x, y] for x in 0..3, y in 0..2];
```

A `for` is one scope, so a name made in two of its `in` parts is said twice, and must be
the same in both. That joins two walks:

```graph
prices: { apple: 3, pear: 2 };
counts: { apple: 4, pear: 5 };
cost:   { [k, p * c] for [k, p] in prices.fields, [k, c] in counts.fields };
                                          // { apple: 12, pear: 10 }
```
