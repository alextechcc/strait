# Lists not known yet

Walking a list that arrives while the program runs.

Walking a list that is a set (a field nobody narrows, or an input) gives a set of lists
too, each as long as the one walked. So `[Int32 for _ in List]` is as long as any list, and each of its
members is an `Int32`: a list of any number of `Int32`s. That is the set `[Int32; _]`
([Data structures](../data/README.md)), which is how a set of lists is written; the walk only means the same.

A set of lists is walked as every list in it, in any `in` part, and the walk gives the set of
what each list gives. A `match` on a set whose arms give lists gives such a set (`match of {
"" => [], words: Str => [words] }` on `Str` is `[] | [Str]`), and so does a list chosen by an
input. Lists whose members are all in one set are one set of lists of some lengths: `[] |
[Str]` is `[Str; 0..=1]`, and `[A] | [B]` is `[A | B]`, so walking them is walking a list of
those lengths, member by member. Other lists (`[] | [Int, Int]`, `[A, A] | [B, B]`) are
walked one by one, and the walk is the union of what each gives.
