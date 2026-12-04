# Walking with for

`for` goes through the members of a list, one at a time. `for p in xs` walks a list: its
`first`, then the `first` of its `rest`, and so on until the empty list. The program says which
list: `for x in xs`, `for x in bag.items`, `for u in users.members`. Besides lists, `for` walks
a set whose members have an order: a set of whole numbers, from its least member up. That is
how a range is walked: `for i in 0..5` is 0, 1, 2, 3, 4, and `for n in 0..` goes on with no end
([Ranges](../data/ranges.md)). What is around it says what it writes:

| Written | Writes |
| --- | --- |
| `[e for p in xs]` | a list: `e` for each member kept, in order |
| `name[k for p in xs]: e` | the entries of `name`: each member walked writes the entry at `k` (read, not written) with the value `e` |
| `{ self[k for p in xs]: e }` | the entries of the braces, the same way |
| `{ fields[k for p in xs]: e }` | fields of the braces, one named `k` for each member walked |

A value's entries are written after its name, as a [rule](rules.md)'s are: `name[k: S]: T`
says the entry at any key in the set `S` is a `T`, and `name[k for p in xs]: e` gives `name`
an entry for each member walked ([Members at a key](../data/members-at-a-key.md)). Braces write
their own entries after `self`: `{ self[k for p in xs]: e }` gives the struct the braces make
an entry for each member walked, beside the fields they write. It is no statement `self: W`
narrowing the whole struct: it writes entries, as the walk after a name does, and where two
members give one key different values the result is `NotUnique` in both forms
([Structs](structs.md)). Walks inside one another repeat `for`: `[m for part in parts for m in
part]`.

The keys of entries have no order of writing, so any set that can be listed is walked there:
`m[k for k in in ["a", "b"]]: 0` gives `m` the entries `self["a"]: 0` and `self["b"]: 0`. In
brackets a set of texts has no order: walk the list of its members, `s.members`.

`for` walks a value's **entries**: a list gives its members in order; any other value gives
its `[key, value]` pairs in key order, the numbers first, ascending, then the texts
([Structs](structs.md)). A struct's fields are no entries, so they are walked through
`fields`, `for [k, v] in s.fields`; a struct that writes no entries is not walked
(`E-NO-ENTRIES`, whose help is `.fields`). A list a struct holds is walked as that list's
members. A text is not walked: its `chars` are.

```graph
xs:      [3, 1, 2];
doubled: [x * 2 for x in xs];  // [6, 2, 4]
```

What stands between `for` and `in` is a pattern, as in [Taking apart](../data/taking-apart.md).
Members that do not fit it are left out, so the same form chooses as well as changes:

```graph
big: [x for x: > 1 in xs];  // [3, 2]

pairs:  [[1, "one"], [2, "two"]];
firsts: [a for [a, b] in pairs];  // [1, 2]
```

That is the only way to choose members: a test of the member is a pattern on it. A test
with its subject left out (`% 2 == 0`, `.len > 2`, `!= "x"`) is the member tested, a value
in a list or a struct pattern is that part of it, and a pattern may read a name from
outside the `for`:

```graph
evens: [x for x: % 2 == 0 in xs];  // [2]
small: [x for x: .len < 3 in [[1], [1, 2, 3]]];
// [[1]]
rows: [{ id: 1, done: true }, { id: 2, done: false }];
todo: [r.id for r: { done: false } in rows];  // [2]
gone: 1;
kept: [r for r: .id != gone in rows];  // the row whose id is 2
```

`x: P` here is the member `x` narrowed by `P`, as a `:` narrows anywhere. Over a value whose
entries are at keys, a pair pattern `[k, P]` takes each entry apart, `k` the key and `P` the
value ([Structs](structs.md)): what is walked says which, since a list's members come in order
and other entries come with their keys.

There is no condition after the `in` parts: `[x for x in xs for x % 2: 0]` does not build, and
its help is `for x: % 2 == 0 in xs`. One way to choose means a reader looks in one place to
see which members are kept, and a filter is read the same in a `for` and in a `match` arm.

Two `in` parts give every combination, the second inside the first:

```graph
grid: [[x, y] for x in 0..3 for y in 0..2];
```

A later `in` part's pattern may read a name an earlier one made, so a test that compares
two walked members is a pattern on the second:

```graph
ascending: [[a, b] for a in xs for b: > a in xs];  // [[1, 3], [1, 2], [2, 3]]
```

A test that needs several walked names and is not a comparison with one of them is a
pattern on a list that holds its result: walk the combinations with the test worked out
beside them, and keep those where it is `true`:

```graph
fours: [[a, b] for [a, b, true] in [[a, b, a + b == 4] for a in xs for b in xs]];
// [[3, 1], [1, 3], [2, 2]]
```

A `for` is one scope, so a name made in two of its `in` parts is said twice, and must be
the same in both. That joins two walks:

```graph
prices: { self["apple"]: 3, self["pear"]: 2 };
counts: { self["apple"]: 4, self["pear"]: 5 };
cost[k for [k, p] in prices for [k, c] in counts]: p * c;
// self["apple"]: 12, self["pear"]: 10
```
