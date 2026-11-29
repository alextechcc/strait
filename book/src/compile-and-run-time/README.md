# Compile time and run time

There is one language, not one for each. **What is one value when the program is compiled is
computed by the compiler. What is still a set of values, because it follows from what
arrives, is computed when the program runs.** The same statement may be either, depending on
what it is given.

```graph
box_area: my_box.area;  // the constant 3.0
scaled:   { r: FloatRect, k: F64, area: r.area * k };
```

`box_area` is known, so no multiplication is left in the program. Read in the program,
`scaled.area` is a set: `r` and `k` are fields nobody narrows, so each is its whole set.
Run from Rust, `r` and `k` are inputs, and `scaled.area` waits for them: what Rust gives
narrows each to one value ([What arrives while the program runs](what-arrives-while-the-program-runs.md)).

**Where the host runs it, every input is one value.** A struct Rust runs has the fields it
was given, each with one value, and no others.
