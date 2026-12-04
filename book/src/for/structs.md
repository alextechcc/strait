# Structs

Walking a value's entries, and a struct's fields. The examples use `point` from [Structs say what is known](../structs/structs-say-what-is-known.md), and `cost` is from [Walking with for](README.md).

`for` walks a value's entries ([Members at a key](../data/members-at-a-key.md)): a list gives
its members in order, and any other value gives its `[key, value]` pairs, the keys that are
numbers first, ascending, then the texts in alphabetical order. A struct's fields are not its
entries, so a struct is walked as its fields through `fields`, the member every struct has
that sees its fields as entries keyed by their names ([Reading a field by its
name](../data/reading-a-field-by-its-name.md)): `for [k, v] in point.fields` walks each field
the struct is known to have, `k` its name and `v` its value, given or computed, copied or from
another piece, operators included. It leaves out what every struct has, `self` and `fields`
itself: what `{}`, the set of all structs, has ([The whole value:
`self`](../names/naming-the-value.md)), not a rule about how a name is spelt.

The names are known without working anything out, and a field's value is worked out when the
walk reads it: `[k for [k, _] in point.fields]` reads no value, and `[v for [k: != "x", v] in
point.fields]` does not read `x`. A field is chosen by its name with a text in the pattern:
`[v for ["x", v] in point.fields]` is `[3]` (where nothing else named `v` is in scope;
written as `v: [v for …]` it would read itself). `k` and `v` are patterns like any other
([Taking apart](../data/taking-apart.md)): a name nothing around says anything about is new,
and one something says something about is read, so `[k for [k, Int] in point.fields]` is the
names of the fields whose value is an `Int`. `.x` on its own is a field name as a value. The
value a walk pairs with a name `k` is `s.fields[k]`.

A struct that writes no entries is not walked itself:

```text
names: [k for [k, _] in point];
error[E-NO-ENTRIES]: `for` walks a value's entries, and this struct has none
  = because: a struct has only the entries it writes, with `name[k …]: v` or `self[…]: v`; its fields are not entries
  = help: walk its fields with `.fields`: `for [k, v] in s.fields`
```

Nor does a rule over a set of keys, which lists none of them: `[k for [k, _] in double]`, with
`double[n: Int]: n * 2`, is refused with `E-WALK` (`for` walks a value's entries, and a rule
over a set of keys lists none of them), and its help is to walk a list of the keys wanted and
read each. `for k: v in point`, the walk of fields before question 145, does not build either
(`x: P` is the member `x` narrowed by `P`, as it is over a list, and the help writes the
pair). A list of pairs is taken apart with `[a, b]` as well.

A walk in the key after a name writes that name's entries, one for each member walked,
`name[k for p in xs]: v`; the key `k` is read, not written:

```graph
twice[k for [k, v] in point.fields]: v * 2;  // self["x"]: 6, self["y"]: 8
```

A container of yours keeps what it holds in a list, an ordinary field. Walking the
container's fields walks `items` among them; walking the list walks what it holds:

```graph
Bag:  { items: [Int32; _] };
b:    Bag: { items: [5, 6] };
more: [x * 2 for x in b.items];  // [10, 12]
```

A walk may give any key. The entries a walk writes are data: `+` does not read an `add` given
that way, since an operator is read only from a field written in braces
([Operators](../operators/README.md)).

Two members that give the same key and the same value give one entry. When two give one key
different values, the result is not a struct but `NotUnique`, so a walk after a name gives the
entries or `NotUnique`. Braces of no name, `{ self[k for p in xs]: v }`, write their entries the
same way, and are `NotUnique` there too: the walk writes entries, it is no statement narrowing
the whole struct. Where the compiler can see that no key gets two values, the result is known
to have the entries, and `NotUnique` does not come into it. That is so when the keys come
straight from the fields of one struct, as in `twice` above, from the keys of one value, as in
`cost` on [Walking with for](README.md), and when the compiler can see every member. Otherwise,
as with pairs that arrive from Rust, whoever uses the result matches ([The
library](../library/README.md)).

Walking a list walks its members. To have the positions as well, walk the positions:

```graph
numbered: [[i, xs[i]] for i in 0..xs.len];  // [[0, 3], [1, 1], [2, 2]]
```
