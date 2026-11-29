# At run time

The [units case study](README.md) continued: what is left for the running program.

All of that is decided by the compiler. When the amounts arrive while the program runs,
nothing else does:

```graph
pace: {
    distance: Kilometres: { amount: F64 },
    taken:    Hours: { amount: F64 },
    speed:    distance / taken,
};
pace.build.visible: true;
```

Exported to Rust ([Rust](../rust/README.md)), `pace` takes two `f64`s, `distance.amount` and
`taken.amount`, the fields it lists that nothing decides, and gives `speed`, the field it
works out, as a `Quantity` that holds only its amount: the amount is one division. The unit of
`speed`, km/h, and its dimensions are known to the compiler: they are constants
(`Pace::SPEED_UNIT`), nothing about them is stored in a `Quantity`, and nothing about them
is checked as the program runs.
