# Values that may be missing, maps and sets

Tags, maps and sets held as data.

A value that may be missing is a set with a tag in it. The library's tags are
`None`, `Missing`, `NotANumber`, `Less`, `Same`, `Greater`, `Unordered` and
`NotUnique`:

```graph
maybe: Int32 | None;
```

A **map** is a struct whose field names arrive while the program runs. It is made from
`[name, value]` pairs with a `for` in braces, `{ k: v for [k, v] in pairs }` ([Walking with for](../for/README.md)). Pairs that arrive from Rust
are not known to give each name one value, so the result may be the tag `NotUnique`:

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
users: in names;                     // "ann" | "bo"
known: "ann" is users;               // true
count: users.len;                    // 2
loud:  [u.upper for u in users.members];   // ["ANN", "BO"]
```

It is the same kind of thing as the sets of [The idea](../getting-started/README.md), which say what a name could be: a
set of names is a set, whether it is used as a type or held as data. The library keeps it
in a `HashSet` (see [Stores](stores.md)), which answers `is` and `len` quickly.
