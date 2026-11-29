//! Target for an export that takes every kind of input a form has (the web REPL's
//! `inputs` example, `crates/graph-web/examples/inputs.graph`): a number in a range, a text a
//! regex narrows, a text or nothing, a choice of ids, a choice of structs, a map whose keys
//! arrive with it, a Bool and a short list of structs. The program is `PROGRAM` below.
//!
//! - **Each input is of its set's Rust type, and only its set's test is left to its `new`.**
//!   `number: Int32: > 0` is `Number(i32)` (`1..`); `code: Str: r"[A-Z]{3}"` is `Code(String)`,
//!   whose test is the regex written out as a slice pattern over the bytes (three capitals and
//!   nothing else: what the regex means from the first character to the last), not a regex
//!   engine; `items: [Item; <= 4]` is `Items(VecList<Item>)`, testing its length and each
//!   line's `qty: >= 1` in one pass, as `members.rs`' `Comments` tests its members. `note:
//!   Str | None` is an `Option<String>`, `size` an `enum` of the two ids, `shape` an `enum` of
//!   the two structs, `prices` a `HashMap` (its keys arrive while the program runs; rule
//!   12). `Order` then tests nothing: `new` cannot fail.
//! - **A struct's known field is an associated `const`** (`Circle::KIND`), stored nowhere.
//! - **Exact, in the narrowest of `i32`, `i64` and `i128` that holds the value** (README,
//!   "Conventions", 4). `count` is in `0..=4`: an `i32`. `pieces` sums at most four `qty`s,
//!   each in `1..=i32::MAX`: at most `4 * (2^31 - 1)`, past `i32`, an `i64`. `cost` sums at
//!   most four `qty * price`s, each within `±2^62`: up to `±2^64`, past `i64`, so an `i128`,
//!   each product made in `i64` (exact) and widened once.
//! - **A cell only for what costs.** `label` and `slip` make a text, and `cost` looks each
//!   line up in a map (hashing the name): one `OnceCell` each. `pieces` walks at most four
//!   numbers (the list's length is bounded by its set), `area` is three float operations and
//!   `post` one of four known texts (a `&'static str`): worked out at each read, no cell.
//! - `area`'s `3.14159` is the program's literal (exact in the language, the same `f64` once
//!   it meets a float), not `PI`; written by hand, clippy's `approx_constant` would ask about
//!   it, which a macro's expansion is not linted for.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use graph_runtime::Refusal;
use std::borrow::Cow;
use std::collections::HashMap;

/// The program this is the target of.
pub const PROGRAM: &str = r##"Small: id;
Large: id;
Item: { name: Str, qty: Int32: >= 1 };
Circle: { kind: "circle", r: F64 };
Square: { kind: "square", side: F64 };
Prices: { k: v for [k, v] in [[Str, Int32]; _] };
number: Int32: > 0;
code:   Str: r"[A-Z]{3}";  // three capital letters
note:   Str | None;        // a text, or nothing
size:   Small | Large;
shape:  Circle | Square;
prices: Prices: {};
rush:   Bool;
items:  [Item; <= 4];  // up to four lines
Order: {
    count: items.len,
    label: f"{code} x{count}",
    pieces: match [one.qty for one in items] { [] => 0, qs => qs.sum },
    cost: match [
        one.qty * match (get: { from: prices, at: one.name }).value {
            Missing => 0,
            p       => p,
        }
        for one in items
    ] { [] => 0, cs => cs.sum },
    area: match shape { c: Circle => c.r * c.r * 3.14159, s: Square => s.side * s.side },
    post: match size {
        Large => match rush { true => "freight, express", false => "freight" },
        Small => match rush { true => "post, express", false => "post" },
    },
    slip: match note { None => f"#{number}", words: Str => f"#{number}: {words}" },
};
Order.build.visible: true;
"##;

/// `Item`: a line of the order. Its `qty: >= 1` is tested by the list that holds it
/// ([`Items`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    pub name: Cow<'static, str>,
    pub qty: i32,
}

/// `Circle: { kind: "circle", r: F64 }`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Circle {
    pub r: f64,
}
impl Circle {
    /// `kind`, the same for every `Circle`.
    pub const KIND: &'static str = "circle";
}

/// `Square: { kind: "square", side: F64 }`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Square {
    pub side: f64,
}
impl Square {
    /// `kind`, the same for every `Square`.
    pub const KIND: &'static str = "square";
}

/// `Prices`: a price for each name, the names arriving with the value.
pub type Prices = HashMap<String, i32>;

/// `size`: `Small | Large`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    Small,
    Large,
}

/// `shape`: `Circle | Square`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Circle(Circle),
    Square(Square),
}

/// `number`: `Int32: > 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Number(i32);
impl Number {
    /// A value is refused when it is not in `Int32: > 0`.
    pub const REFUSAL: Refusal = Refusal::new("number", "", "`x > 0` does not hold", 7, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not above 0.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        match v {
            1.. => Ok(Self(v)),
            _ => Err(Self::REFUSAL),
        }
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// `code`: `Str: r"[A-Z]{3}"`, three capital letters.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Code(String);
impl Code {
    /// A text is refused when it is not three capital letters.
    pub const REFUSAL: Refusal = Refusal::new("code", "", "`x is r\"[A-Z]{3}\"` does not hold", 8, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not three of `A` to `Z`.
    pub fn new(v: String) -> Result<Self, Refusal> {
        if matches!(v.as_bytes(), [b'A'..=b'Z', b'A'..=b'Z', b'A'..=b'Z']) {
            Ok(Self(v))
        } else {
            Err(Self::REFUSAL)
        }
    }
    /// The text.
    pub fn get(&self) -> &str {
        &self.0
    }
    /// The text, given back.
    pub fn into_inner(self) -> String {
        self.0
    }
}

/// `items`: `[Item; <= 4]`, each line's `qty` at least 1.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Items(graph_std::VecList<Item>);
impl Items {
    /// A list is refused when it has more than four lines, or a line's `qty` is below 1.
    pub const REFUSAL: Refusal = Refusal::new("items", "", "not in `[Item; <= 4]`", 14, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` has more than four members, or one's `qty` is below 1.
    pub fn new(v: graph_std::VecList<Item>) -> Result<Self, Refusal> {
        if v.len() <= 4 && v.iter().all(|i| i.qty >= 1) {
            Ok(Self(v))
        } else {
            Err(Self::REFUSAL)
        }
    }
    /// The list.
    pub const fn get(&self) -> &graph_std::VecList<Item> {
        &self.0
    }
    /// The list, given back.
    pub fn into_inner(self) -> graph_std::VecList<Item> {
        self.0
    }
}

pub use order::{Order, OrderInputs, OrderOutputs};

mod order {
    use super::{Code, Items, Number, Prices, Shape, Size};
    use core::cell::OnceCell;
    use core::convert::Infallible;

    #[derive(Clone, Debug, PartialEq)]
    pub struct OrderInputs {
        pub number: Number,
        pub code: Code,
        pub note: Option<String>,
        pub size: Size,
        pub shape: Shape,
        pub prices: Prices,
        pub rush: bool,
        pub items: Items,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct OrderOutputs {
        pub count: i32,
        pub label: String,
        pub pieces: i64,
        pub cost: i128,
        pub area: f64,
        pub post: &'static str,
        pub slip: String,
    }

    #[derive(Clone, Debug)]
    pub struct Order {
        inputs: OrderInputs,
        label: OnceCell<String>,
        cost: OnceCell<i128>,
        slip: OnceCell<String>,
    }

    impl Order {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub const fn new(inputs: OrderInputs) -> Self {
            Self { inputs, label: OnceCell::new(), cost: OnceCell::new(), slip: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &OrderInputs {
            &self.inputs
        }

        /// Changes the inputs at once: what reads an input that changed is forgotten, and
        /// worked out again when it is read.
        pub fn update(&mut self, f: impl FnOnce(&mut OrderInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.items != self.inputs.items {
                self.label.take();
                self.cost.take();
            }
            if old.code != self.inputs.code {
                self.label.take();
            }
            if old.prices != self.inputs.prices {
                self.cost.take();
            }
            if old.note != self.inputs.note || old.number != self.inputs.number {
                self.slip.take();
            }
        }

        /// `items.len`: at most 4.
        pub fn count(&self) -> i32 {
            self.inputs.items.get().len() as i32
        }

        /// `f"{code} x{count}"`.
        pub fn label(&self) -> &str {
            self.label.get_or_init(|| format!("{} x{}", self.inputs.code.get(), self.count()))
        }

        /// The `qty`s summed (0 for no lines: the empty sum).
        pub fn pieces(&self) -> i64 {
            self.inputs.items.get().iter().map(|i| i64::from(i.qty)).sum()
        }

        /// Each line at its price, a name with no price costing nothing, summed.
        pub fn cost(&self) -> i128 {
            *self.cost.get_or_init(|| {
                let prices = &self.inputs.prices;
                self.inputs
                    .items
                    .get()
                    .iter()
                    .map(|i| i128::from(i64::from(i.qty) * i64::from(prices.get(&*i.name).copied().unwrap_or(0))))
                    .sum()
            })
        }

        pub fn area(&self) -> f64 {
            match self.inputs.shape {
                Shape::Circle(c) => c.r * c.r * 3.14159,
                Shape::Square(s) => s.side * s.side,
            }
        }

        pub const fn post(&self) -> &'static str {
            match (self.inputs.size, self.inputs.rush) {
                (Size::Large, true) => "freight, express",
                (Size::Large, false) => "freight",
                (Size::Small, true) => "post, express",
                (Size::Small, false) => "post",
            }
        }

        /// `#number`, then the note if there is one.
        pub fn slip(&self) -> &str {
            self.slip.get_or_init(|| {
                let number = self.inputs.number.get();
                match &self.inputs.note {
                    None => format!("#{number}"),
                    Some(words) => format!("#{number}: {words}"),
                }
            })
        }

        /// `update(|i| i.number = v)`.
        pub fn set_number(&mut self, v: Number) {
            self.update(|i| i.number = v);
        }
        /// `update(|i| i.code = v)`.
        pub fn set_code(&mut self, v: Code) {
            self.update(|i| i.code = v);
        }
        /// `update(|i| i.note = v)`.
        pub fn set_note(&mut self, v: impl Into<Option<String>>) {
            let v = v.into();
            self.update(|i| i.note = v);
        }
        /// `update(|i| i.size = v)`.
        pub fn set_size(&mut self, v: Size) {
            self.update(|i| i.size = v);
        }
        /// `update(|i| i.shape = v)`.
        pub fn set_shape(&mut self, v: Shape) {
            self.update(|i| i.shape = v);
        }
        /// `update(|i| i.prices = v)`.
        pub fn set_prices(&mut self, v: Prices) {
            self.update(|i| i.prices = v);
        }
        /// `update(|i| i.rush = v)`.
        pub fn set_rush(&mut self, v: bool) {
            self.update(|i| i.rush = v);
        }
        /// `update(|i| i.items = v)`.
        pub fn set_items(&mut self, v: Items) {
            self.update(|i| i.items = v);
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> OrderOutputs {
            OrderOutputs {
                count: self.count(),
                label: self.label().to_owned(),
                pieces: self.pieces(),
                cost: self.cost(),
                area: self.area(),
                post: self.post(),
                slip: self.slip().to_owned(),
            }
        }
    }
    graph_runtime::impl_graph!(Order, OrderInputs, OrderOutputs, Infallible, ok, cells [label, cost, slip]);
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod scenarios {
    use super::*;

    /// One order: its inputs as Rust gives them, and as statements the evaluator adds to the
    /// program (a second statement about a name narrows it to that value).
    struct Case {
        number: i32,
        code: &'static str,
        note: Option<&'static str>,
        size: Size,
        shape: Shape,
        prices: &'static [(&'static str, i32)],
        rush: bool,
        items: &'static [(&'static str, i32)],
    }

    impl Case {
        fn facts(&self) -> String {
            let note = match self.note {
                None => "None".to_string(),
                Some(n) => format!("{n:?}"),
            };
            let size = match self.size {
                Size::Small => "Small",
                Size::Large => "Large",
            };
            let shape = match self.shape {
                Shape::Circle(c) => format!("Circle: {{ r: {} }}", graph_std::text::repr_f64(c.r)),
                Shape::Square(s) => format!("Square: {{ side: {} }}", graph_std::text::repr_f64(s.side)),
            };
            let prices: Vec<String> = self.prices.iter().map(|(k, v)| format!("{k}: {v}")).collect();
            let items: Vec<String> = self.items.iter().map(|(n, q)| format!("{{ name: {n:?}, qty: {q} }}")).collect();
            format!(
                "number: {};\ncode: {:?};\nnote: {note};\nsize: {size};\nshape: {shape};\nprices: {{ {} }};\nrush: {};\nitems: [{}];\n",
                self.number,
                self.code,
                prices.join(", "),
                self.rush,
                items.join(", ")
            )
        }

        /// The struct Rust makes for the case, or the first refusal at the door.
        fn rust(&self) -> Result<Order, Refusal> {
            let items = self.items.iter().map(|(n, q)| Item { name: Cow::Borrowed(n), qty: *q }).collect::<Vec<_>>();
            Ok(Order::new(OrderInputs {
                number: Number::new(self.number)?,
                code: Code::new(self.code.to_string())?,
                note: self.note.map(str::to_string),
                size: self.size,
                shape: self.shape,
                prices: self.prices.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
                rush: self.rush,
                items: Items::new(items.into())?,
            }))
        }
    }

    fn evaluated(facts: &str, field: &str) -> Result<String, String> {
        let src = format!("{PROGRAM}{facts}");
        let p = graph_compiler::Source::text(&src).evaluate().map_err(|e| e.to_string())?;
        p.show(&format!("Order.{field}")).map_err(|e| e.to_string())
    }

    fn shown(g: &Order) -> [(&'static str, String); 7] {
        [
            ("count", g.count().to_string()),
            ("label", format!("{:?}", g.label())),
            ("pieces", g.pieces().to_string()),
            ("cost", g.cost().to_string()),
            ("area", graph_std::text::repr_f64(g.area())),
            ("post", format!("{:?}", g.post())),
            ("slip", format!("{:?}", g.slip())),
        ]
    }

    const TEA: &[(&str, i32)] = &[("tea", 3), ("jam", 4)];

    fn cases() -> Vec<Case> {
        let circle = Shape::Circle(Circle { r: 2.5 });
        let square = Shape::Square(Square { side: 1.5 });
        let base = || Case {
            number: 7,
            code: "ABC",
            note: None,
            size: Size::Small,
            shape: circle,
            prices: TEA,
            rush: false,
            items: &[("tea", 2), ("bun", 5)],
        };
        vec![
            base(),
            Case { note: Some("leave at the door"), size: Size::Large, rush: true, shape: square, ..base() },
            Case { items: &[], prices: &[], ..base() },
            Case { items: &[("jam", 2147483647), ("jam", 2147483647), ("tea", 1), ("x", 9)], ..base() },
            Case { prices: &[("tea", -2147483648)], items: &[("tea", 2147483647); 4], ..base() },
            Case { size: Size::Large, number: 2147483647, ..base() },
            // refused at the door
            Case { number: 0, ..base() },
            Case { code: "AB", ..base() },
            Case { code: "abc", ..base() },
            Case { code: "ABCD", ..base() },
            Case { items: &[("tea", 0)], ..base() },
            Case { items: &[("a", 1); 5], ..base() },
        ]
    }

    /// The Rust and the evaluator agree on every output, and refuse the same inputs.
    #[test]
    fn the_target_and_the_evaluator_agree() {
        for case in cases() {
            let facts = case.facts();
            match case.rust() {
                Ok(g) => {
                    for (field, rust) in shown(&g) {
                        let ev = evaluated(&facts, field).unwrap_or_else(|e| panic!("{field}: {e}\n{facts}"));
                        assert_eq!(rust, ev, "{field}\n{facts}");
                    }
                    let o = g.to_outputs();
                    assert_eq!((o.count, o.label.as_str(), o.post), (g.count(), g.label(), g.post()));
                }
                Err(r) => {
                    // (refused for what it is given, not for a program that is not well formed)
                    let ev = evaluated(&facts, "slip");
                    assert!(
                        ev.as_ref().is_err_and(|e| !e.contains("E-SYNTAX") && !e.contains("E-UNSUPPORTED")),
                        "Rust refused ({r:?}), the evaluator gave {ev:?}\n{facts}"
                    );
                }
            }
        }
    }

    /// A changed input forgets only the cells that read it.
    #[test]
    fn a_changed_input_forgets_only_what_reads_it() {
        let mut g = cases().swap_remove(0).rust().unwrap();
        assert_eq!((g.label(), g.cost(), g.slip()), ("ABC x2", 6, "#7"));
        g.set_note(Some("fragile".to_string()));
        assert_eq!(g.slip(), "#7: fragile");
        let mut prices = g.inputs().prices.clone();
        prices.insert("bun".into(), 10);
        g.set_prices(prices);
        assert_eq!((g.label(), g.cost()), ("ABC x2", 56));
        g.set_code(Code::new("XYZ".into()).unwrap());
        assert_eq!(g.label(), "XYZ x2");
        assert_eq!(g.pieces(), 7);
    }
}
