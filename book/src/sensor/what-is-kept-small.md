# What is kept small

The [sensor case study](README.md) continued: the fixed pools.

The machine has no heap. The samples of one settle, and the events of one settle, are kept
in fixed pools ([Stores](../library/stores.md)):

```graph
Window:  [UInt16; <= 8];
export Window = graph_std::PoolVec<u16, 8>;

Event:   { level: Str, message: Str };
Events:  [Event; <= 2];
export Events = graph_std::PoolVec<Event, 2>;
```

A window holds at most eight readings, because its set says so, and its store is a pool of
eight. A longer list is not a `Window`.
