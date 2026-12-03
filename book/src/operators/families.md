# Operators and their families

Names for which operators a value has, and for what holds of them.

`a + b` reads the table `operators.add` at the pair of its sides ([Operators](README.md)).
That rule is all there is to an operator, and this page adds nothing to it. It gives names to
what is already there, all written in the [prelude](../library/prelude.md):

- **One operator each**, named for what a value in it is: `Addable` is everything `+` has an
  answer for with the value on both sides. Whether a value is in one is seen from the value
  alone.
- **What holds of the operators of a whole set of values**, under the name mathematics gives
  it: the whole numbers are a `Ring`, the exact numbers a `Field`. A set is in one because
  its laws hold, and a law is something that can be tried on values that are known.

A set of the first kind says only "this operator has an answer here", which is what a Rust
trait says, and is named as any set is, for what its values are (`x is Addable`; Rust's
traits are named for the operation, `Add`). The names of mathematics are used where the name
promises a law, which a Rust trait cannot say and mathematics has had words for since long
before.

## One operator each

| Set | Its table has a member at `{ left: x, right: x }` | So may be a side of | Rust's trait |
| --- | --- | --- | --- |
| `Addable` | `operators.add` | `+` | `Add` |
| `Subtractable` | `operators.sub` | `-` | `Sub` |
| `Multipliable` | `operators.mul` | `*` | `Mul` |
| `Dividable` | `operators.div` | `/` | `Div` |
| `Modular` | `operators.rem` | `%` | `Rem` |
| `Negatable` | `operators.neg`, at `{ right: x }` | `-x` | `Neg` |
| `Equatable` | `operators.eq` | `==` `!=` | `PartialEq` |
| `Comparable` | `operators.cmp` | `<` `<=` `>` `>=` | `PartialOrd` |

Each is a set by its `has` ([Either and both](../set-operations/either-and-both.md)): a value
is in it when the table has a member at the value on both sides. A pair no rule is about has
none: read as a member, it is `None`. The values the prelude's own rules are about are named
first, so that asking about a value not known yet does not work out a float's sum for every
float:

```graph
Addable: { has: {
    x: _,
    value: match x {
        _: Number | F64 | F32   => true,
        v: Str | Id | List | {} => not (operators.add[{ left: v, right: v }] is None),
        _                       => false,
    },
} };
```

```graph
a: 3 is Addable;             // true
b: "a" is Addable;           // false: no rule of `operators.add` is about two texts
c: "a" is Comparable;        // true
d: ({ x: 1 }) is Equatable;  // false: no rule of `operators.eq` is about it
```

A field of one of these sets (`x: Addable`) says which operator its values have; an operator
on any value of it, as `x + x` in a struct whose `x` is not given yet, does not build yet
([Built, with limits](../limits/built-with-limits.md)).

**Mixed sides.** In Rust, `impl Add<Rhs> for T` says which right sides a `T` adds, and
`Output` what comes of it. Here that is a rule of the operator's table: its keys are one set
of pairs, and its member at each is the answer. The pair is the key, so a number on the left
of a vector is a rule written beside the vector, and nothing is written in the numbers:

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
```

## The families

A **structure** is a struct that says what holds of the operators of some set of values:

| Field | What it holds |
| --- | --- |
| `has` | whether a value is one of them: `{ x: _, value: x is Int }` |
| `zero`, `one` | the value that changes nothing when added, and when multiplied by |
| `samples` | some known values to try the laws on |
| `laws` | the laws it promises, each by name: `{ add_associative: true, … }` |

`has` is a struct that answers, and not the set itself: a family is a struct of values,
and whether a field may now hold the set itself (a field nobody narrows further is its set,
[Given and computed fields](../structs/given-and-computed-fields.md)) is OPEN_QUESTIONS 93.

Each family is the one before it with more laws. `:` of two structs has the fields of both,
so `:` of two families has the laws of both, and the whole tree is written with `:`:

- `Equivalence`: `==` is true of a value and itself, goes both ways, and goes through a
  third. Rust's `Eq`.
    - `PartialOrder`: `<=` is an order.
        - `TotalOrder`: every two values are in order. Rust's `Ord`.
        - `Lattice`: `and` and `or`.
            - `BooleanAlgebra`: a `bottom`, a `top`, and `not`.
    - `AddSemigroup`: `+` stays among the values, and `(a + b) + c == a + (b + c)`.
        - `AddMonoid`: a `zero`.
            - `AddGroup`: every value has an opposite, `-a`, and `a - b` is `a + -b`.
                - `AbelianGroup`: `a + b == b + a`.
                    - `Module`: a number of a ring `scalars` times a value.
                        - `VectorSpace`: the `scalars` are a `Field`.
    - `MulSemigroup`: `*` stays among the values, and `(a * b) * c == a * (b * c)`.
        - `MulMonoid`: a `one`.
    - `Semiring`: an `AddMonoid` and a `MulMonoid`, where `a + b == b + a`, `*` goes through
      `+`, and `zero` times anything is `zero`.
        - `Ring`: a `Semiring` and an `AbelianGroup`.
            - `CommutativeRing`: `a * b == b * a`.
                - `IntegralDomain`: a product is `zero` only when a side is.
                    - `EuclideanDomain`: `%`, with `a` less `a % b` whole `b`s.
                    - `Field`: `/` undoes `*`, for every value but `zero`.
            - `OrderedRing`: a `Ring` and a `TotalOrder` that go together.
                - `OrderedField`: an `OrderedRing` and a `Field`.

```graph
AddSemigroup: Equivalence: { laws: { add_closed: true, add_associative: true } };
AddMonoid:    AddSemigroup: { zero: _, laws: { add_identity: true } };
Ring:         Semiring: AbelianGroup;
```

The names for `+` say `Add` and the names for `*` say `Mul`, because the two are different
tables and a set may keep the laws of one and not the other. `AbelianGroup` has no prefix:
in mathematics an abelian group is written with `+`.

## Laws are tried, not assumed

`law` is given the name of a law, a structure, and three of its values, and says whether
the law holds of them. `holds` tries every law of a structure on every three of its samples:

```graph
one: (law: { name: "add_commutative", over: integers, a: 1, b: 2, c: 0 }).value;
// true

all:  (holds: { structure: integers }).value;   // true
none: (holds: { structure: integers }).broken;  // []
```

`failures` lists what did not hold, each as `[law, a, b, c]`, and `broken` the names of
those laws. This is a test on known values and not a proof: it finds a law that is broken
when a sample breaks it.

| Law | Says |
| --- | --- |
| `eq_reflexive` `eq_symmetric` `eq_transitive` | `a == a`; `a == b` is `b == a`; `a == b` and `b == c` give `a == c` |
| `le_reflexive` `le_antisymmetric` `le_transitive` | the same three for `<=` |
| `lt_strict` | `a < b` is `a <= b` and not `a == b` |
| `le_total` | `a <= b` or `b <= a` |
| `add_closed` `neg_closed` `sub_closed` `mul_closed` `div_closed` `rem_closed` | the answer is one of the values again (`has`) |
| `add_associative` `mul_associative` | `(a + b) + c == a + (b + c)`, and the same for `*` |
| `add_identity` `mul_identity` | `a + zero == a`; `a * one == a`; from either side |
| `add_commutative` `mul_commutative` | `a + b == b + a`; `a * b == b * a` |
| `neg_inverse` `sub_adds_opposite` | `a + -a == zero`; `a - b == a + -b` |
| `distributive` `zero_annihilates` | `a * (b + c) == a * b + a * c`; `a * zero == zero` |
| `no_zero_divisors` | `a * b == zero` only when `a` or `b` is `zero` |
| `div_inverse` `rem_divides` | `(a / b) * b == a`; `(a - a % b) % b == zero`; for `b` not `zero` |
| `add_monotone` `mul_positive` | `a <= b` gives `a + c <= b + c`; two values not below `zero` have a product not below `zero` |
| `scale_closed` `scale_distributes` `scalars_distribute` `scale_associative` `scale_identity` | for scalars `k` and `l`: `k * a` is a value; `k * (a + b) == k * a + k * b`; `(k + l) * a == k * a + l * a`; `(k * l) * a == k * (l * a)`; `one * a == a` |
| `lattice_commutative` `lattice_associative` `lattice_absorption` `lattice_order` `lattice_distributive` `complement` | the laws of `and`, `or` and `not` |

## What the prelude's sets are

| Structure | The set | Which families |
| --- | --- | --- |
| `rationals` | `Rational` | `OrderedField`, `EuclideanDomain` |
| `integers` | `Int` | `OrderedRing`, `EuclideanDomain` |
| `naturals` | `Nat` | `Semiring`, `TotalOrder` |
| `bools` | `Bool` | `BooleanAlgebra`, `TotalOrder` |
| `texts` | `Str` | `TotalOrder` |

```graph
rationals: OrderedField: EuclideanDomain: {
    has:     { x: _, value: x is Rational },
    zero:    0,
    one:     1,
    samples: [-3, -0.5, 0, 1, 2.5],
};
```

What a set is not can be asked the same way: narrow a copy to the family and see which
laws break.

```graph
halves: (holds: { structure: Field: { ..integers } }).broken;
// ["div_closed"]: 1 / 2 is not whole
below: (holds: { structure: Ring: { ..naturals } }).broken;
// ["neg_closed", "sub_closed"]: -2 is below 0
```

This says three points plainly:

- **An `F64` is in no family.** Its `+` rounds, so it does not group freely, and the `F64`
  that holds `NotANumber` is not equal to itself. The tables have rules for `F64` and `F32`
  for all eight operators, and no laws: floats are in `Addable` … `Comparable`, and there is
  no `floats`. (`Float64`,
  the set of numbers an `f64` holds, is exact, and breaks only `add_closed` and its kin: the
  sum of two of its members may need more digits.)

  ```graph
  floats: Field: {
      has:     { x: _, value: x is F64 },
      zero:    0f64,
      one:     1f64,
      samples: [0.1f64, 0.2f64, 0.3f64],
  };
  broken: (holds: { structure: floats }).broken;
  // ["add_associative", "distributive", "mul_associative"]
  ```

- **A sized set is in no family.** Arithmetic is exact
  ([Numbers, text and Bools](../getting-started/numbers-text-and-bools.md)), so the sum of
  two `Int32`s may be outside `Int32`: `add_closed` breaks. Rust's `i32` with wrapping is a
  ring; this language has no wrapping `+`.
- **No rule of `operators.add` is about texts,** so `texts` is an order and no more. Texts put one after another
  do keep the laws of a monoid, and so do lists; neither is written with `+`
  ([What is not built](../limits/waiting-on-an-open-question.md)).

Two lists compare (`==`, `<`) when their members do.

## Quantities

A quantity of the [units case study](../units/operators.md) is in `Addable`, `Subtractable`,
`Negatable` and `Comparable`, and one whose unit has no offset in `Multipliable` and
`Dividable` too. No rule of `operators.eq` is about quantities, and the laws are written with
`==`, so lengths are given an exact one before they are tried:

```graph
operators.eq[pair: { left: Length, right: Length }]: (pair.left - pair.right).amount == 0;

lengths: VectorSpace: {
    has:     { x: _, value: x is Length },
    zero:    Metres: { amount: 0 },
    scalars: rationals,
    samples: [
        Metres:     { amount: 3 },
        Kilometres: { amount: 1.5 },
        Metres:     { amount: -20 },
    ],
};

lawful: (holds: { structure: lengths }).value;  // true
```

Lengths keep every law of a `VectorSpace` over the exact numbers, whatever units the
samples are in. Temperatures do not. Tried the same way as an `AbelianGroup`, with a sample
in °C and one in K, `+` breaks `add_associative`, `add_commutative`, `add_identity`,
`neg_inverse` and `sub_adds_opposite`: adding brings the right side into the left side's unit, offset included, so
`20 °C + 5 K` and `5 K + 20 °C` are different temperatures. A temperature on a scale with
an offset is a point, and only differences of temperatures add.

## A type of your own

`Vec2` with `+`, `-`, a minus sign, a number times a vector, and `==` by its fields
(`equal_by_fields`, [What a value already has](../library/what-a-value-already-has.md)):

```graph
Vec2:     { x: Rational, y: Rational };
Vec2Pair: { left: Vec2, right: Vec2 };
operators.eq[pair: Vec2Pair]: equal_by_fields[pair];
operators.add[pair: Vec2Pair]: Vec2: {
    x: pair.left.x + pair.right.x,
    y: pair.left.y + pair.right.y,
};
operators.sub[pair: Vec2Pair]: Vec2: {
    x: pair.left.x - pair.right.x,
    y: pair.left.y - pair.right.y,
};
operators.neg[one: { right: Vec2 }]: Vec2: { x: -one.right.x, y: -one.right.y };
operators.mul[pair: { left: Rational, right: Vec2 }]: Vec2: {
    x: pair.left * pair.right.x,
    y: pair.left * pair.right.y,
};
operators.mul[pair: { left: Vec2, right: Rational }]: Vec2: {
    x: pair.left.x * pair.right,
    y: pair.left.y * pair.right,
};

vectors: VectorSpace: {
    has:     { x: _, value: x is Vec2 },
    zero:    Vec2: { x: 0, y: 0 },
    scalars: rationals,
    samples: [Vec2: { x: 1, y: 2 }, Vec2: { x: -3, y: 0.5 }, Vec2: { x: 0, y: 0 }],
};

lawful: true: (holds: { structure: vectors }).value;
```

The last line makes the laws part of the program today: `true: false` is `never`, so a `Vec2`
whose `sub` forgot a minus sign does not build.

`Vec2` joined nothing by being written. `(Vec2: { x: 1, y: 2 }) is Addable` is `true`
because a rule of `operators.add` is about two of them. `vectors` is in `VectorSpace`
because it says so, and `holds` is what checks it.

## What it costs

Nothing. The sets and structures are known when the program is compiled, as every set is
([Sets cost nothing](../compile-and-run-time/sets-cost-nothing.md)): no Rust is made for
`Addable` or `Ring`, and a program that does not name them compiles to the Rust it did
before.

## What is not there

- **`and`, `or` and `not` are for Bools.** They read no field, so `bools` is the only
  `Lattice` there can be.
- **What an operator gives.** `x: Addable` says nothing about the answer of `x + x`. Rust
  says it with `Output`.
- **A family as the set of a field** that an operator works on before its value is known does
  not build yet ([Built, with limits](../limits/built-with-limits.md)).
  `is Comparable` does.

These are open questions for the designer (`OPEN_QUESTIONS.md`, question 73).

## To come: the laws as a family's own check

Decided, and waiting on question 73 (`OPEN_QUESTIONS.md`); the whole value is `self`
([The whole value: `self`](../names/naming-the-value.md)). `holds` will then not be something a program asks for. The root of the families is
`Checked`, and its `valid_if` is whether its laws hold
([Conditions](../set-operations/conditions.md)):

```text
Equivalence: Checked: { has: { x: _, value: _ }, samples: List,
    laws: { eq_reflexive: true, eq_symmetric: true, eq_transitive: true },
    valid_if: holds[self],
};
```

`self` is the whole structure (`holds` read at a key, as the rule it is to become: a key is
not a struct, so `self` there is still the structure), with every law a family further down adds and every field a
program gives. So narrowing with a family is the check: `vectors: VectorSpace: { … }`
builds only when the laws of a `VectorSpace` hold of its samples, with no `lawful` line.
`Field: { ..integers }` then does not build, and the error names the laws that broke
(what `broken` holds), where today the program reads `broken` itself.
