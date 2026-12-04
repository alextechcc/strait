# Numbers, text and Bools

The values a [statement](basic-syntax.md) can name, and the sets that come with the language.

- A minus sign written straight before a number is part of it: `-128` is one number.
- A number written out is short for the prelude's maker `numeral` given the text written,
  its `value` read: `1.5` is the number the text `"1.5"` writes, `number_written["1.5"]`.
  A word written straight after the digits is
  a suffix, which names a maker of values of another kind: with the units library, `5km`
  is a length ([Literals](../operators/literals.md)).
- A number written plainly is **exact**, decimals included: `1 / 3 * 3` is `1`, and
  `1609.344` is the exact fraction it looks like. Arithmetic on numbers never overflows or
  rounds: **no set of numbers ever rounds**. A sum may leave the set its sides are in (two
  `Int32`s may add up to more than an `Int32` holds), and nothing is lost.
- Rust's floats are not numbers but values of their own: an **`F64`** (Rust's `f64`) or an
  **`F32`**. `2.5f64` is one, and so is `x.f64`, the `F64` nearest the number `x`. An `F64`
  `holds` a number, or one of four values that are not numbers: `MinusZero`, `Infinity`,
  `MinusInfinity` and `NotANumber`. Its arithmetic is IEEE 754's: the exact answer, put to
  the nearest number an `f64` holds, ties to the even one. So `0.1f64 + 0.2f64` is
  `0.30000000000000004f64`, while `0.1 + 0.2` is `0.3`. (`-0f64` is the literal `-0`, which
  is the number 0; the `F64` that holds `MinusZero` is `-(0f64)`.)
- An exact number beside an `F64` becomes its nearest `F64` first (`x * 0.2`, as in Rust),
  and an `F32` beside an `F64` becomes an `F64`, which loses nothing. **Comparisons are
  exact**: `0.1f64 == 0.1` is `false` (the `F64` holds the binary fraction nearest one tenth),
  and `NotANumber` equals nothing, itself included.
- `a / b` divides, and `a % b` is what is left of `a` after taking whole `b`s away, toward
  zero, as Rust's `%` does: `7 % 3` is `1`, `-7 % 2` is `-1`, and `3.5 % 1` is `0.5`. On
  numbers both need `b` to be known not to be 0. On floats they do what they do in Rust:
  `1f64 / 0f64` holds `Infinity`.
- Text is in double quotes.
- **A text with holes** is `f"…"`: `f"{n} of {total}"` is the text with the values of `n`
  and `total` written in their places. A hole holds any value of the language, `{c.kind}`
  or `{xs.len + 1}`, and after a `:` how it is written, as in Rust's `format!`:
  `f"{price:>8.2}"`. `{{` and `}}` are braces. It is the library's `Template`: a `Str`, the
  text it writes, that also keeps the text and the values apart for the structs that want
  them so (`Html: f"<p>{name}</p>"` escapes `name`)
  ([Texts with holes](../library/texts-with-holes.md)).
- `true` and `false` are the two Bools. `and`, `or` and `not` combine them, and the
  comparisons `== != < <= > >=` produce them.

These sets come with the language. They are the leaves every other set is narrowed from,
and no statement can write them:

| Set | What is in it |
| --- | --- |
| `Number` | every number: exact, p / q |
| `Str` | text |
| `Id` | every id: a value `id` makes, unique to where it is written ([Identity](../structs/identity.md)) |

Ids (`None: id;`) and structs are the other kinds of value. Every other named set
is written in the [prelude](../library/prelude.md) as a [pattern](patterns.md):

| Set | Written as | Rust form |
| --- | --- | --- |
| `Rational` | `Number`: every number is rational | `Ratio`, `BigRational` |
| `Int` | `Rational: % 1 == 0`: the whole numbers | |
| `Nat` | `Int: >= 0` | |
| `Int8` … `Int64` | `Int: Within: { lo: -128, hi: 127 }`, … | `i8` … `i64` |
| `UInt8` … `UInt64` | `Int: Within: { lo: 0, hi: 255 }`, … | `u8` … `u64` |
| `Dyadic` | `Rational: .binary is { significand: Int, exponent: Int }`: p / 2^a | |
| `Decimal` | `Rational: .decimal is { digits: Int, places: Nat }`: p / (2^a · 5^b) | |
| `Cents` | `Rational: * 100 % 1 == 0`: at most two decimal places | |
| `Float64`, `Float32` | the numbers an `f64` (an `f32`) holds: `Dyadic` with at most 53 (24) binary digits, within range | |
| `Bool` | `true \| false` | `bool` |

They nest: `Float32` is inside `Float64`, which is inside `Dyadic`, which is inside
`Rational`; `Int32` is inside `Float64` too (every `i32` is an `f64` exactly).

```graph
a: 1.5 is Float64;  // true: 1.5 is 3 / 2
b: 0.1 is Float64;  // false: one tenth is no binary fraction
c: 0.1 is Decimal;  // true
d: 0.375.binary;    // { exponent: -3, significand: 3 }
```

Beside the numbers are Rust's floats, structs of the prelude with arithmetic of their own:

| Struct | What it holds | Rust form |
| --- | --- | --- |
| `F64` | a number of `Float64`, `MinusZero`, `Infinity`, `MinusInfinity` or `NotANumber` | `f64` |
| `F32` | the same over `Float32` | `f32` |

```graph
sum:   0.1f64 + 0.2f64;      // 0.30000000000000004f64
same:  0.1f64 == 0.1;        // false: comparisons are exact
inf:   (1f64 / 0f64).holds;  // Infinity
mixed: 1.5f32 + 1.5f64;      // 3f64: an F32 beside an F64 is an F64
shown: 0.1f64.display;       // "0.1", as Rust's `{}`
```

An `F64` is not a number, so a `match` on one reads what it holds:
`match f.holds { NotANumber => …, Infinity => …, x => … }`. A program that wants any
number or an `f64` writes `Number | F64`; one that rounds an exact number where it means to
writes `round[{ number: price * 1.08, to: Places: { places: 2 }, ties: TiesToEven
}]`.

The Rust form is stated in the prelude the way any program states one, as a setting of the
set, `Int32.build.rust: "i32";` and `F64.build.rust: "f64";` ([Choosing the Rust
form](../rust/choosing-the-rust-form.md)).
A program may define a name of the same spelling, which hides the prelude's in that
program only.
