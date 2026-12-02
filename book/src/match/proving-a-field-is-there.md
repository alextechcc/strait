# Proving a field is there

Reading a field that only some values have. The example uses `HasArea` from [Types and interfaces](../structs/types-and-interfaces.md).

A field can be read only when the value is known to have it. An arm that fits is that
knowledge. This asks whether a value meets an interface, and the answer may be no:

```graph
NoArea:  id;
area_of: { thing: _, area: match thing { s: HasArea => s.area, _ => NoArea } };
```

`thing` may be anything. In the first arm `s` is `thing` as a `HasArea`, so `s.area`
builds. `thing.area` would not.

In Rust terms this asks a value, as the program runs, whether it has a trait. Nothing is
declared to make it so: a value meets an interface by having the fields. And as with
traits, a value may meet several interfaces at once, which is why each question is asked
with one arm and a default.
