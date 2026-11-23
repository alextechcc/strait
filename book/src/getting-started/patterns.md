# Patterns

What may stand on the right of `:` in a [statement](basic-syntax.md).

Everything on the right of `:` is a pattern, and a pattern is a way of writing a set.

| Pattern | The set it writes |
| --- | --- |
| `3`, `"red"` | that one value |
| `Int32`, `Str` | a named set |
| `a` (any name) | whatever `a` is known to be |
| `_` | anything |
| `> 0`, `<= hi`, `== a` | everything that compares so |
| `a + 1`, `w * h` | the value worked out |
| `p \| q` | what is in either |
| `p & q` | what is in both |
| `[p, q]` | a list: values in order |
| `{ x: p, y: q }` | a struct: values by name |
| `in xs` | every member of the list `xs` |
| `r"[a-z]+"` | the texts the regex matches, the whole text (Rust's regex syntax) |

```graph
Small: 1 | 2 | 3;
Adult: Int & >= 18;
Teen:  Int & >= 13 & < 20;

primes: [2, 3, 5, 7];
Prime:  in primes;          // the same set as 2 | 3 | 5 | 7
Digit:  in 0..=9;           // the whole numbers 0 to 9

Word:   Str & r"[a-z]+";    // the texts made only of a to z
```

`0..=9` is the list of the whole numbers from 0 to 9 ([Data structures](../data/README.md)), so `in 0..=9` is the set of
them: a range of whole numbers, as a set, is `in` and the range.

A regex is a set of texts, as a bound is a set of numbers. Like a bound, which reads the
`cmp` of what it is asked about ([Operators](../operators/README.md)), it asks only about something known to be a
text: on a value that might be something else, narrow it with a `match` first.

`Adult` is a name like any other. Nobody narrows it to one value, and that is all a type
is.

Parentheses only group: `(a + b) * c`. `.` binds most tightly, then `* / %`, then
`+ -`, then the comparisons, then `not`, `and` and `or`, then `&`, then `|`. Operators
of the same rank group from the left: `a - b - c` is `(a - b) - c`.

These words belong to the language and cannot be names: `match` `for` `in` `is` `and`
`or` `not` `export` `include` `extern` `tag` `here` `as` `fn` `any` `never` `type` `if`
`then` `else` `where` `impl` `static`.
