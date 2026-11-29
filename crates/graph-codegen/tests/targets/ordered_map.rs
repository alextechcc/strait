//! Target for an ordered map (book, The library: "Values by key, in order"), with pairs
//! that arrive while the program runs:
//!
//! ```text
//! items: [[Str, Int32]; _];  // a name and a price, in the order they were added
//! item:  Str;
//! menu:  OrderedMap: { pairs: items };
//! till: {
//!     names: menu.keys,
//!     count: menu.values.len,
//!     first: match menu.values { [v, .._] => v, [] => 0 },
//!     price: match menu.at {
//!         NotUnique => -2,
//!         found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
//!     },
//! };
//! till.build.visible: true;
//! ```
//!
//! The pairs are kept once, as Rust gives them: a `Vec` of `(key, value)`. `keys`, the
//! length of `values` and its first member are read off that `Vec`; the list `values` is
//! never made, since no listed field needs it whole. `at` is a `HashMap` built in one pass
//! on its first read and kept, or `None` when a key comes with two values (`NotUnique`); a
//! key given twice with one value is one entry. `get` is one `HashMap::get`.

use core::cell::OnceCell;
use core::convert::Infallible;
use graph_std::VecList;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Till {
    inputs: TillInputs,
    names: OnceCell<VecList<String>>,
    at: OnceCell<Option<HashMap<String, i32>>>,
    price: OnceCell<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct TillInputs {
    pub menu_pairs: VecList<(String, i32)>,
    pub item: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TillOutputs {
    pub names: VecList<String>,
    pub count: i64,
    pub first: i32,
    pub price: i32,
}

/// `menu.at`: the value of each key, or `None` (`NotUnique`) when a key comes with two
/// values.
fn at(pairs: &[(String, i32)]) -> Option<HashMap<String, i32>> {
    let mut at = HashMap::with_capacity(pairs.len());
    for (k, v) in pairs {
        match at.get(k) {
            Some(was) if was != v => return None,
            Some(_) => {}
            None => {
                at.insert(k.clone(), *v);
            }
        }
    }
    Some(at)
}

impl Till {
    #[must_use]
    pub const fn new(inputs: TillInputs) -> Self {
        Self { inputs, names: OnceCell::new(), at: OnceCell::new(), price: OnceCell::new() }
    }
    pub const fn inputs(&self) -> &TillInputs {
        &self.inputs
    }
    pub fn update(&mut self, f: impl FnOnce(&mut TillInputs)) {
        let old = self.inputs.clone();
        f(&mut self.inputs);
        if old.menu_pairs != self.inputs.menu_pairs {
            self.names.take();
            self.at.take();
            self.price.take();
        }
        if old.item != self.inputs.item {
            self.price.take();
        }
    }
    /// `menu.keys`.
    pub fn names(&self) -> &VecList<String> {
        self.names.get_or_init(|| {
            VecList::from_vec(self.inputs.menu_pairs.iter().map(|(k, _)| k.clone()).collect())
        })
    }
    /// `menu.values.len`.
    pub fn count(&self) -> i64 {
        self.inputs.menu_pairs.len() as i64
    }
    /// The value added first, or 0.
    pub fn first(&self) -> i32 {
        self.inputs.menu_pairs.as_slice().first().map_or(0, |(_, v)| *v)
    }
    fn at(&self) -> Option<&HashMap<String, i32>> {
        self.at.get_or_init(|| at(self.inputs.menu_pairs.as_slice())).as_ref()
    }
    pub fn price(&self) -> i32 {
        *self.price.get_or_init(|| match self.at() {
            None => -2,
            Some(at) => at.get(&self.inputs.item).copied().unwrap_or(-1),
        })
    }
    pub fn set_menu_pairs(&mut self, v: impl Into<VecList<(String, i32)>>) {
        let v = v.into();
        self.update(|i| i.menu_pairs = v);
    }
    pub fn set_item(&mut self, v: impl Into<String>) {
        let v = v.into();
        self.update(|i| i.item = v);
    }
    #[must_use]
    pub fn to_outputs(&self) -> TillOutputs {
        TillOutputs { names: self.names().clone(), count: self.count(), first: self.first(), price: self.price() }
    }
}
graph_runtime::impl_graph!(Till, TillInputs, TillOutputs, Infallible, ok, cells [names, at, price]);

// ---------------------------------------------------------------- the scenarios

fn pairs(ps: &[(&str, i32)]) -> VecList<(String, i32)> {
    VecList::from_vec(ps.iter().map(|(k, v)| (k.to_string(), *v)).collect())
}

#[test]
fn the_keys_keep_the_order_they_were_added_in() {
    let mut g = Till::new(TillInputs { menu_pairs: pairs(&[("tea", 3), ("milk", 2), ("bun", 5)]), item: "milk".into() });
    assert_eq!(g.names().as_slice(), ["tea", "milk", "bun"]);
    assert_eq!(g.count(), 3);
    assert_eq!(g.first(), 3);
    assert_eq!(g.price(), 2);
    g.set_item("jam");
    assert_eq!(g.price(), -1); // Missing
    g.set_menu_pairs(pairs(&[("jam", 4), ("tea", 3), ("jam", 4)]));
    assert_eq!(g.names().as_slice(), ["jam", "tea", "jam"]);
    assert_eq!(g.price(), 4); // one key twice with one value: one entry
    g.set_menu_pairs(pairs(&[("jam", 4), ("jam", 1)]));
    assert_eq!(g.price(), -2); // NotUnique
    g.set_menu_pairs(pairs(&[]));
    assert_eq!((g.count(), g.first(), g.price()), (0, 0, -1));
}
