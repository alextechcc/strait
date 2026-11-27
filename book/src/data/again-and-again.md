# Again and again

Lists whose length is a set, written with `;`. `Reading`, `Header` and `Checksum` stand for any sets.

`[items; n]` is the members before `;` written out `n` times in a row, as if typed:

```graph
zeros:  [0; 4];        // [0, 0, 0, 0]
twice:  [0, 1; 2];     // [0, 1, 0, 1]
Point3: [Float64; 3];  // [Float64, Float64, Float64]
```

The count is a pattern for a whole number, like any other pattern, and it counts copies of
what is before the `;`, not members. Where it is a set of numbers, the list has any number
of copies in it:

```graph
Ints:   [Int32; _];                              // any number of Int32s
Few:    [Reading; <= 64];                        // at most 64
Some:   [Str; >= 1: <= 16];                      // 1 to 16
Sizes:  [UInt8; in [2, 4, 8]];                   // 2, 4 or 8 of them
Packet: { count: UInt8, body: [UInt8; count] };  // as many as `count` says
Threes: [_, _, _; _];                            // a length that is a multiple of 3
Rgb:    [Int32, Int64, Int8; _];                 // the three in turn, again and again
```

`[Int32, Int64, Int8; 2]` has six members: the count counts the group. To say how many
members, narrow `len`: `[Int32, Int64, Int8; _]: { len: <= 30 }` is the same set as
`[Int32, Int64, Int8; <= 10]`, and `Rgb: { len: 7 }` is `never`, since every list in `Rgb`
has a multiple of 3 members. `[items; _]` is short for a name that mentions itself ([Sets, and names that mention themselves](../sets-and-self/README.md)): `[Int32; _]` is the set `Ints` of `Ints: [] | [Int32, ..Ints];`, so `[_; _]` is `List`.

Each copy is as if typed out, so the rules that hold for `[p, p, p]` hold for `[p; 3]`. A set
name means some member of the set at each place, so `[Int32; 3]` is three numbers that may
differ. A field's name means what that field holds, so in `{ k: Int32, xs: [k; _] }` every
member of `xs` is the one value `k` holds. Whether members may vary is where the `|` is
written, and nothing more:

```graph
Mixed:   [Int32 | Str; _];          // each member a number or a text: [1, "a", 2]
OneKind: [Int32; _] | [Str; _];     // all numbers, or all texts: not [1, "a"]
Same:    { k: Int32, xs: [k; _] };  // all the one value k: [7, 7, 7]
```

With `..`, a repeat stands inside a longer list, with members before and after it:

```graph
Frame:   [Header, ..[Int32, Int64, Int8; _], Checksum];
HasZero: [..List, 0, ..List];  // some member is 0
```

`:` says "in both", for sets of lists as for anything else:

```graph
InThrees: [Int32; _]: [_, _, _; _];        // Int32s, in threes
Labelled: [Str, ..List]: [..List, Int32];  // starts with a text, ends with a number
Three:    List: { len: 3 };                // [_, _, _]
```

A set of lists says which members come, in order: this one, then that one; this or that;
and a group again and again. The compiler keeps it in that form, so it can tell whether a
list is in it by reading the members once, front to back, and it can see what two such sets
have in common, whether that is nothing, and whether one lies inside the other. A list
that arrives while the program runs is checked the same way, member by member ([What is not built](../limits/README.md)
says how far this is built).

In a pattern, `..` may stand anywhere too, and takes some members as a list:

```graph
[first, ..middle, last]: [1, 2, 3, 4];  // first is 1, middle is [2, 3], last is 4
```

A pattern that makes names must fit a value in one way only, because a name holds one
value. `[..a, ..b]` could cut `[1, 2, 3]` in four places, so it does not build where it
makes names; `[first, ..middle, last]` cuts every list of two or more in one way. A pattern
that makes no names only needs some way to fit: `[1, 2, 3] is [.., 2, ..]` is `true` (a
`..` with nothing after it is `.._`, any list: [Lists](lists.md#any-rest)).
