//! Targets for a list with no member twice (OPEN_QUESTIONS 88: the library's `is_unique`):
//!
//! ```text
//! Users:   { ids: [Int32; _], ids.is_unique: true, count: ids.len };
//! Tags:    Checked: { names: [Str; _], valid_if: names.is_unique, count: names.len };
//! Samples: { xs: [F64; _], xs.is_unique: true, count: xs.len };
//! Users.build.visible: true; Tags.build.visible: true; Samples.build.visible: true;
//! ```
//!
//! `is_unique` is written in the prelude: each member compared with `==` to the members after
//! it. Rust says the same thing with what Rust has: members that are `Hash` (whole numbers,
//! texts) go into a `HashSet` that stops at the first one already in it; floats are not
//! `Hash`, so they are sorted by `total_cmp` and each compared with the next with `==`
//! (members `==` to each other are then side by side: `-0.0` beside `0.0`, and a `NaN` is
//! never `==` to anything, as in the language).
//!
//! The test reads one input, the list, so it is a condition of the struct (`new` and `update`
//! refuse a list with a repeat, naming the struct and the list), and it reads the list where
//! it is, borrowed: a check does not copy the `Vec`. The `Checked` form refuses the same lists;
//! its refusal says that `valid_if` would be empty.

#![allow(unused_imports)]

use graph_runtime::Refusal;

pub use samples::{Samples, SamplesInputs, SamplesOutputs};
pub use tags::{Tags, TagsInputs, TagsOutputs};
pub use users::{Users, UsersInputs, UsersOutputs};

// ================================================================ Users: whole numbers

mod users {
    use super::Refusal;

    #[derive(Clone, Debug)]
    pub struct Users {
        inputs: UsersInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct UsersInputs {
        pub ids: graph_std::VecList<i32>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct UsersOutputs {
        pub count: i64,
    }

    /// `ids.is_unique`: no id is there twice.
    fn condition(ids: &[i32]) -> bool {
        let mut seen = std::collections::HashSet::with_capacity(ids.len());
        ids.iter().all(|x| seen.insert(x))
    }

    impl Users {
        /// `ids.is_unique: true` does not hold.
        pub const CONDITION_1_28: Refusal =
            Refusal::new("Users", "ids", "`ids.is_unique: true` does not hold", 1, 28);

        /// # Errors
        ///
        /// [`Self::CONDITION_1_28`] when an id is there twice.
        pub fn new(inputs: UsersInputs) -> Result<Self, Refusal> {
            if !condition(inputs.ids.as_slice()) {
                return Err(Self::CONDITION_1_28);
            }
            Ok(Self { inputs })
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &UsersInputs {
            &self.inputs
        }
        /// Changes the inputs at once, tested on what `f` leaves; refused, nothing changes.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_1_28`] when an id is there twice.
        pub fn update(&mut self, f: impl FnOnce(&mut UsersInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs.clone();
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }
        /// `update(|i| i.ids = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_1_28`] when an id is there twice; the struct keeps the old `ids`.
        pub fn set_ids(&mut self, v: impl Into<graph_std::VecList<i32>>) -> Result<(), Refusal> {
            let v = v.into();
            self.update(|i| i.ids = v)
        }
        pub fn count(&self) -> i64 {
            self.inputs.ids.len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> UsersOutputs {
            UsersOutputs { count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Users, UsersInputs, UsersOutputs, Refusal, result);
}

// ================================================================ Tags: texts, the `Checked` form

mod tags {
    use super::Refusal;

    #[derive(Clone, Debug)]
    pub struct Tags {
        inputs: TagsInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct TagsInputs {
        pub names: graph_std::VecList<String>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct TagsOutputs {
        pub count: i64,
    }

    /// `names.is_unique`: no name is there twice.
    fn condition(names: &[String]) -> bool {
        let mut seen = std::collections::HashSet::with_capacity(names.len());
        names.iter().all(|x| seen.insert(x))
    }

    impl Tags {
        /// `valid_if`, known when compiling (it is `true` for every `Tags` there is).
        pub const VALID_IF: bool = true;
        /// `valid_if` is empty: `names.is_unique` does not hold.
        pub const VALID_IF_EMPTY: Refusal =
            Refusal::new("Tags", "names", "`valid_if` is empty: `names.is_unique` does not hold", 2, 37);

        /// # Errors
        ///
        /// [`Self::VALID_IF_EMPTY`] when a name is there twice.
        pub fn new(inputs: TagsInputs) -> Result<Self, Refusal> {
            if !condition(inputs.names.as_slice()) {
                return Err(Self::VALID_IF_EMPTY);
            }
            Ok(Self { inputs })
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &TagsInputs {
            &self.inputs
        }
        /// Changes the inputs at once, tested on what `f` leaves; refused, nothing changes.
        ///
        /// # Errors
        ///
        /// [`Self::VALID_IF_EMPTY`] when a name is there twice.
        pub fn update(&mut self, f: impl FnOnce(&mut TagsInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs.clone();
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }
        /// `update(|i| i.names = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::VALID_IF_EMPTY`] when a name is there twice; the struct keeps the old `names`.
        pub fn set_names(&mut self, v: impl Into<graph_std::VecList<String>>) -> Result<(), Refusal> {
            let v = v.into();
            self.update(|i| i.names = v)
        }
        pub const fn valid_if(&self) -> bool {
            Self::VALID_IF
        }
        pub fn count(&self) -> i64 {
            self.inputs.names.len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> TagsOutputs {
            TagsOutputs { count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Tags, TagsInputs, TagsOutputs, Refusal, result);
}

// ================================================================ Samples: floats, sorted

mod samples {
    use super::Refusal;

    #[derive(Clone, Debug)]
    pub struct Samples {
        inputs: SamplesInputs,
    }
    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct SamplesInputs {
        pub xs: graph_std::VecList<f64>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SamplesOutputs {
        pub count: i64,
    }

    /// `xs.is_unique`: no two members are `==`. Sorted by `total_cmp`, members `==` to each
    /// other are side by side.
    fn condition(xs: &[f64]) -> bool {
        let mut sorted: Vec<f64> = xs.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        sorted.windows(2).all(|w| w[0] != w[1])
    }

    impl Samples {
        /// `xs.is_unique: true` does not hold.
        pub const CONDITION_3_29: Refusal =
            Refusal::new("Samples", "xs", "`xs.is_unique: true` does not hold", 3, 29);

        /// # Errors
        ///
        /// [`Self::CONDITION_3_29`] when two members are `==`.
        pub fn new(inputs: SamplesInputs) -> Result<Self, Refusal> {
            if !condition(inputs.xs.as_slice()) {
                return Err(Self::CONDITION_3_29);
            }
            Ok(Self { inputs })
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &SamplesInputs {
            &self.inputs
        }
        /// Changes the inputs at once, tested on what `f` leaves; refused, nothing changes.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_3_29`] when two members are `==`.
        pub fn update(&mut self, f: impl FnOnce(&mut SamplesInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs.clone();
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }
        /// `update(|i| i.xs = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_3_29`] when two members are `==`; the struct keeps the old `xs`.
        pub fn set_xs(&mut self, v: impl Into<graph_std::VecList<f64>>) -> Result<(), Refusal> {
            let v = v.into();
            self.update(|i| i.xs = v)
        }
        pub fn count(&self) -> i64 {
            self.inputs.xs.len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> SamplesOutputs {
            SamplesOutputs { count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Samples, SamplesInputs, SamplesOutputs, Refusal, result);
}

// ---------------------------------------------------------------- the scenarios

fn ids(v: &[i32]) -> graph_std::VecList<i32> {
    v.to_vec().into()
}

#[test]
fn a_list_with_a_repeat_is_refused_naming_the_list() {
    let mut u = Users::new(UsersInputs { ids: ids(&[3, 1, 2]) }).unwrap();
    assert_eq!(u.count(), 3);
    let e = Users::new(UsersInputs { ids: ids(&[3, 1, 3]) }).unwrap_err();
    assert_eq!((e.set, e.inputs), ("Users", "ids"));
    assert_eq!(e, Users::CONDITION_1_28);
    // refused, nothing changes
    assert_eq!(u.set_ids(ids(&[7, 7])), Err(Users::CONDITION_1_28));
    assert_eq!(u.inputs().ids, ids(&[3, 1, 2]));
    u.set_ids(ids(&[])).unwrap();
    assert_eq!(u.count(), 0);
}

#[test]
fn texts_and_the_checked_form() {
    let names = |v: &[&str]| -> graph_std::VecList<String> {
        v.iter().map(|s| s.to_string()).collect::<Vec<_>>().into()
    };
    assert!(Tags::new(TagsInputs { names: names(&["a", "b"]) }).is_ok());
    assert_eq!(Tags::new(TagsInputs { names: names(&["a", "b", "a"]) }).unwrap_err(), Tags::VALID_IF_EMPTY);
}

#[test]
fn floats_compare_with_eq() {
    let xs = |v: &[f64]| -> graph_std::VecList<f64> { v.to_vec().into() };
    assert!(Samples::new(SamplesInputs { xs: xs(&[0.5, 1.5, -0.5]) }).is_ok());
    assert!(Samples::new(SamplesInputs { xs: xs(&[1.5, 0.5, 1.5]) }).is_err());
    // `-0.0 == 0.0`; a `NaN` is `==` to nothing, itself included
    assert!(Samples::new(SamplesInputs { xs: xs(&[-0.0, 1.0, 0.0]) }).is_err());
    assert!(Samples::new(SamplesInputs { xs: xs(&[f64::NAN, f64::NAN]) }).is_ok());
}
