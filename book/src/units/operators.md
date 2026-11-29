# The operators

The [units case study](README.md) continued: the operators of `Quantity`, and `convert` and `close`.

The operators are one more piece of `Quantity` ([Operators](../operators/README.md)):

```graph
Quantity: {
    add: {
        left:  _,
        right: _,
        value: match [left, right] {
            [a: Quantity, b: Quantity] => Quantity: {
                ..a,
                dims: a.dims: b.dims,  // a length and a time leave nothing
                amount: a.amount + (
                    b.amount * b.unit.scale + b.unit.offset - a.unit.offset
                ) / a.unit.scale,
            },
            _ => never,
        },
    },

    sub: {
        left:  _,
        right: _,
        value: match [left, right] {
            [a: Quantity, b: Quantity] => Quantity: {
                ..a,
                dims: a.dims: b.dims,
                amount: a.amount - (
                    b.amount * b.unit.scale + b.unit.offset - a.unit.offset
                ) / a.unit.scale,
            },
            _ => never,
        },
    },

    mul: {
        left:  _,
        right: _,
        value: match [left, right] {
            [
                a: Quantity: { unit: { offset: 0 } },
                b: Quantity: { unit: { offset: 0 } },
            ] => Quantity: {
                unit: {
                    dims:       { k: x + y for k: x in a.dims, k: y in b.dims },
                    scale:      a.unit.scale * b.unit.scale,
                    offset:     0,
                    short_name: f"{a.unit.short_name}·{b.unit.short_name}",
                },
                amount: a.amount * b.amount,
            },
            [a: Quantity, n: Number | F64] => Quantity: { ..a, amount: a.amount * n },
            [n: Number | F64, a: Quantity] => a * n,
            _ => never,
        },
    },

    div: {
        left:  _,
        right: _,
        value: match [left, right] {
            [
                a: Quantity: { unit: { offset: 0 } },
                b: Quantity: { unit: { offset: 0 } },
            ] => Quantity: {
                unit: {
                    dims:       { k: x - y for k: x in a.dims, k: y in b.dims },
                    scale:      a.unit.scale / b.unit.scale,
                    offset:     0,
                    short_name: f"{a.unit.short_name}/{b.unit.short_name}",
                },
                amount: a.amount / b.amount,
            },
            [a: Quantity, n: Number | F64] => Quantity: { ..a, amount: a.amount / n },
            _ => never,
        },
    },

    cmp: {
        left:  _,
        right: _,
        value: match [left, right] {
            [a: Quantity, b: Quantity] => match (a - b).amount {
                < 0  => Less,
                > 0  => Greater,
                == 0 => Same,
                _    => Unordered,
            },
            _ => never,
        },
    },

    neg: {
        of: _,
        value: match of {
            a: Quantity => Quantity: { ..a, amount: -a.amount },
            _           => never,
        },
    },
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
  and needs no converting. The arm takes only units with no offset: 20 °C times 2 m has
  no meaning, so it reaches `_ => never`, the other side is a quantity too, and the result is
  `never`. The check is where the inputs are taken apart, so
  the product carries no condition, and `..` copies it like any other quantity.
- **A number** on either side of `*`, or on the right of `/`, only scales the amount.
- **`convert`** gives the same quantity in another unit. Its result says `dims` twice,
  once from `from` and once, through `Quantity`, from the new unit, so the two must have
  the same dimensions.
- **A minus sign** before a quantity reads `neg`: the same quantity with the opposite
  amount.
- **Comparing** subtracts, which brings both sides into one unit and checks their dims,
  and looks at the sign. A quantity has no `eq`, so `==` does not build: amounts that
  were converted are rarely exactly equal. `close` asks whether two quantities are within
  a tolerance instead.

**Which families quantities are in.** A quantity is in `Addable`, `Subtractable`,
`Multipliable`, `Dividable`, `Negatable` and `Comparable`, and not in `Equatable`
([Operators and their families](../operators/families.md)). The laws of a family are written
with `==`, so a quantity must be given one before they can be tried. With an exact one,
lengths keep every law of a `VectorSpace` over the exact numbers, whatever units the samples
are in. Temperatures do not: `+` of a temperature in °C and one in K keeps no law of a
group. That page shows both.
