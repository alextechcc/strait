# Lists

The library's definition of a list.

Every list ([Data structures](../data/README.md)) is a record of one ordinary definition, whose
entries are at its positions (OPEN_QUESTIONS 159):

```graph
// not in the example: the library's own definitions (`lists.graph`), their first lines
List:     { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..] };
NonEmpty: List: { len: > 0 };
```

A list holds its `len` and an entry at each position below it, and nothing more: every key in
`0..len` has a member and no other key does. `first` is the entry at 0 (`None` for the empty
list), and `rest` the part after it (the empty list for the empty list). Every other field of
a list (`sum`, `sorted`, `count[x]`, …) is written in `List` from these, and reads itself at
`rest` where it walks the list: `sum: match len { 0 => 0, 1 => first, _ => first + rest.sum }`.
`rest` is a view of the same members, so such a field walks the list once.

`List` mentions no other list, so it is not a set that mentions itself: every list ends because
its `len` is a whole number. `List: { len: 3 }` is `[_, _, _]`, and `List` is `[_; _]`.

`[a, b]` is short for `List: { len: 2, self[0]: a, self[1]: b }`, and `[]` for
`List: { len: 0 }`. A record you write out with `len` and its entries is a list when you say
it is a `List`:

```graph
written_out: List: { len: 2, self[0]: 10, self[1]: 20 };  // [10, 20]
```

Saying only `{ len: 2, self[0]: 10, self[1]: 20 }` is not enough: structs are open, and a
record with a `len` and entries is no list until `List` says so, so it has none of the fields
a list has and fits no list pattern. A record of `List` with an entry at a key that is no
position below its `len` (`List: { len: 1, self[3]: 4 }`) has no value.

`xs: NonEmpty` says a list is known not to be empty: its `first` is a member, not `None`, and
it has a `min` and a `max`, which the empty list has not.
