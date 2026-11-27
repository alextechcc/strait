# Values that may be missing, maps and sets

Values that may be missing, maps and sets held as data.

A value that may be missing is a set with `None` in it. `None` is an id (`None: id;`, [Identity](../structs/identity.md)), as are the library's other answers:
`None`, `Missing`, `NotANumber`, `Less`, `Same`, `Greater`, `Unordered` and
`NotUnique`:

```graph
maybe: Int32 | None;
```

A field of `None` is `None`, so `user.address.city` is `None` as soon as one step is, and
`a ?? b` is `a`, or `b` where `a` is `None`. It is a narrowing of the prelude's `otherwise`
with `a` and `b` as `left` and `right`, as `a + b` is a narrowing of `a.add`, and `b` is
worked out only where it is read. A position past the end of a list is `None` too
([Lists](../data/lists.md)):

```graph
user:  { name: "ann", address: None };
city:  user.address.city ?? "unknown";  // "unknown"
xs:    [3, 1, 2];
last:  xs[-1] ?? 0;                     // 2
fifth: xs[4] ?? 0;                      // 0
```

`??` is looser than `or` and tighter than `|`: `x.n ?? 0 + 1` is `x.n ?? (0 + 1)`. In Rust,
`Int32 | None` is an `Option<i32>`, and `??` its `unwrap_or`.

A **map** is a struct whose field names arrive while the program runs. It is made from
`[name, value]` pairs with a `for` in braces, `{ k: v for [k, v] in pairs }` ([Walking with for](../for/README.md)). Pairs that arrive from Rust
are not known to give each name one value, so the result may be `NotUnique`:

```graph
incoming: [[Str, Float64]; _];          // given by Rust
rates:    { k: v for [k, v] in incoming };         // a map, or NotUnique
use:      match rates {
    NotUnique     => 0.0,                            // a name came twice, with two values
    m             => …,                              // m is the map
};
```

A map's fields are not known, so it is read with `get`, and the answer is the value or
`Missing`. `rates[k]` does not build for a name not known when compiling: brackets read a
field known to be there ([Reading a field by its name](../data/reading-a-field-by-its-name.md)),
and `get` is the read that may find nothing. It is walked with `for`, as any struct is, a name and a value for each entry, so
`[k for k: _ in rates]` are its names. Its names are data: a name `add` that arrives is not `+`.

A map may also have fields that are known when the program is compiled:
`{ unit: "km" }: rates`. The known fields are worked out then and not stored ([Compile time and run time](../compile-and-run-time/README.md));
only the names that arrive are kept, in the map's store. A name that arrives and is also a
known field must give it the same value, or the result is `NotUnique`, as for two pairs that
give one name different values.

A **set you hold as data**, such as the users seen so far, is a set like any other, made
from a list with `in` ([Sets, and names that mention themselves](../sets-and-self/README.md)):

```graph
names: ["ann", "bo", "ann"];
users: in names;                          // "ann" | "bo"
known: "ann" is users;                    // true
count: users.len;                         // 2
loud:  [u.upper for u in users.members];  // ["ANN", "BO"]
```

It is the same kind of thing as the sets of [The idea](../getting-started/README.md), which say what a name could be: a
set of names is a set, whether it is used as a type or held as data. The library keeps it
in a `HashSet` (see [Stores](stores.md)), which answers `is` and `len` quickly.

## A set that depends on an input

The list `in` is given may be worked out from inputs, and so be known only when they are
given. The set is then the members the list has once they are:

```graph
UserId:   Str: r"u[0-9]+";
users:    { who: name for [who, name] in [[UserId, Str]; _] }: {};  // given later
selected: in [who for who: _ in users];  // one of the users there are
ids:      [Int32; _];  // given later
pick:     in ids;  // one of its members
```

Before `users` is given, `selected` is a member of the list of the users' ids, which the
compiler knows only as a `UserId`. Once it is given, `selected` is one of them: given
`users: { u1: "Ann", u2: "Bo" }`, `selected: "u7"` does not build, and says that `"u7"` is
not in `in [who for who: _ in users]`. It is one rule: `in xs` is the set of the members of
`xs`, whatever `xs` is when it is known, and the compiler before the inputs are given and the
running program after agree on it. A set of lists used where a list is needed is some member
of it, as any set is ([Sets, and names that mention themselves](../sets-and-self/README.md)), so
`in ids` with `ids` not given yet is "a member of whatever list `ids` will be".

`in` takes a list. A map is a struct, and its names are walked out of it with `for`:
`in users` does not build, `in [who for who: _ in users]` is the set of its names.

A struct Rust runs tests such a field as one of its conditions, as it tests `lo <= hi`
([Structs Rust runs](../rust/structs-rust-runs.md)): `new` and `update` refuse inputs whose `pick` is
not among `ids`, and taking a user away together with the comments that name them, in one
`update`, goes through. For a list Rust walks it (`ids.as_slice().contains(&pick)`); for the
names of a map it asks the map (`users.contains_key(&selected)`), and the list of names is never
made.

