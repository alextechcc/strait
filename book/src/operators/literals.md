# Literals

Operators, texts with holes and numbers written out are all the same: a short way to read
a definition with some data. Nothing in this page adds a way of using values. It says what
each piece of notation is short for.

| Written | Short for |
| --- | --- |
| `a * b` | `operators.mul[{ left: a, right: b }]` |
| `-x` | `operators.neg[{ right: x }]` |
| `f"{n} of {total}"` | `Template: { template: "{} of {}", values: [n, total] }`, a `Str` |
| `1.5` | the maker `numeral` given `text: "1.5"`, its `value` read: `number_written["1.5"]` |
| `5km` | the maker `km` given `text: "5"`, its `value` read, `km` being the maker whose `suffix` is `"km"` |

The data is what was written, as plain values: the two sides of an operator, the text and
the values of the holes, the digits of a number. The definition it reads is written in
the language, in the [prelude](../library/prelude.md) or in a program, so what a piece of
notation means can always be read.

## A number written out

`1.5` is the library's maker `numeral` given the text `"1.5"`, its `value` read. That value
is the number the text writes, the prelude's rule `number_written`, read at the text: it reads
the digits one at a time, a `.` starts the fraction, a `_` between digits is skipped, and a
minus sign written straight before the digits is part of the text (`-128` is
`number_written["-128"]`). Narrowing a maker with the text and reading its `value` is the
language's own sugar, a protocol between it and a maker: a program never writes it.

```graph
a:    1_609.344;
b:    number_written["1_609.344"];  // the same exact number
same: a == b;                       // true
```

A number written out always means the library's `numeral`, the library's own numbers
included: it is looked for in the library's scope, so a program that names something
`numeral` does not change what `1.5` is. Since `numeral` is used for every number written
out, it writes no number itself; it counts the lengths of texts (`"0123456789".len` is
ten).

The text of a literal is known when compiling, so its value is known too and is worked out
once for each text: in the Rust the compiler makes, a number written out is the constant it
always was ([What the compiler makes](../rust/what-the-compiler-makes.md)).

## A literal with a suffix

A word written straight after the digits is a **suffix**: `5km`, `2.5h`, `-40degC`. The
number is short for the **literal maker** whose `suffix` is that word, given the digits
written before it as `text`. A maker is any definition at the top of a file whose braces
write `suffix: "…"`. The prelude's `Literal` is the shape to copy: it works out `number`,
the exact number the digits spell:

```graph
Literal: { suffix: Str, text: Str, number: number_written[text], value: _ };
```

So a maker copies it ([Copying](../set-operations/copying.md)) and says its suffix and
what its value is, reading `number` as a field of its own:

```graph
percent: { ..Literal, suffix: "pct", value: number / 100 };
rate:    12pct;  // 3 / 25
```

`12pct` is the value of `percent` given `text: "12"`. The maker's name says nothing about which
suffix it has: only the field does. `suffix` is a name of notation, as `add` is
([What a value already has](../library/what-a-value-already-has.md)): a field of that
name is behaviour, not data.

The prelude's own makers are `f64` and `f32`, so that Rust's floats are written as Rust
writes them: `0.2f64` is the value of `f64` given `text: "0.2"`, the `F64` nearest one fifth
([Numbers, text and Bools](../getting-started/numbers-text-and-bools.md)):

```graph
f64:  { ..Literal, suffix: "f64", value: number.f64 };  // as the prelude writes it
step: 0.2f64;  // 0.2f64: it holds 3602879701896397 / 2^54
```

The units library ([Case study: units](../units/README.md)) gives its quantities makers, so
that a length is written as it is said:

```graph
include "units.graph";

trip:  5km + 300m;  // 5.3 km
time:  2h;
speed: trip / time;  // 2.65 km/h
```

## Where a suffix is seen

A suffix is seen where its maker is, as a name is
([Where a name is looked for](../names/where-a-name-is-looked-for.md)):

- in the file that writes the maker, and in the files that include it;
- a file's own maker hides one of an included file with the same suffix, in that file
  only. The included file keeps its own;
- two included files with makers of the same suffix, neither hiding the other, make a
  literal with that suffix an error, which names both. The file that uses it settles it by
  writing a maker of its own.
- a suffix no maker has is an error at the literal.

A number written without a suffix is always the library's `numeral`: no file can change
what `1.5` means, for itself or for anyone else.

## What the parser reads

The parser recognises the shapes of literals and nothing else; it never depends on the
program.

- The digits are decimal digits with `_` between them, an optional `.` followed by more
  digits, and a minus sign written straight before.
- The suffix is a word written straight after the digits, with no space: `5km`, not
  `5 km`. A space splits it in two, and `5 km` does not build.
- An exponent is not written: `1e5` and `2.5E-3` are refused, and so a suffix never starts
  with `e` followed by a digit (`5em` is the suffix `em`). Write `100_000`.
- Hexadecimal, octal and binary numbers (`0x1F`, `0o17`, `0b101`) are refused.
- A text takes no suffix: `"select"sql` is refused. Texts are the leaves the data of a
  literal is written in, so a text written out is itself, and is not short for anything.

What else could be data in the same way, the operators themselves and new notation a
program adds, is not decided yet (`OPEN_QUESTIONS.md`, questions 84 to 86).
