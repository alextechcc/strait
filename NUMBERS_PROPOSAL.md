# Numbers: a proposal for the sets of numbers

A design proposal for the designer. Nothing in the compiler, prelude or book is changed by
it. It answers OPEN_QUESTIONS 53 ("when does an exact number become a float") and replaces
`Numeric`, and it lays out a wider family of exact numbers (algebraic numbers, quadratic
fields, Gaussian rationals, decimals and fixed point) and the honest ways to use π, e and
`sin`.

**The recommendation in five lines.**

1. **Every number set is a pattern over one leaf, `Number`, and no number set ever rounds.**
   `Rational`, `Int`, the sized integers, `Decimal`, `Dyadic`, and `Float64` and `Float32`
   *as the numbers an f64 or f32 can hold* are all written in the prelude, each a subset of
   the one above it.
2. **Rounding is never a property of a number; it belongs to a value with its own
   arithmetic.** Rust's `f64` becomes `F64`, a prelude struct that holds a member of
   `Float64` or one of the four IEEE values that are not numbers (`MinusZero`, `Infinity`,
   `MinusInfinity`, `NotANumber`), and whose `add`, `mul`, … are IEEE 754's, written in the
   prelude as "the exact answer, rounded to the nearest member of `Float64`".
3. **`Numeric` goes.** "Any number" is `Number`; "an exact number or a float" is
   `Number | F64`, which says exactly what each kind does.
4. **Later (stage 2), the leaf widens from the rationals to the algebraic numbers**, so
   `2.sqrt` is exact and `Rational`, the quadratic fields and the Gaussian rationals become
   patterns too. The computable reals (π, e, `sin`) are never a set: their `==` can run
   forever. They are asked for as an `F64` or as an `Interval` with guaranteed bounds.
5. **Rust is chosen from the narrowest set the compiler knows**, cheapest first, and each
   crate sits behind a `graph-std` feature that is only switched on when the generated code
   names it: a program of `Int32`s uses no number crate at all.

---

## Assumptions

Recorded because the task said not to stop and ask.

- "Floats are subsets of the Rational numbers" is read as being about the **sets**: the
  numbers an `f64` can hold are a subset of `Rational`. It does not mean the rounding of
  `f64` arithmetic is a property of those numbers (section 1.4 shows it cannot be).
- Rounding is IEEE 754 round to nearest, ties to even: the only rounding Rust's `f32` and
  `f64` arithmetic has. No other rounding of float arithmetic is offered.
- NaN payloads and signalling NaNs are not told apart: there is one `NotANumber`. The
  language offers no field that reads a float's bits, so the generated Rust may pass a
  payload through untouched without the two disagreeing.
- Rust does not fuse `a * b + c` into one fused multiply-add unless the program asks for it
  (`mul_add`), and every Rust target this project builds for computes `f64` without extra
  precision. Both are true today and are what makes "the generated `f64` code agrees with
  the prelude" possible.
- The prelude sketches below use the notation of `book-implementation-wip` (`:` to narrow,
  patterns that start with an operator or a field read, `{ tag }`, `match`). Where a
  pattern needs the value named twice, the sketch says so: that notation (`Self`,
  OPEN_QUESTIONS 72) is decided but not built.
- Crate versions are those on crates.io on 2026-11-27.

---

## 0. What is wrong today

Today there are three kinds of number, all leaves the compiler provides: `Rational` (exact),
`Float32` and `Float64` (Rust's floats, NaN and infinities included). `Numeric` is their
union. Three rules join them, and OPEN_QUESTIONS 53 shows they disagree:

```graph
g: { f: Float64, word: match f { 0 => "zero", _ => "other" } };
w: (g: { f: 0.0.float }).word;        // "other", although f == 0 is true
h: { i: Int64, f: Float64, s: i + f }; // i is rounded to a float, silently
k: 1.5.float32 + 1.5.float;            // refused, though nothing would be lost
```

`Numeric` is imprecise for the same reason: it is not a set of numbers (it holds NaN, which
is not one) and its arithmetic is a table of kinds (exact with `Float32` gives `Float32`,
`Float32` with `Float64` gives nothing), not something any of its members says. That table
is why `graph_std::Numeric` and the `events_filter` target have a `handle` that can fail
for ever after one `Float32` reading meets a `Float64` one.

---

## 1. The sets and how they nest

### 1.1 The one rule

> **A number set never rounds.** Arithmetic on numbers is exact. Where a program wants a
> rounded answer, it says so: by rounding explicitly (`(round: { of: x, to: Cents }).value`),
> or by using a value whose own operators round (`F64`).

Everything below follows from it. It is the rule the language already has for sized
integers (the sum of two `Int32`s is exact and may leave `Int32`); it is extended to floats.

### 1.2 The tower

A nesting tree, widest first. Each indented set is a subset of the set above it. It is a
lattice rather than a strict tree: `Int` is inside both `Decimal` and `Dyadic`, and `0.5`
is in both of those.

```text
Number                          every number the language has
│                               stage 1: the rationals; stage 2: the algebraic numbers
│                               (roots of polynomials with rational coefficients)
│                               == decidable in both stages
│
├── RealAlgebraic               the real ones                          (stage 2)
│   │                           == and < decidable
│   ├── Q(√2), Q(√3), …         a + b·√d for one square-free d > 1       (stage 2)
│   │                           written (QuadraticField: { d: 2 }).numbers
│   └── Rational                p / q
│       ├── Decimal             p / (2^a · 5^b): ends after finitely many decimal places
│       │   └── Cents           Rational: * 100 % 1 == 0     (any "k places" set)
│       ├── Dyadic              p / 2^a
│       │   ├── Float64         the numbers an f64 holds    (BinaryFloats 53, -1074, 971)
│       │   │   └── Float32     the numbers an f32 holds    (24, -149, 104)
│       │   │       ├── Float16                             (11, -24, 5)
│       │   │       └── BFloat16                            (8, -133, 120)
│       │   └── Q16_16          Rational: * 65536 % 1 == 0: >= -32768: < 32768
│       └── Int                 Rational: % 1 == 0
│           ├── Nat             Int: >= 0
│           ├── Int8 ⊂ Int16 ⊂ Int32 ⊂ Int64
│           └── UInt8 ⊂ UInt16 ⊂ UInt32 ⊂ UInt64
│                               (Int32 ⊂ Float64: every i32 is an f64 exactly; Int64 is not)
│
└── GaussianRational            a + b·i, a and b rational                (stage 2)
                                written (QuadraticField: { d: -1 }).numbers; not ordered

Beside the numbers: structs with arithmetic of their own, in no number set
    F64            a Float64, MinusZero, Infinity, MinusInfinity or NotANumber; IEEE arithmetic
    F32            the same over Float32
    C64            { re: F64, im: F64 }: complex floats
    Interval       { lo: Number, hi: Number }: exact bounds
    F64Interval    { lo: F64, hi: F64 }: bounds rounded outward

Not a set at all
    π, e, sin 1, …   asked for as an F64 (nearest) or an Interval (guaranteed bounds)
```

### 1.3 As written in the prelude (stage 1)

```graph
// The leaf. Provided: + - * / % with exact answers, == and cmp, floor.
// (Today's `Rational` leaf, renamed: in stage 1 every number is rational.)
Number;                                   // provided, as Str and Id are
Rational: Number;                         // stage 1: the same set (stage 2: a pattern, 1.6)

Int:   Rational: % 1 == 0;
Nat:   Int: >= 0;
Int8:  Int: >= -128: <= 127;
// … Int16 … UInt64 as today

// Numbers with a finite binary or decimal expansion. `binary` is a field of every number,
// written in the prelude: for p / 2^a, the odd whole `significand` and the `exponent` with
// x = significand * 2^exponent (0 is { significand: 0, exponent: 0 }); for any other number
// it has no value, so the pattern does not hold. `decimal` likewise over 2 and 5.
Dyadic:  Rational: .binary is { significand: Int, exponent: Int };
Decimal: Rational: .decimal is { digits: Int, places: Nat };

// A number with at most `places` decimal places: money, a temperature to the tenth.
Places: { places: Nat, numbers: Rational: * (power: { of: 10, n: places }).value % 1 == 0 };
Cents:  (Places: { places: 2 }).numbers;        // Rational: * 100 % 1 == 0
```

`binary` and `decimal` are written in the language (halve or double until odd, or continued
fractions for the denominator), so no new field is provided. Their cost is the evaluator's to
make cheap, as `CLAUDE.md` says.

### 1.4 Floats as subsets of the rationals

A binary float format is three whole numbers: how many binary `digits` the significand has,
and the `lowest` and `highest` exponent. Its numbers are `m * 2^e` with `m` whole,
`|m| < 2^digits`, `lowest <= e <= highest`. Written in the prelude:

```graph
/// The numbers m * 2^e with m whole, |m| < 2^digits and lowest <= e <= highest.
BinaryFloats: {
    digits: Nat, lowest: Int, highest: Int,
    top:    (power: { of: 2, n: digits + highest }).value,      // everything is below it
    numbers: 0 | (Dyadic: .binary is {
                      significand: > -(power: { of: 2, n: digits }).value
                                 : <  (power: { of: 2, n: digits }).value,
                      exponent:    >= lowest,
                  }: > -top: < top),
};
binary64: BinaryFloats: { digits: 53, lowest: -1074, highest: 971 };
binary32: BinaryFloats: { digits: 24, lowest: -149,  highest: 104 };
binary16: BinaryFloats: { digits: 11, lowest: -24,   highest: 5 };
bfloat16: BinaryFloats: { digits: 8,  lowest: -133,  highest: 120 };

Float64:  binary64.numbers;    // the numbers an f64 holds: 0.5, 3, 2^-1074, (2 - 2^-52) * 2^1023
Float32:  binary32.numbers;
Float16:  binary16.numbers;
BFloat16: bfloat16.numbers;
```

Checks: the largest member of `Float64` is `(2^53 - 1) * 2^971`, Rust's `f64::MAX`; the
smallest above 0 is `2^-1074`, the smallest subnormal; `binary16` tops out at 65504 and
`bfloat16` at `(2 - 2^-7) * 2^127`, as their standards say. The compiler can see that
`Float32` is inside `Float64` (fewer digits, a higher `lowest`, a lower top), and that
`Int32` is too.

What follows at once:

- `Float64: 1.5` is `1.5`. `Float64: 0.1` leaves nothing: one tenth is not a binary
  fraction, and the compiler says so where it is written.
- `0.5 is Float64` and `0.5 is Rational` are both true, and `0.5 == 0.5` is sameness. A
  float set is an ordinary set of numbers; it has no NaN, no infinities, no -0.
- `x: Float64` given from Rust is "a finite `f64`, used as an exact number": arithmetic on
  it is exact, `x + y` may leave `Float64`, and nothing is rounded.

### 1.5 Why arithmetic cannot round by the set

OPEN_QUESTIONS 53 (d) asked for this and stopped at the reason, which is worth stating
plainly. `a + b` finds its meaning from the values `a` and `b` (their `add` fields, or the
arm of a program-wide `add` that their sets fit, question 47). If `Float64` is only a set,
then `2^53` and `1` are members of `Float64` *and* of `Int`. So the value pair `[2^53, 1]`
must have one sum: either the exact `2^53 + 1` or the rounded `2^53`. The first makes every
float sum exact (slow, and not what Rust's `f64` does); the second rounds integer sums that
happen to be floats, silently. The kind of arithmetic must therefore be carried by
something other than the number. That something is `F64`.

### 1.6 `F64` and `F32`: where NaN, the infinities and -0 live

Rust's `f64` is not a set of numbers. It is 2^64 bit patterns: the members of `Float64`,
plus a second zero, two infinities and the NaNs, with arithmetic that rounds. The proposal
writes it as what it is, a prelude struct (a value with a tag, OPEN_QUESTIONS 92) whose
operators are IEEE 754's:

```graph
MinusZero: id;  Infinity: id;  MinusInfinity: id;     // NotANumber is already an id

/// A value of Rust's f64: a number of Float64, or one of the four IEEE values that are not numbers.
F64: { tag,
    holds: Float64 | MinusZero | Infinity | MinusInfinity | NotANumber,
    add: { left: _, right: _, value: match [left, right] {
        [a: F64, b: F64]    => (ieee_add: { a: a.holds, b: b.holds, in: binary64 }).value,
        [a: F64, n: Number] => a + n.f64,      // an exact number meets an F64 as its nearest F64
        [n: Number, b: F64] => n.f64 + b,
        [a: F64, b: F32]    => a + b.f64,      // exact: Float32 is inside Float64
        [a: F32, b: F64]    => a.f64 + b,
        _                   => never,
    } },
    // sub, mul, div, rem, neg, sqrt, eq, cmp, display, repr: the same shape
};
export F64 = f64;
f64: { ..Literal, suffix: "f64", value: number.f64 };   // 0.2f64, as Rust writes it
```

`ieee_add` is IEEE 754's table, written out: NaN with anything is NaN; `Infinity` with
`MinusInfinity` is NaN; an infinity with a number is that infinity; `MinusZero + MinusZero`
is `MinusZero`; otherwise the **exact** sum of the two numbers, put to its `nearest` member
of the format. `nearest` (prelude, written in the language) gives the member of `Float64`
closest to an exact number, ties to the one with an even significand; past the overflow
threshold it gives `Infinity` or `MinusInfinity`; a negative number that rounds to 0 gives
`MinusZero`. `x.f64`, a field of every number, is `F64: { holds: (nearest: { of: x, in:
binary64 }).value }`. `F32` is the same over `binary32`.

The options for where the four non-numbers live:

| Option | What | Consequence |
| --- | --- | --- |
| (a) inside the float set | `Float64` holds NaN, ±∞ and -0 (today) | `Float64` is not a subset of `Rational`: against the designer's starting point; `is 0` and `== 0` keep disagreeing |
| **(b) beside the numbers, in `F64`** | `holds: Float64 \| MinusZero \| Infinity \| MinusInfinity \| NotANumber` | `Float64` stays a set of numbers; `F64` is exactly Rust's `f64`; a program decides what NaN means with an ordinary `match` |
| (c) as failures | an overflow or `0/0` gives `never` or an error value | every float operation in the generated Rust needs a test after it; not what a Rust programmer writes; refuses values Rust hands in |

**Recommended: (b).** -0 is beside 0 and not a number because the rational 0 has no sign:
-0 differs from 0 only where IEEE reads the sign (`1 / -0` is `MinusInfinity`, `display` writes
`-0`), and `MinusZero == 0` is `true` under IEEE's `eq`.

Why a struct is not "a number type with a `value` field": the number sets stay patterns.
`F64` is not a set of numbers at all; it is a machine value with its own arithmetic, the way
Rust's `Wrapping<i32>` holds an `i32` and changes only what `+` means. The same shape would
later give wrapping or saturating integers (`wrap` and `saturate`, waiting on question 1).

### 1.7 Beyond the rationals: the algebraic numbers (stage 2)

**What they are.** A number is algebraic when it is a root of a polynomial with rational
coefficients: `√2` (of `x² - 2`), `i` (of `x² + 1`), the golden ratio, `∛5`. They are
closed under `+ - * /`, every one has one *minimal polynomial*, and both `==` and, for the
real ones, `<` can always be decided: two algebraic numbers are compared by their minimal
polynomials and an interval that holds only one root, narrowed until it settles. So they
fit the language's rule that `==` is decidable sameness.

**Why the leaf must be all of them, not "the quadratic numbers".** The leaf must be closed
under arithmetic. `√2` and `√3` are each in a quadratic field, but `√2 + √3` is a root of
`x⁴ - 10x² + 1` and in no quadratic field. So the leaf is either the rationals (stage 1),
one fixed `Q(√d)`, or all the algebraic numbers. Only the first and last make sense for a
library; the quadratic fields are **subsets** of the leaf, and the compiler uses them to
choose a cheap Rust form (section 4) when it can see that a program's values stay in one.

**As written in the prelude.** The leaf provides, beyond stage 1: `roots` (the roots of a
polynomial with algebraic coefficients, as a list in a fixed order: real roots from lowest,
then the others by real part and imaginary part), `polynomial` (a number's minimal
polynomial, rational coefficients, lowest power first) and `conjugate` (the complex
conjugate). These cannot be written in the language from `+` and `==`, which is the test for
providing a field. Everything else is written:

```graph
sqrt:   { of: Number, value: … };            // principal square root: the largest real root of
                                             // x² - of when of >= 0, else i times sqrt of -of
i:      (-1).sqrt;
degree: … ;                                  // number field: polynomial.len - 1
im:     … ;                                  // number field: (x - x.conjugate) / (2 * i)

Rational:         Number: .degree == 1;
RealAlgebraic:    Number: .im == 0;
QuadraticField:   { d: Int, numbers: Rational | (Number: .quadratic is { d }) };
GaussianRational: (QuadraticField: { d: -1 }).numbers;
golden:           (1 + 5.sqrt) / 2;          // exact; golden * golden == golden + 1 is true
```

`quadratic` is a number field: for a number of degree 2 with minimal polynomial
`x² + b x + c`, the square-free `d` and rationals `a`, `b'` with `x = a + b'√d`. Finding the
square-free part of the discriminant means factoring a whole number, which is written in the
language and is slow on large numbers; for a known `d` the test is only "is
`discriminant / d` the square of a rational", which is cheap.

**Cost.** Exact algebraic arithmetic is costly in the worst case: the sum of a number of
degree m and one of degree n can have degree m·n. A program pays only where it writes a
root; one that never writes `sqrt` or `roots` never leaves the rationals.

**Ordering.** `cmp` of two real algebraic numbers is `Less`, `Same` or `Greater`; of a
number that is not real with anything but itself, `Unordered`. `Number` stays a
`Comparable`, and `RealAlgebraic` and `Rational` are `TotalOrder`s (question 73's families).

### 1.8 π, e, `sin`: why the computable reals cannot be a set here

A computable real is one a program can approximate as closely as asked: π, e, `sin 1`,
`ln 2`. They seem the obvious top of the tower. They cannot be a set of this language,
because **`==` on them can run for ever**: to decide `x == y`, compare approximations to
more and more digits; if the two differ, some digit shows it, but if they are equal, no
finite number of digits ever proves it. This is not a gap in the libraries: Richardson's
theorem (1968) shows that whether an expression built from the rationals, π, `ln 2`,
`exp`, `sin` and `abs` is zero cannot be decided at all. The language's sets need a decidable
`==` (a value is a set of one, and `match` and `|` read sameness), so these numbers would
break every rule built on it.

The honest alternatives:

| Option | What a program writes | Consequence |
| --- | --- | --- |
| **(a) Ask for a float** | `pi.f64`, `(sin: { of: x }).f64` (x an F64): the nearest F64 | cheap; the Rust is a constant or one instruction sequence. Exactly defined only if "nearest" is meant: Rust's `f64::sin` is not correctly rounded and differs between platforms, so the generated code uses a correctly rounded library (`core-math`) |
| **(b) Ask for guaranteed bounds** | `pi.within(1 / 10^30)`, an `Interval` with rational ends whose width is at most that | exact, decidable, honest about what is known; the answer is a range, so `if x < pi` becomes "below the range, above it, or cannot tell yet" |
| (c) Exact symbolic constants with limited rules | `pi` is a value; `sin(pi) == 0` is known by rule; other `==` may answer "cannot tell" | the Android calculator's design (Boehm, "Towards an API for the real numbers", crate `realistic`). Pleasant, but `==` gains a third answer, against the language's sets |
| (d) A `Real` set with `==` that may not finish | `x: Real` | refused: a program could fail to build or to answer for ever |

**Recommended: (a) and (b), as a fixed list in the prelude**: the constants `pi`, `e`, and
`sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`, `atan2` over `F64` (correctly rounded) and over
exact numbers (answering `.f64` and `.within`). Each is offered only where "nearest" and
"within" always finish: π and e are irrational, so they are never exactly on a rounding
boundary; `sin` of a rational other than 0 is transcendental (Lindemann), so the same holds.
That is why the library offers a list and not "any real expression". (c) can be added later
for a calculator-like program as a struct of its own, not as numbers.

### 1.9 Complex numbers, intervals, decimals and fixed point

- **Gaussian rationals** (`a + b·i`, a and b rational) are numbers (stage 2), a subset of
  `Number`: `(1 + i) * (1 - i) == 2` is sameness.
- **Complex floats** are `C64: { re: F64, im: F64 }`, a struct beside the numbers, whose
  `mul` and `div` write out the plain formulas `num-complex` uses (`(ac - bd, ad + bc)`;
  division by `c² + d²`), so the two agree. `C32` likewise.
- **Intervals** are not numbers: they are what is known about one. `Interval: Checked: { lo: Number,
  hi: Number, valid_if: lo <= hi }`, with exact ends, has `add`, `mul`, … written in the prelude
  (the ends of a product are the least and greatest of the four products) and `contains`.
  This is set arithmetic, and a pleasing fit for a language of sets: the interval is the set
  `Number: >= lo: <= hi` carried as data. `F64Interval: { lo: F64, hi: F64 }` is the fast
  kind, its ends rounded outward (`lo` to the nearest F64 below the exact end, `hi` above):
  written in the prelude with `nearest` replaced by "below" and "above".
- **Decimals and money** are number sets: `Decimal` (any number with a finite decimal
  expansion) and `Places: { places: 2 }` (`Cents`). They are closed under `+` and `-`, so
  sums of money never round. A product leaves `Cents` (`price * 1.08` has four places), so
  the program rounds where it means to: `(round: { of: price * 1.08, to: Cents, ties: Even
  }).value`, written in the prelude. There is no decimal *float*: a decimal set never
  rounds by itself.
- **Binary fixed point** is the same with powers of two: `Q16_16: Rational: * 65536 % 1 == 0:
  >= -32768: < 32768`. Multiplying two leaves the set; `round` puts the result back.

### 1.10 What `Numeric` becomes

| Option | Consequence |
| --- | --- |
| Keep it, with an exact definition | it would have to say what NaN is and what `Float32` with `Float64` gives; it is a union of a set and machine values, not a set of numbers |
| Replace it by `Number` only | "any number" is precise; but programs that took "a number or a float" must say which arithmetic they want |
| **Remove it; "any number" is `Number`; "exact or float" is `Number \| F64`** | each part of the union says what its arithmetic is; nothing is a table of kinds |

**Recommended: remove it.** Its users (the filter, `Quantity`'s `amount`, `html.graph`'s
`number: Numeric` arms, the operator families) each become `Number` or `Number | F64`
(section 6).

---

## 2. Arithmetic and comparison

### 2.1 What `a + b` gives

| Sides | Answer | Rust |
| --- | --- | --- |
| two numbers (any number sets) | the exact sum, a `Number`; `/` by 0 has no value, as today | `i32` / `i64` / `Ratio` / `BigRational`, by what the compiler can bound (section 4) |
| two `F64`s | IEEE: the exact sum of the two numbers, put to the nearest member of `Float64` (with the table for the four non-numbers) | `a + b` on `f64` |
| two `F32`s | the same over `Float32` | `a + b` on `f32` |
| an `F64` and a number | the number becomes its nearest `F64` first (`n.f64`), then IEEE's `+`: two roundings, as Rust's `x * 0.2` | `x * 0.2` (the constant rounded when compiling), `x + i as f64` |
| an `F32` and an `F64` | the `F32` becomes an `F64` (exact: `Float32` is inside `Float64`), then `F64`'s `+` | `a as f64 + b` |
| an `F64` and a `C64` or `F64Interval` | the `F64` becomes the wider kind (`{ re: x, im: 0.f64 }`, `{ lo: x, hi: x }`) | as a Rust programmer writes it |

**The rounding is part of the meaning.** `F64`'s `add` *is* "exact, then nearest", written
in the prelude. IEEE 754 defines `+ - * /` and `sqrt` of `f64` exactly that way
(correctly rounded), and Rust's `%` (truncating, as the prelude's) is always exact, which is why the generated Rust may use `f64`'s
own operators: `CLAUDE.md`'s "the idiomatic Rust equivalent where it does exactly what the
written definition says", with a test that runs both on the edge cases (ties, overflow,
subnormals, the four non-numbers) and on random bit patterns. Operations IEEE does not
require to be correctly rounded (`sin`, `exp`) are defined as correctly rounded, and their
Rust is `core-math`, not `std`.

**The two roundings of a mixed operation** (an exact `k` first put to `k.f64`, then IEEE's
`*`) are chosen because they are what Rust does and what every Rust programmer writes. The
alternative, "the exact product rounded once" (`round(x · 1/5)`), is more accurate but has
no single-instruction Rust form for most `k`.

**An exact number that arrives** (`i: Int64` meeting an `F64`) is rounded by the same arm.
OPEN_QUESTIONS 53 (b) wanted only *known* numbers to convert. That would make a rule depend
on what the compiler knows, which the language avoids; and with `F64` as a struct, the
conversion is a visible arm of the prelude, not a hidden rule. A program that wants it
refused narrows the number first (`i: Int64: >= -2^53: <= 2^53` holds only numbers an f64
holds exactly, and the compiler can say so).

### 2.2 `==`, order and NaN

| Sides | `==` | `cmp` |
| --- | --- | --- |
| two numbers | sameness (always decidable) | `Less`, `Same`, `Greater`; `Unordered` only for non-real algebraic numbers |
| two `F64`s | IEEE: equal numbers, `MinusZero == 0`, `NotANumber` equal to nothing, itself included | IEEE `partial_cmp`: `Unordered` with `NotANumber`; the infinities at the ends |
| an `F64` and a number | **exact**: the F64's number against the number, nothing rounded | exact |

**Comparisons are exact; arithmetic rounds.** A comparison's answer is a Bool, so nothing
needs rounding: it is the exact answer. An arithmetic answer must be an `F64`, so it is
rounded. This is Julia's, Python's and Scheme's rule, and the book's rule 2 today. It means
`0.1.f64 == 0.1` is `false` (the F64 holds 3602879701896397 / 2^55, not one tenth), and the
compiler can say so where it is written: one tenth is not in `Float64`, so the comparison is
always false. `x < 0.1` costs nothing at run time: it is `x < 0.1_f64` in Rust, because no
float lies between one tenth and the float nearest it.

Since `F64` is a struct and not a number, `match f { 0 => … }` never fits an `F64`, and the
compiler refuses the arm as it refuses any arm that cannot fit (E-PATTERN-NEVER), saying to
match `f.holds` (`match f.holds { 0 => …, NotANumber => …, x: Float64 => … }`). So `==` and
`is` no longer disagree silently: `is` is about sets of values, `==` is the operator, and
the compiler points at the difference.

### 2.3 Display

A number's `display` is unchanged (the language's own; question 30 stays open for
fractions). An `F64`'s `display` is the shortest decimal that rounds back to it, Rust's
`{}`: `0.1`, `28.000000000000004`, `-0`, `inf`, `-inf`, `NaN`. Written in the prelude
(try 1 to 17 significant digits, keep the first whose `nearest` is the value), checked
against `format!("{}")`. Its `repr` is `0.1f64`.

---

## 3. What users write

Short, before and after.

**A sensor reading** (an `f64` from Rust):

```graph
// before
Reading: { id, value: Numeric };
count: Float64,                           // the sensor case study
Init => { pressure: 50.float, smooth: 50.float, rate: 0.float },

// after
Reading: { id, value: F64 };              // Rust's f64, NaN and all; the program decides
count: F64,
Init => { pressure: 50f64, smooth: 50f64, rate: 0f64 },
```

A reading the program wants refused at the door when it is not a number writes
`value: F64: { holds: Float64 | MinusZero }`; one it wants handled writes `match r.value.holds {
NotANumber => …, x => … }`. A temperature with a floor: `Celsius: F64: { holds: (Float64: >= -273.15) | MinusZero }`.

**Money**:

```graph
// before
price: Rational,                          // or an Int of cents, by hand

// after
Cents: (Places: { places: 2 }).numbers;   // Rational: * 100 % 1 == 0
price: Cents: >= 0: <= 1_000_000;
total: price * 3;                         // still Cents: exact, nothing rounds
taxed: (round: { of: price * 1.08, to: Cents, ties: Even }).value;
```

**A ratio** (unchanged): `share: cents / people` is an exact number, a `Ratio<i64>` in Rust
when the compiler can bound it.

**A count** (unchanged): `count: Nat`, `count: UInt32`.

**A filter's smoothing factor**:

```graph
// before
ExpFilter: Machine: {
    on: [Reading], smoothing: Numeric, initial: Numeric,
    { value: Numeric }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};

// after: floats in, floats kept
ExpFilter: Machine: {
    on: [Reading], smoothing: Rational: >= 0: <= 1, initial: F64,
    { value: F64 }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20f64 };
```

The smoothing factor is exact (it is a parameter, written `0.2`); `1 - smoothing` is the
exact 4/5; each meets an `F64` as its nearest `F64`. A filter meant for exact readings and
float readings alike writes `Reading: { id, value: Number | F64 }` and `{ value: Number | F64 }`:
an exact reading keeps the state exact until the first float reading, after which it is an
`F64`; nothing is ever refused.

**A side of a square and its diagonal** (stage 2):

```graph
side:     Rational;
diagonal: side * 2.sqrt;                  // exact, in Q(√2)
fits:     diagonal < 10;                  // decided exactly
shown:    diagonal.f64.display;           // "14.142135623730951" for side 10
```

---

## 4. Rust

### 4.1 How the generator chooses

The compiler already works out, for every value, the narrowest set it is known to be in.
The Rust form is read from that set by one table, tried from the cheapest row down; the
first row that holds is used. No row depends on how a set is named.

| The set the value is known to be in | Rust form | Crate (graph-std feature) |
| --- | --- | --- |
| one known value | a `const` | none |
| inside a range of whole numbers | the narrowest of `i8` … `u64` (or `i128`) that holds it | none |
| `Places` (k decimal places) with a range | an integer of the value × 10^k, the narrowest that holds it (`i64` cents) | none |
| inside a `Float64` or `Float32` and **only stored, compared or converted** | `f64` / `f32` (exact: every member is one) | none |
| a rational whose numerator and denominator are bounded | `Ratio<i32>` / `Ratio<i64>` / `Ratio<i128>` (as today) | `num-rational` 0.4.2 (`rational`, no alloc) |
| a decimal with at most 28 significant digits and scale | `rust_decimal::Decimal` | `rust_decimal` 1.43.0 (`decimal`) |
| any whole number / any rational | `BigInt` / `BigRational` | `num-bigint` 0.4 (0.5.1 is out), `num-rational` (`alloc`) |
| `Q(√d)` for one known `d` | `graph_std::Quadratic<D, Ratio<…> or BigRational>`: `{ a, b }`, `a + b√D` | none: written in graph-std (no maintained crate exists) |
| Gaussian rationals | `num_complex::Complex<Ratio<…>>` or `Complex<BigRational>` | `num-complex` 0.4.6 (`complex`) |
| any other algebraic number | `graph_std::Algebraic` | `algebraic`, backed by `flint-sys` (see 4.3) |
| `F64`, `F32` | `f64`, `f32`; an exported `F64: { holds: … }` narrower than all of `f64` is a newtype with a `new` that tests it (today's rule) | none |
| `C64`, `C32` | `num_complex::Complex<f64>` / `<f32>` | `num-complex` (`complex`) |
| `Interval` | `(lo, hi)` of the ends' own forms | none |
| `F64Interval` | `graph_std::F64Interval`: outward rounding computed exactly with the error-free sum and `mul_add` (so it matches the prelude's "below" and "above" ends), `next_up` / `next_down` (stable since Rust 1.86) | none; `inari` 2.0.0 optional |
| `sin`, `exp`, … of an `F64` | `core_math::sin`, … (correctly rounded) | `core-math` 1.4.0 (`math`) |
| `Number \| F64`, and any union of different Rust forms | an `enum` of one variant per form (today's rule), e.g. `{ Number(BigRational), F64(f64) }` | as its variants |

"Only stored, compared or converted" matters: a `Float64` value used in exact arithmetic is
exact, so its sums need a `Ratio` or a `BigRational`, chosen by the rows below it. A program
that wants `f64` arithmetic writes `F64`.

### 4.2 Pay for what you use

- Every crate above sits behind a `graph-std` cargo feature. `cargo graph` switches on only
  the features the generated code names. A program of `Int32`s, `Str`s and `F64`s depends on
  no number crate. (Today `num-rational` and `num-traits` are not optional in
  `graph-std/Cargo.toml`; migration makes them so.)
- The cost is the narrowest set's, not the widest the program *could* reach. A filter over
  `F64` is `f64` arithmetic; the same filter over `Number | F64` pays for `BigRational` only
  in the exact variant.
- Nothing about stage 2 reaches a program that never writes `sqrt`, `roots`, `i` or a
  quadratic set: its numbers are all known to be rational, and the table never gets past
  the rational rows.

### 4.3 Crates, checked on crates.io on 2026-11-27

| Crate | Version | Licence | What it gives | Assessment |
| --- | --- | --- | --- | --- |
| `num-rational` | 0.4.2 | MIT/Apache-2.0 | `Ratio<T>`, `BigRational` | in use; mature |
| `num-bigint` | 0.4.x in use, 0.5.1 out | MIT/Apache-2.0 | `BigInt` | mature |
| `num-complex` | 0.4.6 | MIT/Apache-2.0 | `Complex<T>` | mature; plain `*` and `/` formulas (`fdiv` is the careful one) |
| `rust_decimal` | 1.43.0 | MIT | 96-bit decimal, 28 digits, `Copy` | mature; for bounded decimals only, since it rounds past 28 digits |
| `bigdecimal` | 0.4.11 | MIT/Apache-2.0 | unbounded decimal | mature; `BigRational` usually serves |
| `fixed` | 1.31.0 | MIT/Apache-2.0 | `I16F16`, … | mature; needs Rust 1.93; an `export Q16_16 = fixed::types::I16F16;` choice, not a default |
| `core-math` | 1.4.0 | MIT | correctly rounded `f32`/`f64` functions (CORE-MATH) | the one that makes `sin` agree everywhere |
| `inari` | 2.0.0 (2024-08) | MIT | IEEE 1788 intervals | needs x86-64 Haswell+ with `target-cpu` set, or AArch64; default feature pulls GMP/MPFR. Optional only |
| `flint-sys` | 0.9.0 (2026-04) | MIT/Apache-2.0 bindings; FLINT itself LGPL-3.0, C | FLINT 3: `qqbar` (algebraic numbers), `nf` (number fields), `arb`/`acb` (balls), `ca` (Calcium exact reals) | the mature implementation of algebraic numbers; a C library, LGPL, hard to build for wasm |
| `neco-algnum` | 0.1.2 (2026-10) | MIT | pure-Rust real algebraic numbers with certified root isolation | young, few users; worth a spike |
| `algebraics` | 0.3.0 (2022-03) | LGPL-2.1+ | pure-Rust algebraic numbers | not maintained |
| `realistic` | 0.8.2 (2026-08) | Apache-2.0 | Boehm's reals (option 1.8 c) | only if (c) is chosen |
| `malachite-q`, `dashu-ratio`, `rug` | 0.15.0, 0.6.1, 1.30.0 | LGPL-3.0, MIT/Apache, LGPL-3.0+ | faster rationals (`rug`: GMP) | alternatives to `BigRational` if it is ever the bottleneck |
| `half` | 2.7.1 | MIT/Apache-2.0 | `f16`, `bf16` | for `F16`/`BF16`, if wanted |

For stage 2 the compiler itself (the evaluator, whose leaf `Number` becomes algebraic)
needs an implementation too. The proposal is a spike comparing `neco-algnum` with
`flint-sys` (and a small own implementation of resultants and root isolation) before
committing, because the web REPL must build for wasm.

### 4.4 What happens to `graph_std::Numeric`

It is removed, and so is codegen targets README rule 20. Its job splits:

- A program that writes `F64` gets `f64`, and its `handle` cannot fail: there is no pair
  of kinds left that has no sum (`F32` meeting `F64` widens). The `events_filter` and
  `events_alarm` targets become plain `f64` (their `Refusal` constant goes).
- A program that writes `Number | F64` gets its own `enum` by the existing rule for unions
  of different Rust forms, with `Number`'s variant the form its exact values need.
- `exact.rs`'s `cmp_int_float` stays: it is the exact comparison of 2.2.

### 4.5 The evaluator

`CLAUDE.md` says the evaluator may not answer a library field natively, even with the same
answer. Under this proposal every `F64` operation in the REPL runs the prelude's `ieee_add`
and `nearest`: exact dyadic arithmetic and a few dozen steps per operation. That is much
slower than today's native `f64`. The rule says to make the evaluator's cost low (a fast
representation for dyadic numbers: a big significand and a binary exponent; `nearest` on it
is a shift), not to change the definition. **For the designer:** if that is not enough for
float-heavy notebooks, whether the tested equivalence that lets generated Rust use `f64`
may also let the evaluator use it. The proposal does not assume so.

---

## 5. What other languages do

- **Scheme (R7RS)**: the tower number ⊃ complex ⊃ real ⊃ rational ⊃ integer, with
  exactness as a separate flag on each value. Exact with inexact gives inexact; comparisons are exact in most implementations
  (`(= 1/10 0.1)` is `#f`), and `eqv?` also tells the kinds apart (`(eqv? 1 1.0)` is `#f`). Close to this proposal, with "inexact" as
  a flag where this proposal makes `F64` a separate value.
- **Julia**: `Number > Real > {Integer, Rational, AbstractFloat}`, `Complex{T}`. Mixing is by
  promotion rules written in Julia's own library (`promote_rule(Rational, Float64) =
  Float64`), not built into the compiler, the spirit of "no magic". `1//10 == 0.1` is
  `false`: comparisons across kinds are exact, arithmetic converts.
- **Haskell**: classes `Num ⊃ Fractional ⊃ Floating`, `Real`, `Integral`; `Rational` is
  `Ratio Integer`. A written number is `fromInteger` or `fromRational` of an exact value,
  turned into the type its place needs (this language's "a literal is narrowing `numeral`").
  A value never changes kind without `fromIntegral` or `realToFrac`.
- **Raku**: `0.1` is a `Rat` (exact), so `0.1 + 0.2 == 0.3` is `True`. But a `Rat` whose
  denominator outgrows 64 bits silently becomes a float (`Num`): the cautionary tale for a
  set that rounds by itself. `FatRat` never does.
- **Python**: `int` (unbounded), `float`, `fractions.Fraction`, `decimal.Decimal`; the
  abstract tower `numbers.Number > Complex > Real > Rational > Integral` that `float`
  claims to be in. `Fraction(1, 10) == 0.1` is `False`; `Fraction + float` is a `float`.
- **CUE**: `number ⊃ int`, with values as arbitrary-precision decimals and constraints as
  sets (`>= 0 & < 10`), the closest to this language's patterns. Its floats are decimal,
  not binary, so it never meets IEEE's rounding at all.
- **Rust**: no implicit conversion ever; `Wrapping<i32>` and `Saturating<i32>` keep the
  numbers of `i32` and change only what `+` means: the model for `F64` here.
- **Mathematica, FLINT/Calcium**: exact numbers include algebraic ones (`Root[…]`, `qqbar`);
  π stays exact as a symbol until an approximation is asked for (`N[Pi, 30]`), and Calcium
  answers "unknown" to equalities it cannot decide: option 1.8 (c).

---

## 6. Options, the recommendation, and the migration

### 6.1 Options

| | Floats | Arithmetic | Consequence |
| --- | --- | --- | --- |
| A | separate leaf kinds (today) | three rules joining them | the disagreements of question 53 stay; `Numeric` stays imprecise; against "floats are subsets of the rationals" |
| B | subsets of `Rational`, nothing else | rounding chosen by the set | impossible: `2^53 + 1` (1.5) |
| C | subsets of `Rational`, nothing else | always exact; rounding only by writing `.f64` after every step | precise and small, but a filter must round each step by hand to get `f64` speed, and code that forgets is silently `BigRational` |
| **D** | **subsets of `Rational`, and `F64`/`F32` as prelude structs beside the numbers** | **numbers exact; `F64`'s operators IEEE's, written as exact then nearest; an exact number meeting an `F64` becomes its nearest `F64`; comparisons exact** | **`Float64` is a set of numbers as the designer says; `F64` is exactly Rust's `f64`; NaN, ±∞ and -0 are named values a `match` can handle; `Numeric` goes; the compiler's leaves shrink to `Number`, `Str`, `Id`** |
| E | as D, and the leaf widened to the algebraic numbers | as D | exact `sqrt` and roots, quadratic fields and Gaussian rationals as patterns; costs an algebraic-number implementation in the compiler |

### 6.2 Recommendation

**D now; E as stage 2** when a program needs exact roots, starting with the cheap Rust forms
(`Quadratic<D>`, `Complex<Ratio>`) and a spike on the general implementation. **The
computable reals stay out of the sets**; π, e and the usual operations (`sqrt`, `exp`, `sin`, …) are offered as a fixed
list that answers `.f64` (correctly rounded, `core-math`) and `.within` (an `Interval` with
guaranteed rational bounds). Decimals, money and fixed point are number sets that never
round, with `round` written in the prelude for where the program means it. Complex floats
and float intervals are structs beside `F64`.

Why D over C: both keep every number set exact and are equally precise. D puts the rounding
of IEEE arithmetic in one written place (`F64`'s operators) instead of after every step of
every program, and its Rust is exactly what a Rust programmer writes. Why not B: it cannot
be built. Why not A: it is the disagreement being removed.

### 6.3 Migration

**Prelude** (`crates/graph-compiler/src/book/prelude.graph`):

- The leaf `Rational` is renamed `Number`; `Rational: Number;` (stage 2: `Number: .degree == 1`).
- `Float32` and `Float64` stop being leaves: `BinaryFloats`, `binary64`, `binary32` (and,
  if wanted, `binary16`, `bfloat16`), `Float64: binary64.numbers;`, `Float32: …`.
- New: `Dyadic`, `Decimal`, `Places`, the number fields `binary` and `decimal`, `power`,
  `nearest`, `round`, `ieee_add` and its siblings, `F64`, `F32`, the ids `MinusZero`,
  `Infinity`, `MinusInfinity` (`NotANumber` is reused), the literal makers `f64` and `f32`,
  `C64`, `Interval`, `F64Interval`, `pi`, `e` and the operations of 1.8.
- `Numeric` removed. `number_operators`' arms read `[x: Number, y: Number]`. The families:
  `Addable: Number | { add: Operator }` and the others (an `F64` is in them through its
  fields); `Equatable: Number | Str | Bool | Id | List | { eq: Operator }`.
- The number fields `float` and `float32` become `f64` and `f32`; a text's `float` becomes
  `f64` (and `number` for the exact reading).
- `export Float32 = f32; export Float64 = f64;` become `export F32 = f32; export F64 = f64;`
  (`Float64`, the set, keeps `f64` as its form for stored values, with a door test for
  finiteness).

**Compiler and runtime**: `Value::F64`/`F32` and `Desc::F64`/`F32` go (floats are structs);
the evaluator gets a fast dyadic representation (4.5); codegen's Rust-form table gains the
rows of 4.1; `graph-std` loses `Numeric`, makes `num-rational` optional and gains
`Quadratic` and `F64Interval` when needed; `cargo graph` switches features on by use.

**Book** (`book/src/`): `getting-started/numbers-text-and-bools.md` (rewritten: the tower,
the one rule, `F64`), `operators/families.md` (floats section: `0.f64`, `1.f64`),
`operators/literals.md` (`0.2f64`), `state/machines.md` and `state/in-rust.md` (the filter,
the failing `handle`), `sensor/one-channel.md`, `the-monitor.md`, `what-is-kept-small.md`,
`what-it-compiles-to.md`, `the-hardware.md`, `units/quantities.md` (`amount: Number | F64`),
`units/operators.md` and `units/at-run-time.md`, `compile-and-run-time/README.md`,
`sets-cost-nothing.md` (`Celsius`), `what-is-looked-at-is-what-is-known.md`,
`rust/what-the-compiler-makes.md` (the table), `rust/structs-rust-runs.md`,
`set-operations/copying.md` (`number_kinds`), `data/taking-apart.md` and `match/README.md`
(the `Numeric` error message), `data/again-and-again.md`, `data/reading-a-field-by-its-name.md`,
`library/what-a-value-already-has.md` (`float` → `f64`), `library/templates.md`,
`page/html-as-values.md`, `structs/sameness-and-brands.md`, `structs/types-and-interfaces.md`,
`match/arms-over-structs.md`, `left/README.md`, `left/running-is-giving-more.md`, and
`limits/*` (what is built).

**Library and examples**: `crates/graph-html/html.graph` (three `number: Numeric` arms
become `number: Number` and `f: F64`), `crates/graph/examples/units/units.graph`,
`examples/` (26 lines with `Float64` or `.float`), `DESIGN_EVENTS.md`'s filter.

**Tests and targets**: `crates/graph-codegen/tests/targets/events_filter.rs`,
`events_alarm.rs` and the targets README (rule 20); `crates/graph-compiler/tests/events.rs`,
`tests/sections/s02_syntax.rs`, `s03_name_patterns.rs`, `s04_fields_by_name.rs`,
`s09_operators.rs`, `s10_library.rs`, `src/book/library_tests.rs`, `eval.rs`, `docs.rs`,
`outline.rs`; `crates/graph/tests/events_rust.rs` and the 141 lines of `crates/graph/tests`
that name floats; `crates/cargo-graph/tests/error_corpus.rs` and `targets_compare.rs`;
`crates/graph-web/tests/docs.rs`. New: the agreement test of `F64`'s written operators with
Rust's `f64` (edge cases and random bit patterns), and of `display` with `format!("{}")`.

**OPEN_QUESTIONS**: 53 is answered by this (remove it once decided); 17's "may a `Float32`
be compared with a `Float64`" (yes, exactly) and 24's `format` precision of an exact number
(write the exact decimal, rounded half to even) follow; 30 (display of fractions) stays.
