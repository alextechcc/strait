# Rust

The language lives inside Rust's `graph! { … }`. Rust sees only what the program exports:

```graph
export pace;                                       // the compiler makes its Rust form
export Reading = crate::Reading;                   // your Rust type keeps its values
export total: { a: Int32, b: Int32, sum: a + b };  // defined and exported at once
```

A program on events (one with an input or a topic, [State](../state/README.md)) is one more Rust
item with no `export` line: its `App`, which Rust hands events to and which gives back what it
sends outside ([State: In Rust](../state/in-rust.md)). Its fields are not Rust's to read.

An exported name becomes a Rust item of the same name, and go-to-definition from the Rust
item lands on the statement. `export name;` leaves the Rust form to the compiler;
`export Name = rust::Path;` chooses it: the Rust type is the set's store ([The library](../library/README.md)).
What an exported item needs comes with it: a struct Rust runs brings the types of its inputs
and outputs, so `export run;` brings `Step` without `export Step;`. Everything else stays
inside the language, and the compiler generates nothing for it.

An `export` line asks for a Rust item, so a name it exports that cannot have one does not
build. The error points at the field or statement that is the reason and says why: an input
`x: Int` has no size, a stored field in `Int32 | Str` or `Inc | Str` has no Rust form yet
([What is not built](../limits/README.md)), an id, or a set of many values whose members have no one sized Rust
type (`Int: > 0`), has no Rust item of its own. A set whose members have one, like `Count: in 0..=99`, is that type
named, with its test ([What the compiler makes](what-the-compiler-makes.md)). A name no `export`
line names gets no Rust item when it cannot have one, and that is no error: nothing asked for
it. An exported struct that only reads such a name's fields that do have a Rust form still
builds.
