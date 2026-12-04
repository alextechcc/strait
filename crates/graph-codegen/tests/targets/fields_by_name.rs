//! Target for reading a field by a name worked out and an entry of a map (book, Data
//! structures: "Reading a field by its name"; OPEN_QUESTIONS 159):
//!
//! ```text
//! Point:  { x: Int32, y: Int32, z: Int32 };
//! Prices[k: Str]: Int32;
//! pick: {
//!     k: "x" | "y" | "z",
//!     p: Point,
//!     v: p.fields[k],
//!     w: p.fields["y"],
//!     flat: { fields[n for n in ["x", "z"]]: p.fields[n] },
//!     prices: Prices,
//!     item: Str,
//!     price: prices[item] or -1,
//! };
//! pick.build.visible: true;
//! ```
//!
//! A name known when compiling is the field (`w` is `p.y`); a name chosen as the program
//! runs from some texts is a `match` on the text; fields written by a walk are a plain struct
//! of those fields. A map's entry is read with `or`: one `HashMap::get`.

use core::cell::OnceCell;
use core::convert::Infallible;
use graph_runtime::Refusal;
use std::collections::HashMap;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// `k`: one of "x", "y", "z"; `new` tests it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct K(String);
impl K {
    /// A value is refused when it is not in `k`.
    pub const REFUSAL: Refusal = Refusal::new("k", "", "not in `k`", 4, 4);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `k`.
    pub fn new(v: String) -> Result<Self, Refusal> {
        if matches!(v.as_str(), "x" | "y" | "z") { Ok(Self(v)) } else { Err(Self::REFUSAL) }
    }
    /// The value.
    pub const fn get(&self) -> &String {
        &self.0
    }
    /// The value, given back.
    pub fn into_inner(self) -> String {
        self.0
    }
}

/// `Prices`: a price for each name, the names arriving with the value.
pub type Prices = HashMap<String, i32>;

/// `flat`: the fields `x` and `z` of `p`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PickFlat {
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Debug)]
pub struct Pick {
    inputs: PickInputs,
    price: OnceCell<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PickInputs {
    pub p: Point,
    pub prices: Prices,
    pub item: String,
    pub k: K,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PickOutputs {
    pub v: i32,
    pub w: i32,
    pub flat: PickFlat,
    pub price: i32,
}

impl Pick {
    #[must_use]
    pub const fn new(inputs: PickInputs) -> Self {
        Self { inputs, price: OnceCell::new() }
    }
    pub const fn inputs(&self) -> &PickInputs {
        &self.inputs
    }
    pub fn update(&mut self, f: impl FnOnce(&mut PickInputs)) {
        let old = self.inputs.clone();
        f(&mut self.inputs);
        if old.prices != self.inputs.prices || old.item != self.inputs.item {
            self.price.take();
        }
    }
    /// `p[k]`: the field `k` names.
    pub fn v(&self) -> i32 {
        let p = &self.inputs.p;
        match self.inputs.k.0.as_str() {
            "x" => p.x,
            "y" => p.y,
            _ => p.z, // `K` holds only "x", "y" and "z"
        }
    }
    /// `p["y"]`.
    pub const fn w(&self) -> i32 {
        self.inputs.p.y
    }
    pub const fn flat(&self) -> PickFlat {
        PickFlat { x: self.inputs.p.x, z: self.inputs.p.z }
    }
    pub fn price(&self) -> i32 {
        *self.price.get_or_init(|| self.inputs.prices.get(&self.inputs.item).copied().unwrap_or(-1))
    }
    #[must_use]
    pub fn to_outputs(&self) -> PickOutputs {
        PickOutputs { v: self.v(), w: self.w(), flat: self.flat(), price: self.price() }
    }
}
graph_runtime::impl_graph!(Pick, PickInputs, PickOutputs, Infallible, ok);

// ---------------------------------------------------------------- the scenarios

#[test]
fn a_field_is_read_by_the_name_held_in_k() {
    let prices: Prices = [("tea".to_string(), 3)].into_iter().collect();
    let mut g = Pick::new(PickInputs {
        p: Point { x: 1, y: 2, z: 3 },
        prices,
        item: "tea".into(),
        k: K::new("x".into()).unwrap(),
    });
    assert_eq!(g.v(), 1);
    assert_eq!(g.w(), 2);
    assert_eq!(g.flat(), PickFlat { x: 1, z: 3 });
    assert_eq!(g.price(), 3);
    g.update(|i| i.k = K::new("z".into()).unwrap());
    assert_eq!(g.v(), 3);
    g.update(|i| i.item = "milk".into());
    assert_eq!(g.price(), -1);
    assert!(K::new("q".into()).is_err());
}
