# Quantities and units

The first part of the [units case study](README.md): quantities, units and dimensions.

A quantity is a plain value: its dimensions, its unit and an amount. The dimensions and
the unit are almost always known to the compiler, so every check on them is made when
the program is compiled, and as the program runs a quantity is a bare
number ([Compile time and run time](../compile-and-run-time/README.md)).

```graph
Dims:    { m: Int, kg: Int, s: Int, A: Int, K: Int, mol: Int, cd: Int };
no_dims: Dims: { m: 0, kg: 0, s: 0, A: 0, K: 0, mol: 0, cd: 0 };

Unit:     { dims: Dims, scale: Rational: > 0, offset: Rational, short_name: Str };
Quantity: { unit: Unit, dims: unit.dims, amount: Rational | Float64 };
```

`Dims` holds the power of each SI base unit: a speed is `m` to the 1 and `s` to the -1.
A unit has dimensions, and says how to turn an amount into SI base units: times `scale`,
plus `offset`. Only temperatures have an offset. A quantity's dimensions are its unit's.

Each kind of dimension copies `no_dims` and replaces the powers that are not 0:

```graph
length_dims:      { ..no_dims, m: 1 };
time_dims:        { ..no_dims, s: 1 };
temperature_dims: { ..no_dims, K: 1 };

Length:      Quantity: { dims: length_dims };
Time:        Quantity: { dims: time_dims };
Temperature: Quantity: { dims: temperature_dims };

metre:     { dims: length_dims,      scale: 1,    offset: 0,      short_name: "m" };
kilometre: { dims: length_dims,      scale: 1000, offset: 0,      short_name: "km" };
second:    { dims: time_dims,        scale: 1,    offset: 0,      short_name: "s" };
hour:      { dims: time_dims,        scale: 3600, offset: 0,      short_name: "h" };
kelvin:    { dims: temperature_dims, scale: 1,    offset: 0,      short_name: "K" };
celsius:   { dims: temperature_dims, scale: 1,    offset: 273.15, short_name: "°C" };

Metres:     Length: { unit: metre };
Kilometres: Length: { unit: kilometre };
Seconds:    Time: { unit: second };
Hours:      Time: { unit: hour };
DegreesC:   Temperature: { unit: celsius };
```

A quantity is written as it is said, `12.5km` or `2h`, with a literal maker for each unit
([Literals](../operators/literals.md)): a number with a suffix is short for the maker
whose `suffix` is that word, given the digits. `12.5km` is
`(in_kilometres: { text: "12.5" }).value`, the same quantity as
`Kilometres: { amount: 12.5 }`.

```graph
in_metres:     { ..Literal, suffix: "m",  value: Metres: { amount: number } };
in_kilometres: { ..Literal, suffix: "km", value: Kilometres: { amount: number } };
in_seconds:    { ..Literal, suffix: "s",  value: Seconds: { amount: number } };
in_hours:      { ..Literal, suffix: "h",  value: Hours: { amount: number } };
```
