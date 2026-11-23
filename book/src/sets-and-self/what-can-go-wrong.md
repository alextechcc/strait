# What can go wrong

A name that mentions itself and describes no value.

`{ n: n - 1 }` describes no value, since nothing is one less than itself. So it is
`never`, and does not build. The same goes for a list whose first member needs itself
(`xs: [..xs]`), for a set of lists that would never reach the empty list, and for a struct
whose combining with itself would not end. A list with no end that has a member written
first is a value; what reads to its end does not build
([Lists](../data/lists.md#lists-with-no-end)).
