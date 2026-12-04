# Using it

The [units case study](README.md) continued: the library of the pages before, used.

```graph
trip:  Kilometres: { amount: 12.5 };
time:  Hours: { amount: 1 / 4 };
extra: Metres: { amount: 500 };

speed:   trip / time;                                                   // 50 km/h
longer:  trip + extra;                                                  // 13 km
area:    trip * trip;                                                   // 156.25 km·km
double:  2 * trip;                                                      // 25 km
metres:  convert[{ from: trip, to: metre }];                            // 12500 m
further: trip > extra;                                                  // true
near:    close[{ a: trip, b: metres, within: Metres: { amount: 1 } }];  // true
```

Each of these is `never`, so none of them builds wherever its value is needed:

- `trip + time`: `dims` would be `m` to the 1 and to the 0 at once.
- `trip + 1`: no rule of `operators.add` is about a length and a number.
- `(DegreesC: { amount: 20 }) * trip`: a temperature has an offset, so no rule of
  `operators.mul` is about the pair, and the result is `never`.
- `Length: { unit: hour }`: an hour's dims are not a length's. This one is refused where it
  is written, at `unit: hour`, since the braces on the right of `:` only narrow what
  `Length` says of `unit` ([Combining](../set-operations/combining.md)).
- `convert[{ from: trip, to: hour }]`: the same, inside `convert`.

And `trip == metres` does not build at all: no rule of `operators.eq` is about quantities.
