# Sets cost nothing

What a set costs as the program runs.

A set is always known, so it is not stored. A temperature that cannot be below absolute
zero is an `F64` that compares at or above -273.15 (exactly; `NotANumber` compares with
nothing, so it is not one), and as the program runs it is a bare `f64`:

```graph
// the same set, by what it holds: F64: { holds: (Float64: >= -273.15) | MinusZero }
Celsius: F64: >= -273.15;
warmer: {
    t:     Celsius,
    by:    F64,
    total: t + by,
    value: Celsius: match total { fine: Celsius => fine, _ => t },
};
```
