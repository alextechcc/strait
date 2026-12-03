# The operators

The [units case study](README.md) continued: the operators of `Quantity`, and `convert` and `close`.

The operators are rules of the prelude's operator tables, one for each pair of sets they know
([Operators](../operators/README.md)): each statement is one more piece of `operators`, so every
`+` of a program that includes the library reads it.

```graph
// What `+`, `-`, `*`, `/`, `-x` and the comparisons mean for quantities: rules of the prelude's
// operator tables, one for each pair of sets they know (OPEN_QUESTIONS 139, option C)
operators.add: {
    pair: match [pair.left, pair.right] { [a, b] => Quantity: {
        ..a,
        dims: a.dims: b.dims,  // a length and a time leave nothing
        amount: a.amount + (
            b.amount * b.unit.scale + b.unit.offset - a.unit.offset
        ) / a.unit.scale,
    } }
    for pair in { left: Quantity, right: Quantity }
};

operators.sub: {
    pair: match [pair.left, pair.right] { [a, b] => Quantity: {
        ..a,
        dims: a.dims: b.dims,
        amount: a.amount - (
            b.amount * b.unit.scale + b.unit.offset - a.unit.offset
        ) / a.unit.scale,
    } }
    for pair in { left: Quantity, right: Quantity }
};

// two quantities whose units have no offset: 20 °C times 2 m has no meaning
operators.mul: {
    pair: match [pair.left, pair.right] { [a, b] => Quantity: {
        unit: {
            dims:       { k: x + y for k: x in a.dims, k: y in b.dims },
            scale:      a.unit.scale * b.unit.scale,
            offset:     0,
            short_name: f"{a.unit.short_name}·{b.unit.short_name}",
        },
        amount: a.amount * b.amount,
    } }
    for pair in {
        left:  Quantity: { unit: { offset: 0 } },
        right: Quantity: { unit: { offset: 0 } },
    }
};
// a number on either side scales the amount
operators.mul: {
    pair: Quantity: { ..pair.left, amount: pair.left.amount * pair.right }
    for pair in { left: Quantity, right: Number | F64 }
};
operators.mul: {
    pair: Quantity: { ..pair.right, amount: pair.right.amount * pair.left }
    for pair in { left: Number | F64, right: Quantity }
};

operators.div: {
    pair: match [pair.left, pair.right] { [a, b] => Quantity: {
        unit: {
            dims:       { k: x - y for k: x in a.dims, k: y in b.dims },
            scale:      a.unit.scale / b.unit.scale,
            offset:     0,
            short_name: f"{a.unit.short_name}/{b.unit.short_name}",
        },
        amount: a.amount / b.amount,
    } }
    for pair in {
        left:  Quantity: { unit: { offset: 0 } },
        right: Quantity: { unit: { offset: 0 } },
    }
};
operators.div: {
    pair: Quantity: { ..pair.left, amount: pair.left.amount / pair.right }
    for pair in { left: Quantity, right: Number | F64 }
};
// a number over a quantity: the opposite powers (`1 / trip` is per kilometre)
operators.div: {
    pair: match [pair.left, pair.right] { [n, b] => Quantity: {
        unit: {
            dims:       { k: 0 - y for k: y in b.dims },
            scale:      1 / b.unit.scale,
            offset:     0,
            short_name: f"1/{b.unit.short_name}",
        },
        amount: n / b.amount,
    } }
    for pair in { left: Number | F64, right: Quantity: { unit: { offset: 0 } } }
};

operators.cmp: {
    pair: match (pair.left - pair.right).amount {
        < 0  => Less,
        > 0  => Greater,
        == 0 => Same,
        _    => Unordered,
    }
    for pair in { left: Quantity, right: Quantity }
};

operators.neg: {
    one: Quantity: { ..one.of, amount: -one.of.amount }
    for one in { of: Quantity }
};

convert: {
    from: Quantity,
    to:   Unit,
    value: Quantity: {
        ..from,
        unit:   to,
        dims:   from.dims,  // and so also to.dims: the two must agree
        amount: (from.amount * from.unit.scale + from.unit.offset - to.offset) / to.scale,
    },
};

close: {
    a:      Quantity,
    b:      Quantity,
    within: Quantity,
    gap:    a - b,
    value:  gap.amount.abs <= (convert: { from: within, to: gap.unit }).value.amount,
};
```

How each part works:

- **Adding and subtracting** keep the left side's unit and bring the right side's amount
  into it: into SI base units, then into the left unit. `dims` is both sides' dims at
  once, so adding a length to a time leaves nothing.
- **Multiplying and dividing** add or take away the powers, pairing them by name with
  the join of [Walking with for](../for/README.md), and multiply or divide the scales, so `km * km` is in `km·km`
  and needs no converting. The rule is about units with no offset only: 20 °C times 2 m has
  no meaning, so no rule is about that pair, and it does not build. The check is in the
  rule's keys, so the product carries no condition, and `..` copies it like any other
  quantity.
- **A number** on either side of `*`, or on the right of `/`, only scales the amount. A
  number over a quantity, `1 / trip`, has the opposite powers: per kilometre.
- **`convert`** gives the same quantity in another unit. Its result says `dims` twice,
  once from `from` and once, through `Quantity`, from the new unit, so the two must have
  the same dimensions.
- **A minus sign** before a quantity reads `operators.neg` at `{ of: q }`: the same quantity
  with the opposite amount.
- **Comparing** subtracts, which brings both sides into one unit and checks their dims,
  and looks at the sign. No rule of `operators.eq` is about quantities, so `==` does not
  build: amounts that were converted are rarely exactly equal. `close` asks whether two quantities are within
  a tolerance instead.

**Which families quantities are in.** A quantity is in `Addable`, `Subtractable`,
`Negatable` and `Comparable`, one whose unit has no offset in `Multipliable` and `Dividable`
too, and none is in `Equatable` ([Operators and their families](../operators/families.md)).
The laws of a family are written with `==`, so quantities must be given a rule of
`operators.eq` before they can be tried. With an exact one,
lengths keep every law of a `VectorSpace` over the exact numbers, whatever units the samples
are in. Temperatures do not: `+` of a temperature in °C and one in K keeps no law of a
group. That page shows both.
