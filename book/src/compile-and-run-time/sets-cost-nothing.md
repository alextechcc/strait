# Sets cost nothing

What a set costs as the program runs.

A set is always known, so it is not stored. A temperature that cannot be below absolute
zero is a `Float64` with a bound, and as the program runs it is a bare float:

```graph
Celsius: Float64 & >= -273.15;
warmer:  { t: Celsius, by: Float64,
    total: t + by,
    value: Celsius & match total {
        fine & Celsius => fine,
        _            => t,
    },
};
```
