# Walking a set of lists

Walking a list that arrives while the program runs.

Walking a list that is a set (a field nobody narrows, or an input) gives a set of lists
too, each as long as the one walked. So `[Int32 for _ in List]` is as long as any list, and each of its
members is an `Int32`: a list of any number of `Int32`s. That is the set `[Int32; _]`
([Data structures](../data/README.md)), which is how a set of lists is written; the walk only means the same.

A set of lists is walked as every list in it, in any `in` part, and the walk gives the set of
what each list gives. A `match` on a set whose arms give lists gives such a set (`match
content { "" => [], words: Str => [words] }` on `Str` is `[] | [Str]`), and so does a list
chosen by an input. Lists whose members are all in one set are one set of lists of some
lengths: `[] | [Str]` is `[Str; 0..=1]`, and `[A] | [B]` is `[A | B]`, so walking them is
walking a list of those lengths, member by member. Other lists (`[] | [Int, Int]`, `[A, A]
| [B, B]`) are walked one by one, and the walk is the union of what each gives.

The rest of the list notation reads a list in a set as it reads a list written out, and says
what it can of the set:

- **A part** `xs[a..b]`, with ends worked out as the program runs, is the members at those
  positions, as many as the list has, as for a list written out: an end past the list's end
  is its end, and a part whose end is before its start is `[]`. Each end must be known to be
  a whole number from 0 on (a written end below 0 has no value; one that may be below 0 is
  not built yet). Its members are in the set the list's members are in.
  `[xs[k..] for k in 0..xs.len + 1]` is every rest of `xs`, and
  `xs[r + k * n .. r + (k + 1) * n]` walks it in groups of `n`: `(xs.len - xs.len % n) / n`,
  how many whole groups there are, is a whole number (`a` less `a % b` is whole `b`s,
  [Families](../operators/families.md)). In Rust the part is the slice `xs[a..b]`, each end
  cut at `xs.len()` where some list of the set may be shorter.
- **A list pattern** splits the set as a `match` splits any set ([Match](../match/README.md)):
  `[x, ..rest]` takes the lists of one member or more, so in its arm `first` is there, and `x`
  is in the members' set. That holds of a list written with members and then a list in a
  set: `["a", ..xs]` fits `[w, v, ..more]` where `xs` has a member, and `v` is `xs`'s first.
  `List` itself (a field asked again inside its own definition is the set its statement
  says) is split the same way: `[one, ..later]` on `List` is the lists of one member or more.
- **Two sets of lists of any length** meet member by member: `[A; _]: [B; _]` is `[A: B; _]`.
