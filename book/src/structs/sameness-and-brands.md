# Sameness and brands

When two structs are the same struct, and how to keep two apart.

`{ x: Int32, succ: x + 1 }` written in two places is one struct. The names of its fields
are part of it: `{ y: Int32, succ: y + 1 }` is a different one.

To keep two structs of the same shape apart, give each a field that differs. `here` is
the one expression whose definition is the place it is written, so two uses of it are two
different definitions, and never equal:

```graph
metres: here;
feet:   here;
Metres: { brand: metres, value: Float64 };
Feet:   { brand: feet,   value: Float64 };
```

`tag Name;` is short for `Name: here;`: a value equal only to itself.
