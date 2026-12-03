//! Targets for inputs said to be `in` a list another input gives (rust-gaps G8; the reactive
//! page's `selected`, OPEN_QUESTIONS "Inputs whose set is another input's members"):
//!
//! ```text
//! Pick:   { ids: [Int32; _], sel: in ids, twice: sel * 2 };
//! Viewer: {
//!     users:    { who: Str for who in Str },
//!     selected: in [k for [k, _] in users],
//!     comments: [{ author: in [k for [k, _] in users], words: Str }; _],
//!     shown:    selected,
//!     count:    comments.len,
//! };
//! Pick.build.visible: true; Viewer.build.visible: true;
//! ```
//!
//! `sel: in ids` says what no single value can know: whether `sel` is one of the members of
//! `ids`. Rust's types take any `i32` and any list, so it is a condition of the struct, as
//! `lo <= hi` is: `new` tests it, and `update` tests it on all the inputs `f` leaves, together;
//! refused, nothing changes. One `sel` against one list is one walk of the list
//! (`as_slice().contains`): a `HashSet` built for one lookup costs more than the walk.
//!
//! `[k for [k, _] in users]` are the names of the map: `selected` is one of them when the map
//! has it, `users.contains_key(&selected)`; the list of names is never made. Each comment's
//! `author` is tested the same way, in one walk of the comments.

#![allow(unused_imports)]

use graph_runtime::Refusal;
use std::borrow::Cow;

pub use pick::{Pick, PickInputs, PickOutputs};
pub use viewer::{Comment, Viewer, ViewerInputs, ViewerOutputs};

// ================================================================ Pick: `in` a list

mod pick {
    use super::Refusal;

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct PickInputs {
        pub sel: i32,
        pub ids: graph_std::VecList<i32>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PickOutputs {
        pub twice: i64,
    }
    #[derive(Clone, Debug)]
    pub struct Pick {
        inputs: PickInputs,
    }

    impl Pick {
        /// `sel` is not one of `ids`.
        pub const CONDITION_1_25: Refusal =
            Refusal::new("Pick", "sel, ids", "`sel is in ids: true` does not hold", 1, 25);

        /// # Errors
        ///
        /// [`Self::CONDITION_1_25`] when `sel` is not one of `ids`.
        pub fn new(inputs: PickInputs) -> Result<Self, Refusal> {
            if !inputs.ids.as_slice().contains(&inputs.sel) {
                return Err(Self::CONDITION_1_25);
            }
            Ok(Self { inputs })
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PickInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `sel: in ids` is tested on what `f` leaves, both
        /// together. Refused, nothing changes.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_1_25`] when `sel` is not one of `ids`.
        pub fn update(&mut self, f: impl FnOnce(&mut PickInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs.clone();
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }
        /// `update(|i| i.sel = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_1_25`] when `v` is not one of `ids`; the struct keeps the old `sel`.
        pub fn set_sel(&mut self, v: i32) -> Result<(), Refusal> {
            self.update(|i| i.sel = v)
        }
        /// `update(|i| i.ids = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_1_25`] when `sel` is not one of `v`; the struct keeps the old `ids`.
        pub fn set_ids(&mut self, v: impl Into<graph_std::VecList<i32>>) -> Result<(), Refusal> {
            let v = v.into();
            self.update(|i| i.ids = v)
        }
        pub const fn twice(&self) -> i64 {
            self.inputs.sel as i64 * 2
        }
        #[must_use]
        pub const fn to_outputs(&self) -> PickOutputs {
            PickOutputs { twice: self.twice() }
        }
    }
    graph_runtime::impl_graph!(Pick, PickInputs, PickOutputs, Refusal, result);
}

// ================================================================ Viewer: the names of a map

mod viewer {
    use super::{Cow, Refusal};
    use std::collections::HashMap;

    /// A member of `comments`.
    #[derive(Clone, Default, Debug, PartialEq, Eq, Hash)]
    pub struct Comment {
        pub author: Cow<'static, str>,
        pub words: Cow<'static, str>,
    }
    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct ViewerInputs {
        pub comments: graph_std::VecList<Comment>,
        pub selected: String,
        pub users: HashMap<String, String>,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ViewerOutputs {
        pub shown: String,
        pub count: i64,
    }
    #[derive(Clone, Debug)]
    pub struct Viewer {
        inputs: ViewerInputs,
    }

    impl Viewer {
        /// A comment's `author` is not a name of `users`.
        pub const CONDITION_5_17: Refusal =
            Refusal::new("Viewer", "comments, users", "`author: in [k for [k, _] in users]` does not hold for every comment", 5, 17);
        /// `selected` is not a name of `users`.
        pub const CONDITION_4_4: Refusal = Refusal::new(
            "Viewer",
            "selected, users",
            "`selected is in [k for [k, _] in users]: true` does not hold",
            4,
            4,
        );

        /// The struct's conditions on these inputs.
        fn check(i: &ViewerInputs) -> Result<(), Refusal> {
            if !i.users.contains_key(&i.selected) {
                return Err(Self::CONDITION_4_4);
            }
            if !i.comments.iter().all(|c| i.users.contains_key(c.author.as_ref())) {
                return Err(Self::CONDITION_5_17);
            }
            Ok(())
        }
        /// # Errors
        ///
        /// [`Self::CONDITION_4_4`] when `selected` is not a name of `users`;
        /// [`Self::CONDITION_5_17`] when a comment's `author` is not.
        pub fn new(inputs: ViewerInputs) -> Result<Self, Refusal> {
            Self::check(&inputs)?;
            Ok(Self { inputs })
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ViewerInputs {
            &self.inputs
        }
        /// Changes the inputs at once: both conditions are tested on what `f` leaves, all
        /// the inputs together (a user removed with the comments that name them goes
        /// through). Refused, nothing changes.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_4_4`], [`Self::CONDITION_5_17`].
        pub fn update(&mut self, f: impl FnOnce(&mut ViewerInputs)) -> Result<(), Refusal> {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if let Err(e) = Self::check(&self.inputs) {
                self.inputs = old;
                return Err(e);
            }
            Ok(())
        }
        /// `update(|i| i.comments = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_5_17`]; the struct keeps the old `comments`.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) -> Result<(), Refusal> {
            let v = v.into();
            self.update(|i| i.comments = v)
        }
        /// `update(|i| i.selected = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_4_4`]; the struct keeps the old `selected`.
        pub fn set_selected(&mut self, v: impl Into<String>) -> Result<(), Refusal> {
            let v = v.into();
            self.update(|i| i.selected = v)
        }
        /// `update(|i| i.users = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_4_4`], [`Self::CONDITION_5_17`]; the struct keeps the old `users`.
        pub fn set_users(&mut self, v: HashMap<String, String>) -> Result<(), Refusal> {
            self.update(|i| i.users = v)
        }
        /// `selected`, read where it is kept.
        pub fn shown(&self) -> &str {
            &self.inputs.selected
        }
        pub fn count(&self) -> i64 {
            self.inputs.comments.len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> ViewerOutputs {
            ViewerOutputs { shown: self.shown().to_owned(), count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Viewer, ViewerInputs, ViewerOutputs, Refusal, result);
}

// ---------------------------------------------------------------- the scenarios

fn ids(xs: &[i32]) -> graph_std::VecList<i32> {
    graph_std::VecList::from_vec(xs.to_vec())
}

fn users(names: &[(&str, &str)]) -> std::collections::HashMap<String, String> {
    names.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect()
}

fn comments(authors: &[&'static str]) -> graph_std::VecList<Comment> {
    graph_std::VecList::from_vec(authors.iter().map(|a| Comment { author: Cow::Borrowed(a), words: Cow::Borrowed("hi") }).collect())
}

#[test]
fn a_member_of_a_list_another_input_gives_is_a_condition() {
    let mut p = Pick::new(PickInputs { sel: 2, ids: ids(&[1, 2, 3]) }).unwrap();
    assert_eq!(p.twice(), 4);
    assert_eq!(Pick::new(PickInputs { sel: 7, ids: ids(&[1, 2, 3]) }).err(), Some(Pick::CONDITION_1_25));
    assert_eq!(Pick::new(PickInputs { sel: 0, ids: ids(&[]) }).err(), Some(Pick::CONDITION_1_25));
    // either input may break it; refused, nothing changes
    assert_eq!(p.set_sel(9), Err(Pick::CONDITION_1_25));
    assert_eq!(p.set_ids(ids(&[1, 3])), Err(Pick::CONDITION_1_25));
    assert_eq!(p.inputs().sel, 2);
    // together they go through
    p.update(|i| {
        i.ids = ids(&[9]);
        i.sel = 9;
    })
    .unwrap();
    assert_eq!(p.twice(), 18);
}

#[test]
fn a_name_of_a_map_is_looked_up_in_the_map() {
    let mut v = Viewer::new(ViewerInputs {
        users: users(&[("u1", "Ann"), ("u2", "Bo")]),
        selected: "u2".into(),
        comments: comments(&["u1", "u2"]),
    })
    .unwrap();
    assert_eq!((v.shown(), v.count()), ("u2", 2));
    assert_eq!(v.set_selected("u3"), Err(Viewer::CONDITION_4_4));
    assert_eq!(v.set_comments(comments(&["u9"])), Err(Viewer::CONDITION_5_17));
    // removing a user someone names is refused; removing them with their comment is not
    assert!(v.set_users(users(&[("u2", "Bo")])).is_err());
    v.update(|i| {
        i.users = users(&[("u2", "Bo")]);
        i.comments = comments(&["u2"]);
    })
    .unwrap();
    assert_eq!(v.count(), 1);
    assert_eq!(v.to_outputs(), ViewerOutputs { shown: "u2".into(), count: 1 });
}
