# Reading a field by its name

Reading a field whose name is held in a value: `s[k]`.

`s.x` reads the field `x`, a name written in the program. `s[k]` reads the field whose name
is the value of `k`, a text, so the name can be worked out, walked or given by Rust:

```graph
point: { x: 3, y: 4 };
which: "y";
a:     point["x"];    // 3: the same as point.x
b:     point[which];  // 4
```

It is the brackets of a list's position ([Lists](lists.md)) given a name instead of a number:
**`x[k]` reads the member of `x` that `k` names.** A text names a field. A whole number names
a position of a list, `rest` that many times and then `first`; a struct whose names are numbers
(`{ i: n for [i, n] in pairs }`) is read by them the same way. A list is a struct, so it has
both: `xs[0]` is `xs.first`, and `xs["len"]` is `xs.len`. Which one a number reads is what
`for` already tells apart: a list is walked as its members in order, a struct as its fields by
name ([Walking with for](../for/README.md)). Nothing here depends on how a name is spelt, and a
name that cannot be written after `.`, such as `"+"`, is read the same way. A key that is
no name (a struct, a number below 0 or with a fraction, a tag) reads the member a rule gives
at it, or `None` ([Members at a key](members-at-a-key.md)).

## What it reads, for each kind of name

| `k` is | `s[k]` is | In Rust |
| --- | --- | --- |
| a text known when compiling, `"x"` | exactly `s.x`, with the same errors | the field: `p.x` |
| one of some names, `k: "x" \| "y"` | the field `k` names: `s.x` when `k` is `"x"`, … | a `match` on `k` |
| any text, `k: Str` | the field `k` names, where `k` is known to be one `s` has | a `match` on `k` |

**The field must be known to be there**, as for `s.x`. (A position of a list is different:
past either end it is `None`, [Lists](lists.md).) Each
name `k` may be is read as `.name` reads it, and each of those reads must build. So
`s[k]` with `k: "x" | "q"` does not build when `s` has no `q`, and the error says why:

```text
f: { k: "x" | "q", v: point[k] };
error[E-NO-FIELD]: nothing says `point` (a struct) has a field `q`
  = because: the name may be `"q"`
  = because: its fields are `x`, `y`
  = help: did you mean `x`?
```

A name that may be any text, a text in `Str`, may be none of the fields, so it must be
narrowed first, with a `match`:

```graph
f: { k: Str, v: match k { n: ("x" | "y") => point[n], _ => 0 } };
```

To have an answer for a name that is not there instead, read it with the library's `get`,
which gives the field or `Missing` ([Values that may be missing, maps and
sets](../library/values-that-may-be-missing.md)). The two are one idea with two answers
for "not there": `s[k]` says the name is there and is refused when that cannot be seen;
`get` asks, and answers `Missing`. `(get: { from: s, at: k }).value` is `s[k]` where `s` has
a field named `k`, and `Missing` where it has none.

**A map's names arrive while the program runs**, so a name in `Str` may always be none of
them: `rates[k]` with `k: Str` does not build, and its help is `get`. A field a map has in
every value of its set is read with brackets as with `.`: `({ unit: "km" }: rates)["unit"]`
is `"km"`.

**Static and dynamic agree.** What the compiler says `s[k]` is, is what it is as the program
runs: the union of the fields `k` may name, each chosen exactly when `k` is its name. A
struct narrowed by `Closed` and an open one are read the same way, because a value has the
fields its set gives it and no others ([Saying a struct has no other
fields](../structs/saying-a-struct-has-no-other-fields.md)): reading a name that some value
of its set does not have is refused in both.

## Choosing fields by a walk

Since the name can be a walked value, a struct can be made by choosing another's fields by
name:

```graph
Point: { x: Int32, y: Int32, z: Int32 };
flat:  { p: Point, value: { n: p[n] for n in in ["x", "z"] } };  // { x: …, z: … }
```

And a table of names can say which field each entry reads. Here each operator of a small
syntax table reads the field its row names (an operator is a field, `add` or `mul`, of the
values on either side, [Operators](../operators/README.md)):

```graph
Binary:     { left: Number, right: Number };
binary_ops: { k: v for [k, v] in [["+", "add"], ["*", "mul"]] };
binary: {
    op: { ..Binary, value: ((left[f] | right[f]): { left, right }).value }
    for [op, f] in (data: { struct: binary_ops }).value
};
three: (binary["+"]: { left: 1, right: 2 }).value;  // 3
six:   (binary["*"]: { left: 2, right: 3 }).value;  // 6
```

`binary` has the fields `"+"` and `"*"`, which only brackets can read.

## In Rust

A name known when compiling leaves nothing: `p["y"]` is `p.y`. A name chosen while the
program runs, from some texts, is a `match` on the text:

```graph
Point: { x: Int32, y: Int32, z: Int32 };
pick:  { k: "x" | "y" | "z", p: Point, v: p[k] };
pick.build.visible: true;
```

```rust
pub fn v(&self) -> i32 {
    match self.inputs.k.get().as_str() {
        "x" => self.inputs.p.x,
        "y" => self.inputs.p.y,
        _ => self.inputs.p.z, // `K` holds only "x", "y" and "z"
    }
}
```

A field chosen by a walk is a plain field of the struct Rust is given (`flat` above is a
struct with `x` and `z`). A name that is a number is not a Rust name, so the field `0` of a
known struct is `_0` in Rust, and `words[k]` with `k: 0 | 1 | 2` is a choice on `k`. A map from Rust is read with `get`, which is one `get` of its
`HashMap`: `prices.get(&item).copied().unwrap_or(-1)` for
`match (get: { from: prices, at: item }).value { Missing => -1, c => c }`.
