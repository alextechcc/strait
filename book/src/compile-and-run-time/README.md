# Compile time and run time

There is one language, not one for each. **What is known when the program is compiled is
computed by the compiler. What is not known is computed when the program runs.** The same
statement may be either, depending on what it is given.

```graph
box_area: my_box.area;                                   // the constant 3.0
scaled:   { r: FloatRect, k: Float64, area: r.area * k };
```

`box_area` is known, so no multiplication is left in the program. `scaled.area` waits for
an `r` and a `k`.

**When the program runs, every set that is used is one value.** A struct then has the
fields it was given, each with one value, and no others. Being open, and being wide, are
ways of describing what a value may turn out to be. They are not things a value is.
