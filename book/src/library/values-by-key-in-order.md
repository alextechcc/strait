# Values by key, in order

The library's `OrderedMap`: values read by key, kept in the order they were added.

A struct already holds values by name, but it keeps no order: `for` walks its fields by name,
numbers first and then the rest alphabetically ([Structs](../for/structs.md)), and two structs
with the same fields are one value, whatever order they were written in. When the order the
entries were added in matters (the rows of a table, the lines of a bill, the headers of a
request), the library's `OrderedMap` keeps it. It is written in the [prelude](prelude.md) as a
list of pairs and three fields worked out from it:

```graph
OrderedMap: {
    pairs:  [[_, _]; _],
    keys:   [k for [k, _] in pairs],
    values: [v for [_, v] in pairs],
    at[k for [k, v] in pairs]: v,
};
```

You give `pairs`, each a `[key, value]`. `keys` and `values` are lists, in the order of the
pairs. `at` is a struct given a member for each pair, `at[k for [k, v] in pairs]: v` ([Walking with for](../for/README.md)),
read as any struct is: `at[k]` is the value for the key `k`
([Reading a field by its name](../data/reading-a-field-by-its-name.md)), and `get` answers
`Missing` for a key that is not there.

```graph
rows:  OrderedMap: { pairs: [[n, f"row {n}"] for n in 0..3] };
third: rows.values[2];  // "row 2": by position
one:   rows.at[1];      // "row 1": by key
ids:   rows.keys;       // [0, 1, 2]
```

- **The order is part of the value.** It is held in `pairs`, so two ordered maps with the
  same entries in another order are two values: `same` says they are not the same, and says
  their `at`s are.
- **A key is read through `at`.** `m.at[k]`, not `m[k]`, so that a key can never be taken for
  one of the map's own fields: a key `"keys"` is `m.at.keys`, and `m.keys` is still the list.
- **One key with two values makes `at` `NotUnique`**, as for any map made from pairs
  ([Values that may be missing, maps and sets](values-that-may-be-missing.md)). `pairs`,
  `keys` and `values` are still there to read. A key given twice with the same value is one
  field of `at`, and is in `keys` twice.

```graph
bill:  OrderedMap: { pairs: [["tea", 3], ["bun", 5], ["tea", 4]] };
first: bill.values[0];  // 3: the value added first
names: bill.keys;       // ["tea", "bun", "tea"]
clash: bill.at;         // NotUnique: "tea" is 3 and 4
```

## Pairs that arrive while the program runs

The pairs may be given by Rust. `at` is then a map whose names arrive while the program runs,
or `NotUnique`, so it is matched first and read with `get`: a key that may be any text is not
known to be one of its names, and `found[item]` does not build.

```graph
till: {
    items: [[Str, Int32]; _],  // a name and a price, given by Rust
    item:  Str,
    menu:  OrderedMap: { pairs: items },
    count: menu.values.len,
    first: match menu.values { [v, ..] => v, [] => 0 },
    price: match menu.at {
        NotUnique => -2,
        found => match (get: { from: found, at: item }).value { Missing => -1, c => c },
    },
};
```

A value at a position is read with brackets, as in any list, and is `None` where the list is
shorter ([Lists](../data/lists.md)): `menu.values[0] or 0` is `first` again, said the other
way, and `menu.values[i] or 0` with `i` given by Rust reads the position `i`, counted from the
end when it is below 0.

In Rust the pairs are kept once, as Rust gives them, a `Vec` of `(key, value)`. The length
of `values` and its first member are read from it; `at` is a map made from the pairs the
first time it is read, and kept until they change, and `get` is one lookup in it. What no
field the program reads needs is not made. It is not an `IndexMap`: a key may come twice in
`pairs`, which an `IndexMap` cannot keep, and a program that reads only by position pays for
no lookup.
