# Everything is lazy

Nothing is worked out before something needs it, and nothing that can be worked out is
stored. The example is `my_box` from [Copying](../set-operations/copying.md).

- **Nothing is computed until it is asked for.** Reading `my_box.area` multiplies. If
  nothing reads `my_box.perimeter`, it is never worked out. Statements and the members of
  a list are the same.
- **A computed value is not stored.** `my_box` holds a `width` and a `height`. Its `area`
  and `perimeter` take no room: they follow from the other two.
- **Every value is checked, not just the ones that are reached.** Wherever the program has
  a value (a name, a field, a member, what a `match` looks at), it must be known not to be
  empty, even if nothing reads it, and even if, as the program runs, that place is never
  reached. Otherwise a value could be wrong without anyone noticing.
