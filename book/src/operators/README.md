# Operators

An operator is a short way of reading a field. `+ - * / %` read a field of the values on either
side: `add`, `sub`, `mul`, `div` and `rem`. The field holds a struct with two fields to give,
`left` and `right`, and one to read, `value`. Both sides are given the pair:

```graph
a * b    is short for

((a.mul | b.mul): { left: a, right: b }).value
```

`a.mul | b.mul` is the two sides' operators together. When both sides have the same one, as
two numbers do, it is that one ([The idea](../getting-started/README.md)). A side whose operator has no value for the pair is
an empty struct for it ([Given and computed fields](../structs/given-and-computed-fields.md)), and an empty part of `|` leaves nothing ([Narrowing](../set-operations/narrowing.md)), so the
result is the answer of the side that has one.

`a` and `b` here are the two values, worked out where the operator is written. They are
not names looked up again inside the braces.

Numbers have these fields already ([The library](../library/README.md)), so on numbers the operators do what
[Basic syntax](../getting-started/basic-syntax.md) says. They are provided by the compiler: a number's `mul` is multiplying, and
cannot be written in terms of anything simpler. 

A minus sign before a value reads a field too, `neg`, which is given the one value as `of`:

```graph
minus_x: (x.neg: { of: x }).value;  // what -x is short for
```

A number's `neg` is the number times -1. A struct has no `neg` until it gives one, whatever
its `mul` says: `neg: { of: _, value: match of { v: Vec2 => …, _ => never } }`. (A minus
sign written straight before a number is part of the number.)

- **Both sides must be known to have the field.** A struct with no `mul` cannot be
  multiplied.
- **An operator gives `never` for the pairs it does not know.** That is usually a `match` on
  `[left, right]` whose last arm is `_ => never` ([Match](../match/README.md)). The other side may still answer
  them: a number's `mul` knows two numbers, so in `trip * 2` only the quantity's `mul` has a
  value, and that is the result. A type written later answers for a pair from its own side.
- **If neither side has a value, the result is `never`,** the empty set. So wherever its value
  is needed, it does not build ([Narrowing](../set-operations/narrowing.md)).
- **If both sides have a value and they differ, the result is either of them.** That can only
  happen when two different types both answer for one pair. Give each pair to one of them:
  a value that is not one value is an error wherever it is used
  ([Compile time and run time](../compile-and-run-time/README.md)), and the error names
  both answers: "this is not one value: both sides' `add` have a value for [C, D]: C's
  gives { v: 1 }, and D's gives { v: 2 }".

A struct gets an operator as one more piece of its definition:

```graph
Vec2: { x: Rational, y: Rational };
Vec2: { add: {
    left:  _,
    right: _,
    value: match [left, right] {
        [a: Vec2, b: Vec2] => Vec2: { x: a.x + b.x, y: a.y + b.y },
        _                  => never,
    },
} };

p: Vec2: { x: 1, y: 2 };
q: p + p;  // { x: 2, y: 4 }
```

`left` repeats the value whose field this is. That is on purpose: a struct has no name
for itself, and with both sides in the pattern one `match` covers either order.

## How tightly each operator binds

Which text is an operator, how tightly it binds and which way a chain of it groups is data
in the prelude, under `operators`: the tables `binary` (between two values), `prefix`
(before one) and `postfix` (after one), keyed by the operator's text. Each entry says the
field the operator reads, its `rank` (a `UInt8`; higher binds tighter) and its
`associativity`:

```graph
// { associativity: LeftAssociative, field: "add", rank: 9 }
plus:  operators.binary["+"];
times: operators.binary["*"].rank;   // 10: `*` binds tighter than `+`
minus: operators.prefix["-"].field;  // "neg"
loose: operators.binary[":"].rank;   // 1: `:` is the loosest
```

From the loosest to the tightest:

| rank | operators | groups |
| --- | --- | --- |
| 1 | `a: b` | from the left |
| 2 | `a \| b` | from the left |
| 3 | `a ?? b` | from the left |
| 4 | `a or b` | from the left |
| 5 | `a and b` | from the left |
| 6 | `not a` | before a value |
| 7 | `== != < <= > >=`, `x is P`; the bounds `> 0`, `in xs` | from the left |
| 8 | `a..b`, `a..=b`, `a..` | not repeated |
| 9 | `+ -` | from the left |
| 10 | `* / %` | from the left |
| 11 | `-a` | before a value |
| 12 | `a.b`, `xs[i]` | from the left |

Parentheses only group: `(a + b) * c`. An operator before a value may stand only where
something as tight may: `a == not b` is refused, as `not` is looser than `==`; write
`a == (not b)`. `operators.surround` holds the brackets (`operators.surround["["].close` is
`"]"`) and `operators.symbols` every symbol the language reads as one, the longest where
characters could be read as several: `<=` is one symbol, not `<` then `=`.

The parser is written in Rust for now, with its own copy of these tables; a test checks that
the two agree, entry for entry.

The prelude names the set of everything that has each of these fields (`Addable` is
everything with `add`), and what holds of the operators of a set of values (the whole
numbers are a `Ring`): [Operators and their families](families.md).

A number written out is short for narrowing a definition with data in the same way, and a
word after its digits, `5km`, names a maker of values of another kind:
[Literals](literals.md).
