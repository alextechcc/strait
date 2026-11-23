# At run time

The [units case study](README.md) continued: what is left for the running program.

All of that is decided by the compiler. When the amounts arrive while the program runs,
nothing else does:

```graph
pace: { distance: Kilometres & { amount: Float64 },
        taken:    Hours & { amount: Float64 },
        speed:    distance / taken };
export pace;
```

Exported to Rust ([Rust](../rust/README.md)), `pace` takes two `f64`s, `distance.amount` and
`taken.amount`, since `speed` needs them, and the amount of `speed` is one division. No
quantity type crosses: only the numbers inside vary. The unit of
`speed`, km/h, and its dimensions are known to the compiler: nothing about them is
stored, and nothing about them is checked as the program runs.
