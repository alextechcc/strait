# What can go wrong

A name that mentions itself and describes no value.

`{ n: n - 1 }` describes no value, since nothing is one less than itself. So it is
`never`, and does not build. The same goes for a list that would never reach the empty
list, and for a struct whose combining with itself would not end.
