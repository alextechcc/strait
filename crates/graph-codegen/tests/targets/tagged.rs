//! Target for structs with an id of their own, `{ id }` (book, "Sameness and brands"):
//!
//! ```text
//! OnClick: { id, target: Str };
//! OnFocus: { id, target: Str };
//! OnKey:   { id, target: Str, key: Str };
//! Ev: OnClick | OnFocus | OnKey;
//! word: { e: Ev, value: match e {
//!     OnClick  => "click",
//!     k: OnKey => f"key {k.key}",
//!     _        => "other",
//! } };
//! word.build.visible: true;
//! Ev.build.visible: true;
//! aim: { c: OnClick, target: c.target };
//! aim.build.visible: true;
//! ```
//!
//! `{ id }` is `{ id: id }`: the field `id` is one value for every `OnClick` (a kind), so it
//! is a constant of the struct and is not stored: such a struct alone is a plain struct of
//! its other fields, and nothing is written for the id (no unit struct). A choice of structs
//! with ids of their own is an `enum` with one variant per struct, named as it, holding it:
//! `OnClick` and `OnFocus` have the same fields and stay two variants, since their ids differ.
//! The variant *is* the id.
//!
//! The `match` is one Rust `match`: the arm `k: OnKey` binds the alternative, and `k.key` is
//! its field.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use std::borrow::Cow;

#[derive(Clone, Default, Debug, PartialEq, Eq, Hash)]
pub struct OnClick {
    pub target: Cow<'static, str>,
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Hash)]
pub struct OnFocus {
    pub target: Cow<'static, str>,
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Hash)]
pub struct OnKey {
    pub key: Cow<'static, str>,
    pub target: Cow<'static, str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ev {
    OnClick(OnClick),
    OnFocus(OnFocus),
    OnKey(OnKey),
}

pub use word::{Word, WordInputs, WordOutputs};

mod word {
    use super::Ev;
    use core::cell::OnceCell;
    use core::convert::Infallible;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct WordInputs {
        pub e: Ev,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct WordOutputs {
        pub value: String,
    }

    #[derive(Clone, Debug)]
    pub struct Word {
        inputs: WordInputs,
        value: OnceCell<String>,
    }

    /// The `match`, one Rust `match`.
    fn value(e: &Ev) -> String {
        match e {
            Ev::OnClick(_) => String::from("click"),
            Ev::OnKey(k) => format!("key {}", k.key),
            Ev::OnFocus(_) => String::from("other"),
        }
    }

    impl Word {
        #[must_use]
        pub const fn new(inputs: WordInputs) -> Self {
            Self { inputs, value: OnceCell::new() }
        }

        pub const fn inputs(&self) -> &WordInputs {
            &self.inputs
        }

        pub fn update(&mut self, f: impl FnOnce(&mut WordInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.e != self.inputs.e {
                self.value.take();
            }
        }

        pub fn value(&self) -> &str {
            self.value.get_or_init(|| value(&self.inputs.e))
        }

        pub fn set_e(&mut self, v: impl Into<Ev>) {
            let v = v.into();
            self.update(|i| i.e = v)
        }

        #[must_use]
        pub fn to_outputs(&self) -> WordOutputs {
            WordOutputs { value: self.value().to_owned() }
        }
    }

    graph_runtime::impl_graph!(Word, WordInputs, WordOutputs, Infallible, ok, cells[value]);
}

pub use aim::{Aim, AimInputs, AimOutputs};

mod aim {
    use super::OnClick;
    use core::convert::Infallible;

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct AimInputs {
        pub c: OnClick,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct AimOutputs {
        pub target: String,
    }

    /// A struct with an id alone: the plain struct of its fields, the id not kept.
    #[derive(Clone, Debug)]
    pub struct Aim {
        inputs: AimInputs,
    }

    impl Aim {
        #[must_use]
        pub const fn new(inputs: AimInputs) -> Self {
            Self { inputs }
        }

        pub const fn inputs(&self) -> &AimInputs {
            &self.inputs
        }

        pub fn update(&mut self, f: impl FnOnce(&mut AimInputs)) {
            f(&mut self.inputs);
        }

        /// `c.target`: lent, nothing to keep.
        pub fn target(&self) -> &str {
            &self.inputs.c.target
        }

        pub fn set_c(&mut self, v: impl Into<OnClick>) {
            let v = v.into();
            self.update(|i| i.c = v)
        }

        #[must_use]
        pub fn to_outputs(&self) -> AimOutputs {
            AimOutputs { target: self.target().to_owned() }
        }
    }

    graph_runtime::impl_graph!(Aim, AimInputs, AimOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

/// `crates/graph/tests/tag_structs_rust.rs`, the same scenarios on the generated code.
#[test]
fn same_shaped_alternatives_stay_two_variants() {
    let click = Ev::OnClick(OnClick { target: "panel".into() });
    let focus = Ev::OnFocus(OnFocus { target: "panel".into() });
    assert_ne!(click, focus);
}

#[test]
fn the_match_picks_the_arm() {
    let mut w = Word::new(WordInputs { e: Ev::OnClick(OnClick { target: "panel".into() }) });
    assert_eq!(w.value(), "click");
    w.set_e(Ev::OnKey(OnKey { target: "panel".into(), key: "x".into() }));
    assert_eq!(w.value(), "key x");
    w.set_e(Ev::OnFocus(OnFocus { target: "panel".into() }));
    assert_eq!(w.value(), "other");
}

#[test]
fn a_tagged_struct_alone_is_a_struct() {
    let a = Aim::new(AimInputs { c: OnClick { target: "panel".into() } });
    assert_eq!(a.target(), "panel");
    assert_eq!(a.to_outputs(), AimOutputs { target: "panel".into() });
}
