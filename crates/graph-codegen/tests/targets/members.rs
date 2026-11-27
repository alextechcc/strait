//! Targets for lists whose members are structs written in braces, their fields narrowed
//! (`crates/graph/tests/list_forms_rust.rs`, "members written in braces"):
//!
//! ```text
//! Users:    3 | 5 | 8;
//! Plain:    { comments: [{ user: Int32, text: Str }; _], count: comments.len };
//! Fixed:    { comments: [{ user: Users, text: Str }; _], count: comments.len };
//! Authored: { author: Int32, comments: [{ user: author, text: Str }; _], count: comments.len };
//! Thread:   { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
//! ```
//!
//! A member written in braces is a Rust struct named for the field it is in, made singular
//! (`comments` → `Comment`, OPEN_QUESTIONS "Names of structs written in braces"); the four
//! members have the same fields and Rust types, so they are one `Comment`. What narrows a
//! member is tested where Rust gives the list, and only what narrows it: `Plain` tests
//! nothing. A test that reads only the member is the door of the list (`Fixed`: each
//! `user` is 3, 5 or 8, a constant test); one that reads another input is a condition of the
//! struct (`Authored`, `Thread`), tested when either input is given, as `Win`'s `lo <= hi`
//! is. `in ids` is `ids.as_slice().contains(&c.user)`: a `Vec` walked, as a Rust programmer
//! writes it for a list Rust gives.
//!
//! `Fixed`'s list is a set narrower than its Rust type, so it is a type of its own,
//! `Comments` (named for the field, as every set the program does not name is; README,
//! "Conventions"), whose `new` is the test that was `Fixed`'s door; `Fixed` then has
//! nothing left to test. (The member struct stays the one `Comment`: what narrows it is
//! tested where the list is made.) Each struct keeps its inputs once, as given; `count` is
//! the list's length, read where it is asked for, so nothing else is kept and an update has
//! nothing to forget. `Authored` and `Thread` keep their conditions: `update` tests them on
//! all the inputs `f` leaves, together, and refused, puts the old inputs back.

#![allow(unused_imports)]

use graph_runtime::Refusal;
use std::borrow::Cow;

/// A member of `comments`.
#[derive(Clone, Default, Debug, PartialEq, Eq, Hash)]
pub struct Comment {
    pub text: Cow<'static, str>,
    pub user: i32,
}

/// `Fixed`'s `comments`: `[{ user: Users, text: Str }; _]`, each `user` 3, 5 or 8.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Comments(graph_std::VecList<Comment>);
impl Comments {
    /// A list is refused when a member's `user` is not in `Users`.
    pub const REFUSAL: Refusal =
        Refusal::new("[{ user: Users, text: Str }; _]", "", "`user: Users` does not hold for every member", 3, 11);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when a member's `user` is not 3, 5 or 8.
    pub fn new(v: graph_std::VecList<Comment>) -> Result<Self, Refusal> {
        if v.iter().all(|c| matches!(c.user, 3 | 5 | 8)) {
            Ok(Self(v))
        } else {
            Err(Self::REFUSAL)
        }
    }
    /// The list.
    pub const fn get(&self) -> &graph_std::VecList<Comment> {
        &self.0
    }
    /// The list, given back.
    pub fn into_inner(self) -> graph_std::VecList<Comment> {
        self.0
    }
}

pub use authored::{Authored, AuthoredInputs, AuthoredOutputs};
pub use fixed::{Fixed, FixedInputs, FixedOutputs};
pub use plain::{Plain, PlainInputs, PlainOutputs};
pub use thread::{Thread, ThreadInputs, ThreadOutputs};

// ================================================================ Plain: nothing to test

mod plain {
    use super::Comment;
    use core::convert::Infallible;

    /// `count` reads the list's length only: nothing is kept but the inputs.
    #[derive(Clone, Debug)]
    pub struct Plain {
        inputs: PlainInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct PlainInputs {
        pub comments: graph_std::VecList<Comment>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PlainOutputs {
        pub count: i64,
    }
    impl Plain {
        #[must_use]
        pub const fn new(inputs: PlainInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PlainInputs {
            &self.inputs
        }
        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut PlainInputs)) {
            f(&mut self.inputs);
        }
        /// `update(|i| i.comments = v)`.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) {
            self.update(|i| i.comments = v.into());
        }
        pub fn count(&self) -> i64 {
            self.inputs.comments.len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> PlainOutputs {
            PlainOutputs { count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Plain, PlainInputs, PlainOutputs, Infallible, ok);
}

// ================================================================ Fixed: the list is of its set's type

mod fixed {
    use super::Comments;
    use core::convert::Infallible;

    /// `count` reads the list's length only: nothing is kept but the inputs.
    #[derive(Clone, Debug)]
    pub struct Fixed {
        inputs: FixedInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct FixedInputs {
        pub comments: Comments,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct FixedOutputs {
        pub count: i64,
    }

    impl Fixed {
        /// Nothing to test: the list is of its set's type.
        #[must_use]
        pub const fn new(inputs: FixedInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &FixedInputs {
            &self.inputs
        }
        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut FixedInputs)) {
            f(&mut self.inputs);
        }
        /// `update(|i| i.comments = v)`.
        pub fn set_comments(&mut self, v: Comments) {
            self.update(|i| i.comments = v);
        }
        pub fn count(&self) -> i64 {
            self.inputs.comments.get().len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> FixedOutputs {
            FixedOutputs { count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Fixed, FixedInputs, FixedOutputs, Infallible, ok);
}

// ================================================================ Authored: a condition

mod authored {
    use super::{Comment, Refusal};

    #[derive(Clone, Debug)]
    pub struct Authored {
        inputs: AuthoredInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct AuthoredInputs {
        pub author: i32,
        pub comments: graph_std::VecList<Comment>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct AuthoredOutputs {
        pub count: i64,
    }

    /// `user: author`, for every comment.
    fn holds(i: &AuthoredInputs) -> bool {
        i.comments.iter().all(|c| c.user == i.author)
    }

    impl Authored {
        /// `user: author` does not hold.
        pub const CONDITION_4_37: Refusal =
            Refusal::new("Authored", "author, comments", "`user: author` does not hold for every comment", 4, 37);

        /// # Errors
        ///
        /// [`Self::CONDITION_4_37`] when `user: author` does not hold.
        pub fn new(inputs: AuthoredInputs) -> Result<Self, Refusal> {
            if !holds(&inputs) {
                return Err(Self::CONDITION_4_37);
            }
            Ok(Self { inputs })
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &AuthoredInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `user: author` is tested on what `f` leaves, all the
        /// inputs together. Refused, nothing changes. Nothing is kept that reads them.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_4_37`] when `user: author` does not hold.
        pub fn update(&mut self, f: impl FnOnce(&mut AuthoredInputs)) -> Result<(), Refusal> {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if !holds(&self.inputs) {
                self.inputs = old;
                return Err(Self::CONDITION_4_37);
            }
            Ok(())
        }
        /// `update(|i| i.author = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_4_37`] when `user: author` does not hold; the struct keeps the
        /// old `author`.
        pub fn set_author(&mut self, v: i32) -> Result<(), Refusal> {
            self.update(|i| i.author = v)
        }
        /// `update(|i| i.comments = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_4_37`] when `user: author` does not hold; the struct keeps the
        /// old `comments`.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) -> Result<(), Refusal> {
            self.update(|i| i.comments = v.into())
        }
        pub fn count(&self) -> i64 {
            self.inputs.comments.len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> AuthoredOutputs {
            AuthoredOutputs { count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Authored, AuthoredInputs, AuthoredOutputs, Refusal, result);
}

// ================================================================ Thread: `in ids`

mod thread {
    use super::{Comment, Refusal};

    #[derive(Clone, Debug)]
    pub struct Thread {
        inputs: ThreadInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct ThreadInputs {
        pub comments: graph_std::VecList<Comment>,
        pub ids: graph_std::VecList<i32>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ThreadOutputs {
        pub count: i64,
    }

    /// `user: in ids`, for every comment.
    fn holds(i: &ThreadInputs) -> bool {
        i.comments.iter().all(|c| i.ids.as_slice().contains(&c.user))
    }

    impl Thread {
        /// `user: in ids` does not hold.
        pub const CONDITION_5_41: Refusal =
            Refusal::new("Thread", "ids, comments", "`user: in ids` does not hold for every comment", 5, 41);

        /// # Errors
        ///
        /// [`Self::CONDITION_5_41`] when `user: in ids` does not hold.
        pub fn new(inputs: ThreadInputs) -> Result<Self, Refusal> {
            if !holds(&inputs) {
                return Err(Self::CONDITION_5_41);
            }
            Ok(Self { inputs })
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ThreadInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `user: in ids` is tested on what `f` leaves, all the
        /// inputs together. Refused, nothing changes. Nothing is kept that reads them.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_5_41`] when `user: in ids` does not hold.
        pub fn update(&mut self, f: impl FnOnce(&mut ThreadInputs)) -> Result<(), Refusal> {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if !holds(&self.inputs) {
                self.inputs = old;
                return Err(Self::CONDITION_5_41);
            }
            Ok(())
        }
        /// `update(|i| i.comments = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_5_41`] when `user: in ids` does not hold; the struct keeps the
        /// old `comments`.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) -> Result<(), Refusal> {
            self.update(|i| i.comments = v.into())
        }
        /// `update(|i| i.ids = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::CONDITION_5_41`] when `user: in ids` does not hold; the struct keeps the
        /// old `ids`.
        pub fn set_ids(&mut self, v: impl Into<graph_std::VecList<i32>>) -> Result<(), Refusal> {
            self.update(|i| i.ids = v.into())
        }
        pub fn count(&self) -> i64 {
            self.inputs.comments.len() as i64
        }
        #[must_use]
        pub fn to_outputs(&self) -> ThreadOutputs {
            ThreadOutputs { count: self.count() }
        }
    }
    graph_runtime::impl_graph!(Thread, ThreadInputs, ThreadOutputs, Refusal, result);
}

// ---------------------------------------------------------------- the scenarios

fn comment(user: i32, text: &'static str) -> Comment {
    Comment { text: Cow::Borrowed(text), user }
}

fn list(xs: Vec<Comment>) -> graph_std::VecList<Comment> {
    graph_std::VecList::from_vec(xs)
}

#[test]
fn a_member_with_nothing_narrowed_is_not_tested() {
    let g = Plain::new(PlainInputs { comments: list(vec![comment(-7, "a"), comment(4, "b")]) });
    assert_eq!(g.count(), 2);
}

#[test]
fn a_member_narrowed_by_a_constant_set_is_tested_where_the_list_is_made() {
    let comments = Comments::new(list(vec![comment(3, "a"), comment(8, "b")])).unwrap();
    let mut g = Fixed::new(FixedInputs { comments });
    assert_eq!(g.count(), 2);
    assert_eq!(Comments::new(list(vec![comment(4, "c")])), Err(Comments::REFUSAL));
    assert!(Comments::new(list(vec![comment(5, "a"), comment(6, "b")])).is_err());
    g.set_comments(Comments::new(list(vec![comment(5, "c")])).unwrap());
    assert_eq!(g.count(), 1);
    // the list is kept as given
    assert_eq!(g.inputs().comments.get().as_slice(), [comment(5, "c")]);
}

#[test]
fn a_member_narrowed_by_another_input_is_a_condition() {
    let mut g = Authored::new(AuthoredInputs { author: 5, comments: list(vec![comment(5, "a")]) }).unwrap();
    assert_eq!(g.count(), 1);
    // the author may not change away from the comments' user, nor a comment from the author
    assert_eq!(g.set_author(6), Err(Authored::CONDITION_4_37));
    assert_eq!(g.set_comments(list(vec![comment(6, "b")])), Err(Authored::CONDITION_4_37));
    g.set_comments(list(vec![comment(5, "b"), comment(5, "c")])).unwrap();
    assert_eq!(g.count(), 2);

    let mut t = Thread::new(ThreadInputs { comments: list(vec![comment(1, "a")]), ids: graph_std::VecList::from_vec(vec![1, 2]) }).unwrap();
    assert_eq!(t.count(), 1);
    assert_eq!(t.set_ids(graph_std::VecList::from_vec(vec![2])), Err(Thread::CONDITION_5_41));
    assert_eq!(t.set_comments(list(vec![comment(3, "b")])), Err(Thread::CONDITION_5_41));
    t.set_comments(list(vec![comment(2, "b"), comment(1, "c")])).unwrap();
    assert_eq!(t.count(), 2);
}

#[test]
fn an_update_is_tested_whole_and_refused_whole() {
    let mut g = Authored::new(AuthoredInputs { author: 5, comments: list(vec![comment(5, "a")]) }).unwrap();
    // one at a time, either change is refused; together they hold
    assert!(g.set_author(6).is_err());
    g.update(|i| {
        i.author = 6;
        i.comments = list(vec![comment(6, "b"), comment(6, "c")]);
    })
    .unwrap();
    assert_eq!(g.count(), 2);
    // refused: nothing changes
    let e = g
        .update(|i| {
            i.author = 7;
            i.comments = list(vec![comment(8, "d")]);
        })
        .unwrap_err();
    assert_eq!((e.set, e.inputs), ("Authored", "author, comments"));
    assert_eq!(g.inputs(), &AuthoredInputs { author: 6, comments: list(vec![comment(6, "b"), comment(6, "c")]) });
    assert_eq!(g.count(), 2);

    let mut t = Thread::new(ThreadInputs { comments: list(vec![comment(1, "a")]), ids: graph_std::VecList::from_vec(vec![1]) }).unwrap();
    t.update(|i| {
        i.ids = graph_std::VecList::from_vec(vec![2]);
        i.comments = list(vec![comment(2, "b")]);
    })
    .unwrap();
    assert_eq!(t.inputs().ids.as_slice(), [2]);
    assert_eq!(t.update(|i| i.ids = graph_std::VecList::EMPTY), Err(Thread::CONDITION_5_41));
    assert_eq!(t.inputs().ids.as_slice(), [2], "refused: the old `ids` are kept");

    let mut p = Plain::new(PlainInputs::default());
    p.update(|i| i.comments = list(vec![comment(1, "a")]));
    assert_eq!(p.count(), 1);
}
