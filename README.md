# newlang

A pure, lazy, reactive language embedded in Rust through the `graph!` macro. It is made of
one thing: saying what set a name lies in. Nothing is called; a struct with computed fields
is used by giving it its fields with `&`.

```rust
graph::graph! {
    scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
}

let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
g.settle();
g.set_a(4.0);
let s = g.settle();                   // works out `double` only
assert!(s.double_changed() && !s.triple_changed());
```

`a` and `b` are given by Rust; `double` and `triple` follow from them. Inside the language
the same struct is used by giving its fields: `(scale & { a: 1.float, b: 2.float }).double`.

**[`Language.md`](Language.md) is the book of the language**: statements, narrowing and
combining with `&`, copying with `..`, lists and structs, `match`, compile time and run
time, `for`, names that mention themselves, operators read from fields, the library, a
units case study, and how a program meets Rust. Its last section says what the compiler
does not build yet. `OPEN_QUESTIONS.md` lists the places where the book is not settled.

## The Rust side

Every name a program defines becomes a Rust item of the same name; there is no `export`.

- A known number, text or Bool is a constant.
- A struct definition whose fields are all given is a Rust struct (its *store*) of the
  fields not known to one value; a choice of structs with a field that tells them apart is
  an `enum`. `extern Name = path;` makes a Rust type of your own keep a set.
- A struct with computed fields left for run time becomes a type that runs it, named in
  upper camel case (`scale` → `Scale`), implementing `graph::Graph`. Its inputs are the
  given fields its outputs need (`new`, `set_…`), its outputs the computed fields (getters
  after `settle`, with `…_changed`). An input whose set has a condition is tested when it is
  given, and then `new` and the setter return a `Result`. Kept fields are named in `next`.
- `extern name: fn (A, B) => C = path;` names a Rust function; in the language it is a
  struct with `of` and `value`.

What cannot be given a Rust item (an output with no Rust form, or one that may be empty) is
left out, with the reason in the expansion's `__graph_notes`; a program that does not build
is a compile error at the macro. Names keep their source spans, so go-to-definition from a
generated item lands on its statement.

## Examples

- `cargo run -p graph --example units_book` runs `pace` from the book's units case study
  (`crates/graph/examples/units_book/units.graph`, section 11): Rust gives two amounts and
  reads the speed, whose unit and dimensions the compiler already worked out.
- `cargo run -p htmx-demo`, then open the address it prints: a unit converter served with
  [htmx](https://htmx.org). The units and the conversion are a program; the factor for
  each pair of units is worked out by the compiler. The page is built on the Rust side for
  now: the parts that would let the program hold the page and the state (lists of structs
  given to Rust, kept fields that hold a struct, text read as a number while running,
  `include`) are not built yet. `crates/graph-html/html.graph` is the page's library in the
  book's notation. The page loads htmx from unpkg, so the browser needs network access.

## Layout

| Crate | Contains |
| --- | --- |
| `graph-syntax` | Rust tokens to the syntax tree; `src/book/` is the book's notation |
| `graph-compiler` | `src/book/`: the evaluator (sets, structs, lists, `for`, `match`, operators, the library), and `lower.rs`, what is left for run time. The prover (`facts.rs`) and the residual terms are shared with the code generator |
| `graph-codegen` | What is left for run time to Rust: stores, the types that run structs, `settle`, getters |
| `graph-macros` | `graph!` |
| `graph-runtime` | The `Graph` trait, `Vector` and `Map`, `Trap`, `Mismatch` |
| `graph-std` | The stores: the `Store` traits, `VecList`, a fixed pool, text, maps and sets |
| `graph` | Facade: the macro, the runtime types and `graph_std` |
| `graph-html` | A UI library: HTML primitives, a renderer, an htmx server |
| `htmx-demo` | The unit converter built on it |
| `cargo-graph` | `cargo graph …`: lints, pictures and the expansion of a program |

A user crate depends on `graph` and `graph-runtime` (generated code names `::graph_runtime`
and `::graph_std`).

## Tests

`cargo test --workspace`. In `crates/graph/tests/`: `book_core.rs`, `book_lists.rs`,
`book_ops.rs` and `book_units.rs` check the book claim by claim; `book_examples.rs` builds the
book's examples; `book_rust.rs` checks section 12 through `graph!`; `features.rs`,
`library.rs`, `spec18.rs` and `units.rs` check programs run from Rust.
`crates/graph-compiler/tests/spec.rs` checks error codes and what is left for run time. A
test of something not built yet is kept with `#[ignore = "not built: …"]`, and one that
waits for a question of `OPEN_QUESTIONS.md` names it.
