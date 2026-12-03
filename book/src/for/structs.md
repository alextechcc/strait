# Structs

Walking the fields of a struct. The examples use `point` from [Structs say what is known](../structs/structs-say-what-is-known.md), and `cost` is from [Walking with for](README.md).

A struct is walked as its `[name, value]` pairs: `for [k, v] in point` walks each
field the struct is known to have, `k` its name and `v` its value, given or computed, copied or from another piece,
operators included, and `self`, which every struct has ([The whole value:
`self`](../names/naming-the-value.md)). Names that are numbers come first, in order, then the others in
alphabetical order. Nothing is provided for this: walking is what `for` does to a struct, as
it walks a list's members. The names are known without working anything out, and a
member's value is worked out when the walk reads it: `[k for [k, _] in point]` reads no
value, and `[v for [k: != "x", v] in point]` does not read `x`. A field is chosen by its
name with a text in the pattern: `[v for ["x", v] in point]` is `[3]` (where nothing else
called `v` is in scope; written as `v: [v for …]` it would read itself). `k` and `v` are patterns like any other ([Taking apart](../data/taking-apart.md)): a name
nothing around says anything about is new, and one something says something about is read,
so `[k for [k, Int] in point]` is the names of the fields whose value is an `Int`. `.x` on its
own is a field name as a value. The value a walk pairs with a name `k` is `s[k]`
([Reading a field by its name](../data/reading-a-field-by-its-name.md)).

A struct is walked only this way: `for p in point` does not build (`E-WALK`), nor does
`for k: v in point`, the walk of fields before question 145 (`x: P` is the member `x` narrowed
by `P`, as it is over a list, and the help writes the pair). A list of pairs is taken apart
with `[a, b]` as well.

A struct read as a map, its names and values, is its data: `(data: { struct: point }).value` is
its `[name, value]` pairs but for what every struct has (`self`), what is notation (`repr`)
and how it is built (`build`). A walk of the struct itself would give `self` too, and a
struct written from it would say its `self` is something else, which no struct is. A walk
in the key after a name gives that struct a member for each member walked, `name[k for p in
xs]: v`; the key `k` is read, not written:

```graph
twice[k for [k, v] in (data: { struct: point }).value]: v * 2;  // { x: 6, y: 8 }
```

A container of yours keeps what it holds in a list, an ordinary field. Walking the container
walks its fields (`items` among them); walking the list walks what it holds:

```graph
Bag:  { items: [Int32; _] };
b:    Bag: { items: [5, 6] };
more: [x * 2 for x in b.items];  // [10, 12]
```

A walk may give any name. The names a walk gives are data: `+` does not read an `add` given
that way, since an operator is read only from a field written in braces
([Operators](../operators/README.md)).

Two members that give the same name and the same value give one field. When two give one
name different values, the result is not a struct but `NotUnique`, so a walk after a name
gives the struct or `NotUnique`. (Braces of no name, `{ self[k for p in xs]: v }`, are a
struct: they are empty there, as `{ self: 3 }` is.) Where the compiler can see that no name gets two
values, the result is known to be the struct, and `NotUnique` does not come into it.
That is so when the names come straight from the fields of one struct, as in `twice`
above and `cost` on [Walking with for](README.md), and when the compiler can see every member. Otherwise, as with
pairs that arrive from Rust, whoever uses the result matches ([The library](../library/README.md)).

Walking a list walks its members. To have the positions as well, walk the positions:

```graph
numbered: [[i, xs[i]] for i in 0..xs.len];  // [[0, 3], [1, 1], [2, 2]]
```
