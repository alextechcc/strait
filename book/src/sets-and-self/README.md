# Sets, and names that mention themselves

A set can be written by listing its members, and a name may mention itself in its own
definition. `in xs` ([Basic syntax](../getting-started/basic-syntax.md)) is the set of the
members of a list, so a set can be written as a list:

```graph
Vowel:   in ["a", "e", "i", "o", "u"];
Squares: in [x * x for x in 1..10];
```

Most sets are only ever asked whether something fits: `Int32` and `r"[a-z]+"` cannot be
listed. A set made with `in` from a list can be listed too, since its members are finitely
many. It keeps them as data: its field `members` is a list of them, each once, in the order
they first come in the list, and its `len` counts them. A set is walked through that list:

```graph
seen:  in ["ann", "bo", "ann"];          // "ann" | "bo"
count: seen.len;                         // 2
loud:  [s.upper for s in seen.members];  // ["ANN", "BO"]
```
