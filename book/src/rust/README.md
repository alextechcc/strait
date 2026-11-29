# Rust

The language lives inside Rust's `graph! { … }`. Rust sees only what the program says it
sees, a setting of each name it shows, `build.visible`:

```graph
pace.build.visible: true;              // the compiler makes its Rust form
Reading.build.rust: "crate::Reading";  // your Rust type keeps its values
Reading.build.visible: true;
// said in its braces
total: { a: Int32, b: Int32, sum: a + b, build: { visible: true } };
```

A setting says how a name is made, never what it means: a definition's `build` holds its
settings (`visible`, `rust`, `memoize`, `parallel`), each left to the compiler unless the
program says it ([What the compiler makes](what-the-compiler-makes.md#how-a-definition-is-made-build)).
`x.build.visible: true;` is a setting of the name `x`, wherever the file says it: beside the
definition, later in the file, in the program's tuning file, or about a name of an included
file. Nothing is visible to Rust unless something says so.

A program on events (one with an input or a topic, [State](../state/README.md)) is one more Rust
item that needs no setting: its `App`, which Rust hands events to and which gives back what it
sends outside ([State: In Rust](../state/in-rust.md)). Its fields are not Rust's to read.

A name Rust sees becomes a Rust item of the same name, and go-to-definition from the Rust
item lands on the statement. Its Rust form is the compiler's unless its `build.rust` names
one: then the Rust type is the set's store ([The library](../library/README.md)).
What a visible item needs comes with it: a struct Rust runs brings the types of its inputs
and outputs, so `run.build.visible: true;` brings `Step` without `Step.build.visible: true;`.
Everything else stays inside the language, and the compiler generates nothing for it.

`build.visible: true` asks for a Rust item, so a name that says it and cannot have one does
not build. The error points at the field or statement that is the reason and says why: an input
`x: Int` has no size, a stored field in `Int32 | Str` or `Inc | Str` has no Rust form yet
([What is not built](../limits/README.md)), an id, or a set of many values whose members have no one sized Rust
type (`Int: > 0`), has no Rust item of its own. A set whose members have one, like `Count: in 0..=99`, is that type
named, with its test ([What the compiler makes](what-the-compiler-makes.md)). A name that does
not say it gets no Rust item when it cannot have one, and that is no error: nothing asked for
it. A visible struct that only reads such a name's fields that do have a Rust form still
builds.
