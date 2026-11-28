# Seeing what is left

Compiling a program works out everything that is known. What is left is still a program
in this language: the statements that wait for an input, with every known value written
in as a constant. What is left of a struct is what Rust is left with when it runs it: each
field nobody narrows is an input, one value Rust gives
([What arrives while the program runs](../compile-and-run-time/what-arrives-while-the-program-runs.md)). The compiler can write it out as source, and `v.graph` ([Compile time and run time](../compile-and-run-time/README.md)) is
the same thing as a list of steps.

Here is `pace` from [Case study: units](../units/README.md), as written and as what is left:

```graph
pace: {
    distance: Kilometres: { amount: F64 },
    taken:    Hours: { amount: F64 },
    speed:    distance / taken,
};
```

```graph
km_per_h: {
    dims:       { m: 1, kg: 0, s: -1, A: 0, K: 0, mol: 0, cd: 0 },
    scale:      5 / 18,
    offset:     0,
    short_name: "km/h",
};

pace: {
    distance: Kilometres: { amount: F64 },
    taken:    Hours: { amount: F64 },
    speed:    Quantity: { unit: km_per_h, amount: distance.amount / taken.amount },
};
```

The `match` that chose `div`, the join of the powers, the division of the scales and the
check on offsets are all gone, because they were known. What they gave is written in:
`km_per_h` is a constant the compiler worked out. The steps are still there to read:
each step that is left remembers the statement it came from.
