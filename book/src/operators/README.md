# Operators

An operator is a short way of reading a member. Each of `+ - * / %` has a table in the
prelude, `operators.add`, `operators.sub`, `operators.mul`, `operators.div` and
`operators.rem`, and `a * b` is the member of its table at the pair of the two sides:

```graph
a * b    is short for

operators.mul[{ left: a, right: b }]
```

A table is a struct of rules ([Members at a key](../data/members-at-a-key.md)), each about a
set of pairs: the prelude's `mul` has one about two numbers and one about a float beside a
float or a number. Neither side is asked on its own: the pair is the key, so a rule may be
about any two sets, either way round.

`a` and `b` here are the two values, worked out where the operator is written. They are
not names looked up again inside the braces.

On two numbers the operators do what [Basic syntax](../getting-started/basic-syntax.md)
says. The prelude's rule for them is provided by the compiler: multiplying two numbers
cannot be written in terms of anything simpler.

A minus sign before a value reads a table too, `operators.neg`, at `{ right: x }`: the one
value, named for the side of the sign it is written on, as a pair's are `left` and `right` (a
struct, so that a text is never read as the name of a field, as `x["name"]` is):

```graph
x:       5;
minus_x: operators.neg[{ right: x }];  // what -x is short for: -5
```

The prelude's `neg` is the number times -1 for a number. (A minus sign written straight
before a number is part of the number.)

## A rule of your own

A file gives an operator a meaning for its own sets with a statement about the table: a rule
over the pairs it knows. It is one more piece of `operators`, as any statement about a field is
([Conditions](../set-operations/conditions.md)), so every `+` of the program reads it, the
library's `sum` included:

```graph
Vec2: { x: Rational, y: Rational };
operators.add[pair: { left: Vec2, right: Vec2 }]: Vec2: {
    x: pair.left.x + pair.right.x,
    y: pair.left.y + pair.right.y,
};

p: Vec2: { x: 1, y: 2 };
q: p + p;  // { x: 2, y: 4 }
```

`pair` is the key, `{ left, right }`. A rule is about the sets it names on each side, so a
number on the left of a vector is one more rule, and nothing is written in the numbers:

```graph
Vec2: { x: Rational, y: Rational };
operators.mul[pair: { left: Rational, right: Vec2 }]: Vec2: {
    x: pair.left * pair.right.x,
    y: pair.left * pair.right.y,
};
operators.mul[pair: { left: Vec2, right: Rational }]: Vec2: {
    x: pair.left.x * pair.right,
    y: pair.left.y * pair.right,
};

v: Vec2: { x: 1, y: 2 };
w: 3 * v;  // { x: 3, y: 6 }
```

`-x` reads `operators.neg` at `{ right: x }`: `operators.neg: { one: Vec2: { x:
-one.right.x, y: -one.right.y } for one in { right: Vec2 } };`.

- **A pair no rule is about has no answer.** `p + 1` does not build: no rule of
  `operators.add` is about a `Vec2` and a number. Read as a member, `operators.add[{ left: p,
  right: 1 }]` is `None`, as any member no rule gives; an operator refuses it, naming the
  pair.
- **Two rules about one pair both answer,** as two statements about one field do: the
  answer is in both, so they must agree, and where they do not the program does not build.
  Give each pair to one rule.
- **A rule may leave a pair with no value**, as any member may: `trip + time` is the rule
  for two quantities, and a length and a time have no `dims` in common, so the answer is
  `never` and the error says why ([Case study: units](../units/operators.md)).

## How tightly each operator binds

Which text is an operator, how tightly it binds and which way a chain of it groups is data
in the prelude, under `operators` beside the tables of what they mean: `binary` (between two
values), `prefix` (before one) and `postfix` (after one), keyed by the operator's text. Each
entry says the table the operator reads, its `rank` (a `UInt8`; higher binds tighter) and its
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
| 4 | `a or b` (of two Bools, either; of a `Failure`, `b`; of any other value, `a`) | from the left |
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

The prelude names the set of everything each table has an answer for (`Addable` is
everything `+` adds to itself), and what holds of the operators of a set of values (the whole
numbers are a `Ring`): [Operators and their families](families.md).

A number written out is short for narrowing a definition with data in the same way, and a
word after its digits, `5km`, names a maker of values of another kind:
[Literals](literals.md).
