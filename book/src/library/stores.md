# Stores

The Rust types that keep the values a program keeps.

Every value the program keeps is kept by a **store**: a Rust type that holds it. By
default the compiler makes one for every set it keeps values of, of the plain kind
[Rust](../rust/README.md) lists: a Rust struct for a struct, an `enum` for a choice, a `Vec` for a
list. That is only a default. Any set can be given a store of your own:

```graph
List.build.rust: "graph_std::VecList";              // the library's own default

Readings: [Reading; <= 64];
Readings.build.rust: "firmware::PoolVec<Reading, 64>";  // a fixed pool: no heap
log:      { latest: Readings, … };
```

`log.latest` is kept in the pool, because it is said to be a `Readings`. Every other list
keeps the default. This is how a program fits a small machine with no heap: give the
sets it keeps stores that allocate from fixed pools, sized for each type.

- **The definition is the meaning; the store is how it is kept.** A store answers what
  the definition lets you look at. For `List`: which of the two shapes a value is, its
  `first` and `rest` (for a `Vec`, `rest` is a view of the same members, one position
  on, so nothing is copied), and making `{ first: x, rest: r }`. Nothing about lists or
  any other set is built into the compiler: it reads these settings, each a set's
  `build.rust`.
- **A store may answer a field more quickly than its definition.** `VecList` gives `len`
  as the `Vec`'s length, and `xs[i]` as a direct read. The definition is what the answer
  means, and the store must give the same answer. The compiler cannot prove that it
  does; it trusts a store as it trusts an `extern` Rust function, and can test the store
  against the definition on many values.
- **A store's limits are part of its set.** A pool that holds at most 64 readings is the
  store of a set that says `len: <= 64`. A longer list is not in that set, so it is
  `never`, and fails where its value is needed, when the program is compiled or through
  a `match`. A store never fails on its own.
- **A field is kept by the store of the set it is said to be in.** A value moved from a
  field of one set to a field of another is copied from one store to the other.
- **A store is closed.** It holds exactly the fields of its definition. A value with an
  extra field, such as `[1, 2]: { colour: "red" }`, does not fit it. Peel the extra off
  first, by making a new list: `[x for x in xs]`.

The library's stores:

| Set | Store | What is quick |
| --- | --- | --- |
| `List` | a `Vec` | `len`, `xs[i]`, parts of a list |
| maps | a `HashMap` | `m[k]`, and making one from pairs |
| sets made from a list | a `HashSet` | whether a value is in it, `len` |
| `Str` | a `String` | a text as a list of characters, without copying |

A store of your own is a Rust type that implements the library's `Store` trait, named
with `Name.build.rust: "rust::Path";` in the same way ([Rust](../rust/README.md)).

One question is not settled: a pool shared by many values can run out even when each value
fits its own set. How that shows in the language is still to be decided.
