# Getting started

## The idea


- **Every name stands for a set of values it could be.** A name nothing has been said
  about could be anything.
- **The one operation is `:`, which narrows what is on its left.** `a: Int32` says `a`
  is somewhere in `Int32`. `a: 3` says it is exactly 3. A name narrowed to one value is
  known.
- **A type and a value are both sets.** `Int32` is a set of many values and
  `3` is a set of one. Both are written on the right of `:`.
- **Nothing is worked out until it is asked for.**
- **Two values with the same definition are the same value.** Where they were written
  does not matter. A struct given the same values as another of the same definition is that
  one, so what is worked out for one is not worked out again for the other.

Everything else in the book is this idea applied: to structures, to values that arrive
while the program runs, and to repetition.
