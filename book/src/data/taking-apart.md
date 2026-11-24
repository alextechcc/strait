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
| `n`, a name nothing in scope says anything about | anything | the part |
| `n`, a name something in scope says something about (`Str`, `None`, `limit`, a field, a name an outer pattern made) | what is in that name's value | nothing |
| `n: > 5` | what is in the set, and in `n` if `n` is read | the part, if `n` is new |
| `0`, `> 0`, `== a`, `_: Str`, `^b` | what is in the set | nothing |
| `_` | anything | nothing |
| `[p, q]` | a list of exactly two | what `p` and `q` name |
| `[p, ..more]` | a list of one or more | what `p` names, and the rest |
| `[p, ..middle, q]` | a list of two or more, cut in one way only ([Again and again](again-and-again.md)) | what `p`, `middle` and `q` name |
| `{ x: p, y: q }` | a struct that has `x` and `y` | what `p` and `q` name |
| `k: v` after `for` | a field of a struct walked: `k` its name, `v` its value ([Structs](../for/structs.md)) | what `k` and `v` name |

**One rule for every name in a pattern.** A name is *read* if anything in scope says
something about it: a statement of the file or of an included file, a name of the library
or of the language (`Str`, `Int`, `None`, `Missing`), a field of the braces around, a name an
outer arm or `for` made. Then the pattern means that name's value, as a set, and the part
looked at must be in it: the pattern `Str` fits a text, `Odd` fits the tag `Odd`, and with
`limit: 10;` in the file, `match n { limit => … }` asks whether `n` is 10. Otherwise the
name is *new*: it is the part, narrowed by whatever else the pattern says about it. `n:
Int` is a new `n` that is in `Int`; it says of the part what the statement `n: Int` says of
a name. A name said twice in one pattern is one name, so the parts must be equal: `[a, a]`
fits `[1, 1]` and not `[1, 2]`.

The rule is the same in every place a pattern is written: an arm of a `match`, between `for`
and `in`, after `is`, and nested inside lists and structs. On the left of a statement the
pattern is in the scope the statement is a statement of, and its names are that scope's own
names: the statement says something about them, so it narrows them. With `limit: 10;`
beside it, `[limit, x]: pair;` also says `limit` is the first member of `pair`, and if the two
differ, `limit` is `never`.

`^name` in a pattern is the value `name` already has one scope out, and makes no name:
`{ a: Int8, b: Int32, w: a is ^b }` asks whether `a` is `b`'s value (here `a is b` does the
same, since `b` is a field of the braces around).

**Choosing a name.** Since what is in scope decides, a name that is meant to be new must be
one nothing else has. The compiler says so when it may not be:

- an arm that is only a new name, which the arm never reads, one slip from a tag or a set in scope, is most likely that name misspelt:

  ```text
  warning[W-PATTERN-NEW-NAME]: this makes a new name `Missign`, which fits anything: nothing in scope is called `Missign`
    = help: did you mean `Missing`? To name the part, choose a name further from it
  ```

- a name that is read only because an included file has it (the HTML library names its
  elements `a`, `b`, `p`, `item`, …):

  ```text
  warning[W-PATTERN-READS]: `item` here tests against `item` from `html.graph`
    = help: a name something says something about is read in a pattern; to name the part, choose a name nothing else has (`item_`, say)
  ```

A value that does not fit the pattern leaves the names in it empty: `[one]: pair;` makes
`one` `never`, because `pair` has two members. Where a value may or may not fit, use
`match` ([Match](../match/README.md)).

These are the only patterns that name things. They are used in four places and mean the
same in each: the left of a statement, the arm of a `match`, between `for` and `in`
([Walking with for](../for/README.md)), and after `is`.
