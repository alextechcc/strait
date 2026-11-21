# newlang

A pure, reactive language embedded in Rust through the `graph!` macro. It is made of one
thing: saying what set a name lies in. There are no functions and nothing is called.

```rust
use graph::{graph, Graph};

graph! {
    scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
    export scale as Scale;
}

let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
g.settle();
g.set_a(4.0);
let s = g.settle();                   // evaluates `double` only
assert!(s.double_changed() && !s.triple_changed());
```

`a` and `b` are fields not known yet, so Rust says what they are; `double` and `triple`
follow from them. Inside the language the same struct is used by writing a new one that
includes it: `{ a: 1.0, b: 2.0, ..scale }.double`.

**[`Language.md`](Language.md) is the book of the language**: statements, patterns, lists
and structs, fields not yet known, `match`, `for`, names that mention themselves, sets as
types, the library, and how a program meets Rust. The book describes the language as it
is meant to be written and is ahead of the compiler in places; its last section says
where, and what to write today. `crates/graph/tests/book.rs` checks the examples the
compiler can already build.

## The Rust side

Every exported struct becomes a type implementing `graph::Graph`, with associated types
`Inputs`, `Outputs`, `Settled<'_>`, `InputError` and `Trap`. The inherent methods say what
can go wrong in their types:

| The graph | `new` returns | `settle` returns |
| --- | --- | --- |
| Has no refined value port | `Self` | |
| Has a value port tested at the door | `Result<Self, Mismatch>` | |
| Has no run-time recursion | | `ReportSettled<'_>` |
| Can trap | | `Result<ReportSettled<'_>, Trap>` |

The trait's `try_new` and `try_settle` always return `Result`, with `Infallible` as the
error where nothing can fail, so generic code works over any graph.

Errors are reported on the tokens that caused them, and names keep their source spans, so
an editor navigates through `graph!` (checked against rust-analyzer):

| Go-to-definition on | Lands on |
| --- | --- |
| A name used inside the macro | The statement that says it, the field, or the arm that names it |
| A field such as `u.scale` read from a tagged value, or written in its constructor or pattern | The field in the `tag` declaration |
| A tag or a named set of values, inside the macro or in Rust | Its declaration |
| An `extern` function or type, `Mismatch`, `Missing` | The Rust item |
| In Rust: a field of a generated struct, an input, a setter | The field that declares it |
| In Rust: an enum variant such as `LengthUnit::Mile` | The statement `mile: …` that names the value |
| In Rust: an output getter or `Outputs` field | The field, or the struct |
| In Rust: `new`, `settle`, the graph type, an exported constant | The `export` |

Find-references works the same way in both directions. Hover on a prelude type such as
`Int8` shows its Rust type. Other library names (`same`, `format`, `len`) have no
definition to go to.

## The example

`crates/graph/examples/units.rs` (`cargo run -p graph --example units`) is a
units-of-measure library. A unit is a value: an exact scale, a dimension and its names.
Two definitions with the same content are the same unit. A set of units is a set like any
other, and is a plain enum in Rust.

## The UI demo

`cargo run -p htmx-demo`, then open the address it prints: a unit converter whose page,
state and event handling are written in the language (`crates/htmx-demo/src/main.rs`).

- **The view is data that mirrors HTML.** `crates/graph-html/html.graph` declares the
  primitives: a view is a list of nodes in document order.
- **The state is kept fields.** The amount and the two units are kept from one settle to
  the next; an event arrives as an input, and `next` says what each kept field becomes.
- **Rust carries bytes.** The crate `graph-html` holds the Rust types the primitives are
  bound to, renders a node list to HTML, and serves it with [htmx](https://htmx.org).

The page also draws the graph of one of its own definitions, read as data from `.graph`.
The page loads htmx from unpkg, so the browser needs network access.

## Where the language came from

`Design.md` and the Specification it mentions describe where the language started. It has
since been rebuilt twice, and they no longer describe it; `Language.md` does. Inside the
compiler the built-in library is still written in the notation before this one, which is
why library entries are reached through `of` and `is` (see the book, sections 8 and 11).

## Layout

| Crate | Contains |
| --- | --- |
| `graph-syntax` | Rust tokens to the syntax tree. `surface.rs` is the notation programs are written in; `lib.rs` holds the tree and the earlier notation the built-in library uses |
| `graph-compiler` | Names, the abstract evaluator, the prover, residual terms. `structs.rs` is how structs with fields not yet known are kept |
| `graph-codegen` | Graph description to Rust: generated types, setters, `settle`, getters, templates |
| `graph-macros` | `graph!` |
| `graph-runtime` | The `Graph` trait, persistent `Vector` and `Map` with cached identities, sources, the template store, `Trap`, `Mismatch` |
| `graph` | Facade: the macro plus the runtime types |
| `graph-html` | The UI library: HTML primitives, a renderer, an htmx server |
| `htmx-demo` | The unit converter built on it |
| `cargo-graph` | `cargo graph lint\|dot\|expand <file>`: lints, a Graphviz picture of each export, the generated Rust |

A user crate depends on `graph` and `graph-runtime` (generated code names `::graph_runtime`).

## Tests

`cargo test --workspace`. `crates/graph/tests/book.rs` is the book's examples.
`crates/graph-compiler/tests/spec.rs` checks residual programs and error codes;
`crates/graph/tests/spec18.rs`, `features.rs` and `library.rs` check run-time behaviour,
the library and the Rust side; `crates/graph/tests/units.rs` covers the units example.
