# Lists

The library's definition of a list.

Every list ([Data structures](../data/README.md)) is an ordinary definition:

```graph
Empty:  { len: 0 };
Cons:   { first: _, rest: List, len: rest.len + 1 };
List:   Empty | Cons;
```

`List` mentions itself, and holds what can be built from it in finitely many steps
([Sets, and names that mention themselves](../sets-and-self/README.md)): `Empty`, then every list of one member, then of two, and so on. So every
list ends, and its `len` is a whole number. `List` is `[_; _]`, and `List & { len: 3 }` is
`[_, _, _]`.

`[]` is short for `Empty`, and `[a, ..r]` for `Cons & { first: a, rest: r }`. A struct you
write out with `first` and `rest` is a list when you say which shape it is, at each level:

```graph
written_out: Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } };   // [10, 20]
```

Saying only `List & { first: 10, … }` is not enough: structs are open, so `{ len: 0 }` does
not rule out a `first`, and the result could be either shape. A struct with `first` and
`rest` and nothing else is not a list, has no `len`, and fits no list pattern. `xs: Cons`
says a list is known not to be empty.
