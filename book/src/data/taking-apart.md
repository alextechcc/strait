# Taking apart

The examples use `pair` and `longer` from [Lists](lists.md) and `point` from [Structs say what is known](../structs/structs-say-what-is-known.md).

The left of a statement is a pattern too, shaped like the value it takes apart. Each name
in it is a statement about that name, in the scope the pattern is written in. The plain
`name: …` statement is the simplest case: a pattern that is one name.

```graph
[one, two]:         pair;           // one is 10, two is 20
[head, ..tail]:     longer;         // head is 1, tail is [2, 10, 20]
{ x: left, y: up }: point;          // left is 3, up is 4
{ x: across }:      point;          // only the field wanted
{ y }:              point;          // y is 4: `{ y }` names the field `y` as `y`
[[a, b], { y: c }]: [pair, point];  // patterns nest
```

| Pattern | Fits | Names |
| --- | --- | --- |
| `n` (a name not defined at the top level) | anything | the value |
| `Str`, `Odd` (a name defined at the top level), in a `match` arm or a `for` | what is in that set | nothing |
| `n & > 5` | what is in the set | the value |
| `0`, `> 0`, `== a`, `_ & Str`, `^b` | what is in the set | nothing |
| `_` | anything | nothing |
| `[p, q]` | a list of exactly two | what `p` and `q` name |
| `[p, ..more]` | a list of one or more | what `p` names, and the rest |
| `[p, ..middle, q]` | a list of two or more, cut in one way only ([Again and again](again-and-again.md)) | what `p`, `middle` and `q` name |
| `{ x: p, y: q }` | a struct that has `x` and `y` | what `p` and `q` name |

A name in a pattern is a statement like any other. On the left of a statement, the
pattern is in the scope around it, so a name already said there is narrowed further:
with `limit: 10;` beside it, `[limit, x]: pair;` also says `limit` is the first member of
`pair`, and if the two differ, `limit` is `never`. In a `match` arm or a `for`, the pattern has a
scope of its own, so the names it makes are new.

In a `match` arm or a `for`, a bare name follows Rust's rule. A name defined at the top level
of the program (a statement of the file, a `tag`, or a library name such as `Str` or `None`)
means its set there, as it does anywhere else: the pattern `Str` fits a value known to be a
text, and `Odd` fits the tag `Odd`. Any other bare name makes a new name, which fits anything,
and hides a name of the same spelling made by a pattern or a field around it. To test a piece
and name it too, write the set after `&`: `s & Str`. To test against a name that is not
top-level, such as a field or a name an outer pattern made, write `^b`: in a pattern,
`^name` is the set `name` already is, and makes no name. `{ a: Int8, b: Int32, w: a is ^b }`
asks whether `a` is `b`'s value. A new name that hides another name and is never used is
refused, since it would fit anything.

A value that does not fit the pattern leaves the names in it empty: `[one]: pair;` makes
`one` `never`, because `pair` has two members. Where a value may or may not fit, use
`match` ([Match](../match/README.md)).

These are the only patterns that name things. They are used in three places, and mean the
same in each, except that a bare top-level name is a test only in the last two: the left of
a statement, the arm of a `match`, and between `for` and `in` ([Walking with for](../for/README.md)).
