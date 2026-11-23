# What is looked at is what is known

What looking at a value sees, and the fields that say what the compiler knows about it.

Everything that looks at a value sees what the value is known to be, and no more:
reading a field, taking it apart, walking its fields ([Walking with for](../for/README.md)), and the fields below.
To look at more, first narrow it with a `match`.

Narrowing never throws a field away: `Point & t` is `t`, with every field `t` has. And a
value that arrives from Rust is of the Rust type of an input, with exactly that type's
fields ([Rust](../rust/README.md)), so the compiler always knows which fields a value has, even when
it does not know what is in them. What is seen is therefore the same at compile time and
as the program runs.

What the compiler knows about how a value is worked out can be read like a field. (The set
a value is known to be in is not a field: there is no `v.type`. The REPL says what a name is
known to be when it is asked for it, [A REPL](../left/a-repl.md).)

- `v.graph` is how a value follows from what is not known yet: a list of steps, each
  `{ op, text, reads }`, where `reads` holds the positions of the earlier steps it uses.

```graph
trip:  { km: Float64, hours: Float64,
    speed: km / hours,
    fast:  speed > 100.0,
};
steps: trip.graph;
```
