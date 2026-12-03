# Said with what is there

What other languages have a name for, said with the language as it is.

Much of what other languages have a name for is already said by a pattern, a `for`, or a
field of a list. With `xs`, `ys` lists, `xss` a list of lists, and `a`, `b`, `d`, `v` values:

| To say | Write |
| --- | --- |
| every member is above 0 | `xs is [> 0; _]` |
| some member is above 0 | `xs is [.., > 0, ..]` |
| `v` is one of the members | `v is in xs` |
| no member is there twice | `xs.is_unique` |
| a list that may hold no repeat | `{ ids: [UserId; _], ids.is_unique: true }` |
| how many members are above 0 | `[x for x: > 0 in xs].len` |
| the first three; all but the first three | `xs[..3]`; `xs[3..]` |
| the last member | `xs[-1]` (`None` for `[]`), or taken apart: `[.., last]: xs;` |
| the three largest | `xs.sorted.reversed[..3]` |
| the smaller of two values; the larger | `[a, b].min`; `[a, b].max` |
| two lists as one | `[..xs, ..ys]` |
| a list of lists as one list | `[m for part in xss for m in part]` |
| the sum of the squares | `[x * x for x in xs].sum` |
| every fifth number up to 20 | `[i * 5 for i in 0..=4]` |
| a whole number from 1 to 6 | `1..=6` |
| a text three times over | `(join: { parts: [s; 3], by: "" }).text` |
| `v`, or `d` where it is missing | `match v { Missing => d, found => found }` |
| `v`, or `d` where it is `None` (or any `Failure`) | `v or d` |

The first two are sets of lists ([Data structures](../data/README.md)): "every member is above 0" is being in the set
of lists whose members are all above 0. So they are also how a list is narrowed, not only
asked about: `Positives: [> 0; _];`.
