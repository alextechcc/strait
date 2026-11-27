# Taking apart

The examples use `pair` and `longer` from [Lists](lists.md) and `point` from [Structs say what is known](../structs/structs-say-what-is-known.md).

The left of a statement is a pattern too, shaped like the value it takes apart. Each name
in it is a statement about that name, in the scope the pattern is written in. The plain
`name: …` statement is the simplest case: a pattern that is one name.

```graph
[one, two]: pair;                   // one is 10, two is 20
[head, ..tail]: longer;             // head is 1, tail is [2, 10, 20]
{ x: left, y: up }: point;          // left is 3, up is 4
{ x: across }: point;               // only the field wanted
{ y }: point;                       // y is 4: `{ y }` names the field `y` as `y`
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
| `[p, ..]` | a list of one or more | what `p` names: `..` alone is any rest, `.._` ([Lists](lists.md#any-rest)) |
| `[p, ..middle, q]` | a list of two or more, cut in one way only ([Again and again](again-and-again.md)) | what `p`, `middle` and `q` name |
| `{ x: p, y: q }` | a struct that has `x` and `y` | what `p` and `q` name; a field whose pattern names nothing is named as the field, as in `{ y }` (`{ x: Int32 }` names `x`, an `Int32`) |
| `k: v` after `for` | a field of a struct walked: `k` its name, `v` its value ([Structs](../for/structs.md)) | what `k` and `v` name |

**One rule for every name in a pattern.** A name is *read* if anything in scope says
something about it: a statement of the file or of an included file, a name of the library
or of the language (`Str`, `Int`, `None`, `Missing`), a field of the braces around, a name an
outer arm or `for` made. Then the pattern means that name's value, as a set, and the part
looked at must be in it: the pattern `Str` fits a text, `Odd` fits the id `Odd`, and with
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
differ, `limit` is `never`. A name that something *outside* the scope says something about,
and that no statement of the scope writes on its own, is read, as in an arm: in
`[Str, n]: ["a", 2];` the first member must be a text, and `Str` is still the library's.

**A field whose pattern names nothing is named as the field.** `{ y }` names the field `y`
as `y`; so does `{ y: Int32 }`, which also says it is an `Int32`, and `{ y: > 0 }` and
`{ y: _ }`. A pattern that names something names that instead: `{ x: left }` names `left`.
On the left of a statement the field is always a name of the scope. In an arm, between `for`
and `in`, and after `is`, it is named only where the name is new: with a `x` in scope,
`match p { { x: Int32 } => x }` reads that `x`, by the rule above.

`^name` in a pattern is the value `name` already has one scope out, and makes no name:
`{ a: Int8, b: Int32, w: a is ^b }` asks whether `a` is `b`'s value (here `a is b` does the
same, since `b` is a field of the braces around).

**Choosing a name.** Since what is in scope decides, a name that is meant to be new must be
one nothing else has. A pattern that can never match, whatever it is given, does not build.
That is decided from the pattern alone, where what it reads is the same in every place it is
worked out (a name of a file, of the library or of the language, or a value written):

```text
x: match one { number: Numeric => number, _ => 0 };      // with `number: { text: Str }` in the file
error[E-PATTERN-NEVER]: this pattern can never match: `number` here is read: it is this file's `number` (a struct), which is not in `Numeric`
  = because: a name something in scope says something about is read in a pattern, not made (section 4)
  = help: to name the part, choose a name nothing else has (`number_`, say): `number_: …`
```

The same holds between `for` and `in`, after `is`, and nested in a list or a struct:
`[0 for mode: Int in xs]` beside `mode: "fast"` does not build, and nor does
`5 is (Int8: > 200)`, a set written empty. An arm that reads a field of the struct around
or a name an outer arm made may fit in one place and not another, and is only not taken
where it does not fit.

The compiler also warns where a name is read that may well have been meant as a new one:

- an arm that is only a new name, which the arm never reads, one slip from an id or a set in scope, is most likely that name misspelt:

  ```text
  warning[W-PATTERN-NEW-NAME]: this makes a new name `Missign`, which fits anything: nothing in scope is called `Missign`
    = help: did you mean `Missing`? To name the part, choose a name further from it
  ```

- a name that is read only because an included file has it (the HTML library names its
  elements `a`, `b`, `p`, `item`, …):

  ```text
  warning[W-PATTERN-READS]: `item` here tests against `item` from `html.graph`
    = help: a name something says something about is read in a pattern; to name the part, choose a name nothing else has (`item_`, say); to test against the value on purpose, write `== item`
  ```

- a name of the file itself whose value is one value: a number, a text, a list, a struct with
  nothing left to give, or the name being defined. A pattern reads a set or an id (`None`,
  `Int32`, `Small: Int: < 10`, `Point: { x: Int32 }`) to test against it, so those are meant;
  one value is most often a name that was added later, or the name being written:

  ```text
  xs: [name for name in [1, 2]];
  name: xs.len;
  warning[W-PATTERN-READS]: `name` here tests against `name` of this file, which is one value, not a set or an id
    = help: …; to name the part, choose a name nothing else has (`name_`, say); to test against the value on purpose, write `== name`
  ```

  `v: [v for "x": v in point];` reads `v`, the name being worked out, and so is not the `[3]`
  that `[w for "x": w in point]` is. Whether a name is meant is told by where it is defined
  and what its value is, never by how it is spelt.

A value that does not fit the pattern leaves the names in it empty: `[one]: pair;` makes
`one` `never`, because `pair` has two members. Where a value may or may not fit, use
`match` ([Match](../match/README.md)).

## Taking apart inside braces

A statement in braces whose left is a pattern defines the fields its names name, each
narrowed by what the pattern says of it:

```graph
T: { { a: Int32, b: Int32 }: { a: 1, b: 2 }, c: a + b };  // T is { a: 1, b: 2, c: 3 }
```

The right may be anything whose value has those fields, a `match` among them. That is how a
value is worked out from the one before it, field by field: each arm is the whole value, most
often the one before with one field changed (`{ ..before, x: … }`,
[Copying](../set-operations/copying.md)), and the fields are taken apart from it once. Here
the step of a thermostat, with the value before it and the event given by hand (a `Machine`
gives both, [State](../state/README.md)):

```graph
Init:      id;
SetTarget: { value: Int32 };
Thermo: {
    before: { target: Int32, temperature: Int32 } | None,
    event:  Init | SetTarget,
    { target: Int32, temperature: Int32 }: match event {
        Init         => { target: 20, temperature: 20 },
        t: SetTarget => { ..before, target: t.value },
    },
    heating: temperature < target,
};
t0: Thermo: { before: None, event: Init };
t1: Thermo: { before: t0, event: SetTarget: { value: 25 } };  // target 25, temperature 20
```

`target` and `temperature` are fields of `Thermo` like any other, `heating` reads them, and
an arm that gives `before` (`_ => before`) keeps every field as it was. In Rust each field so
taken apart is worked out on its own from the `match`, as if it had been written with a
`match` of its own.

These are the only patterns that name things. They are used in four places and mean the
same in each: the left of a statement, the arm of a `match`, between `for` and `in`
([Walking with for](../for/README.md)), and after `is`.
