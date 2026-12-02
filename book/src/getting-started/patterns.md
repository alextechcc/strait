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
| `% 2 == 0`, `.len <= 80` | everything the test holds for, with the value put at its start |
| `a + 1`, `w * h` | the value worked out |
| `p \| q` | what is in either |
| `p: q` | what is in both |
| `[p, q]` | a list: values in order |
| `{ x: p, y: q }` | a struct: values by name |
| `in xs` | every member of the list `xs` |
| `r"[a-z]+"` | the texts the regex matches, the whole text (Rust's regex syntax) |

```graph
Small: 1 | 2 | 3;
Adult: Int: >= 18;
Teen:  Int: >= 13: < 20;

primes: [2, 3, 5, 7];
Prime:  in primes;  // the same set as 2 | 3 | 5 | 7
Digit:  0..=9;      // the whole numbers 0 to 9

Word: Str: r"[a-z]+";  // the texts made only of a to z

Even:  Int: % 2 == 0;    // the whole numbers that leave 0 when divided by 2
Short: Str: .len <= 80;  // the texts of at most 80 characters
```

**A test with its subject left out.** A bound (`> 0`) is a comparison whose left side is
left out. More generally, a pattern may start with an operator of arithmetic (`%`, `*`,
`/`, `+`, not `-`, which is a minus sign) or with a field read (`.len`), and end in a
comparison or an `is`: `% 2 == 0`, `* 2 + 1 > 10`, `.len <= 80`, `.first is Str`. It is the
set of values for which the test is `true` when the value is put at its start: `4` is in
`% 2 == 0` because `4 % 2 == 0` is `true`. `.x` on its own, with nothing after it, is still
a field name as a value ([Walking with for](../for/structs.md)).

The compiler reasons about some of these exactly, as it does about bounds: on exact
numbers, `% m == r` with `m` and `r` known, and comparisons with a known number; on texts,
`.len` compared with a known whole number. So `(Int: % 2 == 0): (Int: % 2 == 1)` is seen
to be empty, `Rational: % 1 == 0` is the same set as `Int`, and arms `% 2 == 0` and
`% 2 == 1 | % 2 == -1` cover an `Int32`. Any other test is worked out on a value that is
known, and on a value that arrives while the program runs, but asked about every value of a
set the compiler cannot tell ([What is not built](../limits/README.md)).

**Sets of numbers have one form.** However a set of exact numbers is written, the compiler
keeps it as the numbers it holds: `Int: >= 0: <= 255`, `Int: in 0..=255`, `Int: > -1:
< 256`, `Int: Within: { lo: 0, hi: 255 }` and `UInt8` are the same set, and `Int8 | Int16`
is `Int16`. That is what it writes when it shows a set. The prelude writes how two spans of
numbers and two classes of remainders combine, `Within` and `Congruent` with their own
`both` and `either`; the one form is the compiler's quick way to work out the same
([Either and both](../set-operations/either-and-both.md#sets-of-numbers)).

`0..=9` is the set of the whole numbers from 0 to 9, a range ([Data structures](../data/README.md)). `in` of a
set is the set, so `in 0..=9` is the same.

A regex is a set of texts, as a bound is a set of numbers. Like a bound, which reads the
`cmp` of what it is asked about ([Operators](../operators/README.md)), it asks only about something known to be a
text: on a value that might be something else, narrow it with a `match` first.

`Adult` is a name like any other. Nobody narrows it to one value, and that is all a type
is.

Parentheses only group: `(a + b) * c`. `.` binds most tightly, then `* / %`, then
`+ -`, then ranges, then the comparisons, then `not`, `and`, `or` and `??`, then `|`, then
`:`, the loosest: `Int: >= 0 | Str` is `Int: (>= 0 | Str)`, and a narrowed alternative takes
parentheses, `(Int: >= 0) | Str`. Operators of the same rank group from the left: `a - b - c`
is `(a - b) - c`, and a chain `a: b: c` narrows `a` by `b`, then by `c`. The prelude states
this as data, `operators` (`operators.binary["*"].rank` is 10, `operators.binary["+"].rank`
9): [How tightly each operator binds](../operators/README.md#how-tightly-each-operator-binds).

These words belong to the language and cannot be names: `match` `for` `in` `is` `and`
`or` `not` `export` `include` `extern` `id` `as` `fn` `any` `never` `if`
`then` `else` `where` `impl` `static` (`export` only to say what is written instead: what
Rust sees is a setting, `name.build.visible: true;`). Straight before a statement's `:` each
is a name all the same (`label: { for: "email" }`, read `label.for`: [Basic syntax](basic-syntax.md#names)),
and a field may be called `id` in every way: `{ id }`, `{ id: Str }` and `x.id` ([Identity](../structs/identity.md)). Inside braces with a field
`id`, the field is read through the value's name (`m: { id: "modal", … m.id … }`), since
`id` alone is the word.
