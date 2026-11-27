# What is kept small

The [sensor case study](README.md) continued: the window and the events.

The machine has little memory. The samples of one step are kept in a fixed pool
([Stores](../library/stores.md)):

```graph
Window: [UInt16; <= 8];
export Window = graph_std::PoolVec<u16, 8>;
```

A window holds at most eight readings, because its set says so, and its store is a pool of
eight. A longer list is not a `Window`.

What goes in and out are events ([State: events in, events out](../state/README.md)): a kind
of event is a struct with an id of its own, and a thing outside the program is an
`Entity`.

```graph
// handed in by Rust; sent to the display; sent to the console
Samples:  { id, counts: Window };
Measured: { id, pressure: Float64, smooth: Float64, rate: Float64 };
Log:      { id, level: Str, message: Str };
display:  Entity: { id };
console:  Entity: { id };

limit: 80.float;
```
