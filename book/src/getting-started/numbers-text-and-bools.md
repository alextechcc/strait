# Numbers, text and Bools

The values a [statement](basic-syntax.md) can name, and the sets that come with the language.

- A minus sign written straight before a number is part of it: `-128` is one number.
- A number written out is short for the prelude's `numeral` given the text written:
  `1.5` is `(numeral: { text: "1.5" }).value`. A word written straight after the digits is
  a suffix, which names a maker of values of another kind: with the units library, `5km`
  is a length ([Literals](../operators/literals.md)).
- A number written plainly is **exact**, decimals included: `1 / 3 * 3` is `1`, and
  `1609.344` is the exact fraction it looks like. Arithmetic on exact numbers never
  overflows or rounds.
- A **float** is a separate kind of number: a `Float32` or a `Float64`. A plain number is
  never a float, so a float set holds no plain numbers: `Float64: 1.5` leaves nothing.
  `x.float` is the `Float64` nearest to `x`, and `x.float32` the nearest `Float32`.
- When an exact number and a float meet in arithmetic, the exact number becomes a float
  of that kind first. A `Float32` and a `Float64` do not meet: turn one into the other.
  Comparing an exact number with a float compares the two exactly.
- `a / b` divides, and `a % b` is what is left of `a` after taking whole `b`s away, toward
  zero, as Rust's `%` does: `7 % 3` is `1`, `-7 % 2` is `-1`, and `3.5 % 1` is `0.5`. On
  exact numbers both need `b` to be known not to be 0. On floats they do what they do in Rust.
- Text is in double quotes.
- **A text with holes** is `f"…"`: `f"{n} of {total}"` is the text with the values of `n`
  and `total` written in their places. A hole holds any value of the language, `{c.kind}`
  or `{xs.len + 1}`, and after a `:` how it is written, as in Rust's `format!`:
  `f"{price:>8.2}"`. `{{` and `}}` are braces. `t"…"` has the same holes but keeps the text
  and the values apart, for the structs that want them so (`Html: t"<p>{name}</p>"`).
  Both are short for `format` ([The library](../library/README.md)).
- `true` and `false` are the two Bools. `and`, `or` and `not` combine them, and the
  comparisons `== != < <= > >=` produce them.

These sets come with the language. They are the leaves every other set is narrowed from,
and no statement can write them:

| Set | What is in it |
| --- | --- |
| `Rational` | the exact numbers |
| `Float32`, `Float64` | floats |
| `Str` | text |
| `Tag` | every tag: a value `tag` makes, equal only to itself ([Sameness and brands](../structs/sameness-and-brands.md)) |

Tags (`None: tag;`) and structs are the other kinds of value. Every other named set
is written in the [prelude](../library/prelude.md) as a [pattern](patterns.md):

| Set | Written as | Rust form |
| --- | --- | --- |
| `Int` | `Rational: % 1 == 0`: the whole numbers | |
| `Nat` | `Int: >= 0` | |
| `Int8` … `Int64` | `Int: >= -128: <= 127`, … | `i8` … `i64` |
| `UInt8` … `UInt64` | `Int: >= 0: <= 255`, … | `u8` … `u64` |
| `Numeric` | `Rational \| Float32 \| Float64`: any number | |
| `Bool` | `true \| false` | `bool` |

The Rust form is stated in the prelude the way any program states one, `export Int32 =
i32;` ([Choosing the Rust form](../rust/choosing-the-rust-form.md)). A program may define a
name of the same spelling, which hides the prelude's in that program only.
