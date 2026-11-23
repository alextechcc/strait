# graph-ui: `Interface`

A Rust type says what its editor is (`Ui`) and reads and writes its values as JSON. The
notebook's Inputs pane (`crates/graph-web`) is one renderer over `Ui`.

```rust
pub trait Interface: Sized {
    fn interface() -> Ui;
    fn to_json(&self) -> Json;
    fn from_json(v: &Json) -> Result<Self, Error>;   // refuses what is not of the type, and says where
}
```

Implemented for `()`, `bool`, every integer (with its real bounds), `f32`/`f64` (`NaN`,
`inf`, `-inf` by name), `char`, `String`, `Box<str>`, `Box<T>`, `Option<T>`, `Vec<T>`,
`[T; N]`, tuples to 8, `HashMap`/`BTreeMap`, `HashSet`/`BTreeSet`, and with the feature
`num` `Ratio<i32/i64/i128>`, `BigRational`, `BigInt`. `#[derive(Interface)]` does structs
and enums. The JSON form of each kind is with `Ui` (`src/ui.rs`).

`#[runner]` on `impl App { fn run(&mut self, …inputs) -> Out }` writes `Runner` for `App`:
the parameters are the inputs, by name. `serve::<App>(stdin, stdout)` answers a line of JSON
a request (`describe`, `run`, `reset`, `restore`; `src/runner.rs`).

The crate has no dependencies (its own small `Json`), so a crate that only runs a runner
builds quickly. Not done: a type that holds itself (`interface()` would not end),
`NonZero*`, field attributes.

Design: the runner cell of the notebook, of which this is the first part, is not built yet.
