# One of several

What is stored for a value that is one of several alternatives. `area_of` is from [Proving a field is there](../match/proving-a-field-is-there.md).

When a value is one of several known alternatives, what is stored is which one. To make a
choice that can never be two of them at once, give each alternative a field that differs:

```graph
Inc:  { kind: "inc", x: Int32, result: x + 1 };
Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
Step: Inc | Dbl;
run:  { step: Step, out: step.result };
```

`Inc` adds one to its `x`, and `Dbl` doubles it. A `Step` is either of them, with its `x`
given. `run` is given a step and reads its `result`. Both alternatives have a `result`, so
it can be read without asking which one `step` is.

When `step` arrives while the program runs, what is stored is which of the two it is,
and its `x`. Reading `out` works out the `result` of that one.

A value as wide as `_` is handled the same way. It carries what it is, so that a `match`
such as `area_of` in [Match](../match/README.md) can ask. A value known to be a `Rectangle` carries nothing
but its given fields.
