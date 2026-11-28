# Lists not known yet

Walking a list that arrives while the program runs.

Walking a list that is a set (a field nobody narrows, or an input) gives a set of lists
too, each as long as the one walked. So `[Int32 for _ in List]` is as long as any list, and each of its
members is an `Int32`: a list of any number of `Int32`s. That is the set `[Int32; _]`
([Data structures](../data/README.md)), which is how a set of lists is written; the walk only means the same.
