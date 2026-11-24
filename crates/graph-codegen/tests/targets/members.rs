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
//! is, so the struct keeps the inputs it reads. `in ids` is `ids.as_slice().contains(&c.user)`: a
//! `Vec` walked, as a Rust programmer writes it for a list Rust gives.

#![allow(unused_imports)]

use graph_runtime::Mismatch;
use std::borrow::Cow;

/// A member of `comments`.
#[derive(Clone, Default, Debug, PartialEq, Eq, Hash)]
pub struct Comment {
    pub text: Cow<'static, str>,
    pub user: i32,
}

pub use authored::{Authored, AuthoredInputs, AuthoredOutputs, AuthoredSettled};
pub use fixed::{Fixed, FixedInputs, FixedOutputs, FixedSettled};
pub use plain::{Plain, PlainInputs, PlainOutputs, PlainSettled};
pub use thread::{Thread, ThreadInputs, ThreadOutputs, ThreadSettled};

// ================================================================ Plain: nothing to test

mod plain {
    use super::Comment;
    use core::convert::Infallible;

    #[derive(Clone, Debug)]
    pub struct Plain {
        count: i64,
        next_count: i64,
        count_changed: bool,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct PlainInputs {
        pub comments: graph_std::VecList<Comment>,
    }
    #[derive(Clone, Copy)]
    pub struct PlainSettled<'a> {
        g: &'a Plain,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PlainOutputs {
        pub count: i64,
    }
    impl Plain {
        #[must_use]
        pub fn new(inputs: PlainInputs) -> Self {
            let count = inputs.comments.len() as i64;
            Self { count, next_count: count, count_changed: false }
        }
        /// Set this input: what the struct reads of it is worked out now.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) {
            self.next_count = v.into().len() as i64;
        }
        pub fn is_stale(&self) -> bool {
            self.next_count != self.count
        }
        pub fn settle(&mut self) -> PlainSettled<'_> {
            self.count_changed = self.next_count != self.count;
            self.count = self.next_count;
            PlainSettled { g: self }
        }
        pub const fn settled(&self) -> PlainSettled<'_> {
            PlainSettled { g: self }
        }
    }
    impl PlainSettled<'_> {
        pub const fn count(self) -> i64 {
            self.g.count
        }
        pub const fn count_changed(self) -> bool {
            self.g.count_changed
        }
        #[must_use]
        pub fn to_outputs(self) -> PlainOutputs {
            PlainOutputs { count: self.g.count }
        }
    }
    graph_runtime::impl_graph!(Plain, PlainInputs, PlainOutputs, PlainSettled, Infallible, ok, Infallible, ok, view);
}

// ================================================================ Fixed: a door

mod fixed {
    use super::{Comment, Mismatch};
    use core::convert::Infallible;

    #[derive(Clone, Debug)]
    pub struct Fixed {
        count: i64,
        next_count: i64,
        count_changed: bool,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct FixedInputs {
        pub comments: graph_std::VecList<Comment>,
    }
    #[derive(Clone, Copy)]
    pub struct FixedSettled<'a> {
        g: &'a Fixed,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct FixedOutputs {
        pub count: i64,
    }

    fn door_comments(comments: &graph_std::VecList<Comment>) -> bool {
        comments.iter().all(|c| matches!(c.user, 3 | 5 | 8))
    }

    impl Fixed {
        /// `comments` is not in its set.
        pub const COMMENTS_NOT_IN_SET: Mismatch = Mismatch::at(3, 11);

        /// # Errors
        ///
        /// [`Self::COMMENTS_NOT_IN_SET`] when `comments` is not in its set.
        pub fn new(inputs: FixedInputs) -> Result<Self, Mismatch> {
            if !door_comments(&inputs.comments) {
                return Err(Self::COMMENTS_NOT_IN_SET);
            }
            let count = inputs.comments.len() as i64;
            Ok(Self { count, next_count: count, count_changed: false })
        }
        /// # Errors
        ///
        /// [`Self::COMMENTS_NOT_IN_SET`] when `comments` is not in its set; the struct keeps
        /// the old `comments`.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) -> Result<(), Mismatch> {
            let comments = v.into();
            if !door_comments(&comments) {
                return Err(Self::COMMENTS_NOT_IN_SET);
            }
            self.next_count = comments.len() as i64;
            Ok(())
        }
        pub fn is_stale(&self) -> bool {
            self.next_count != self.count
        }
        pub fn settle(&mut self) -> FixedSettled<'_> {
            self.count_changed = self.next_count != self.count;
            self.count = self.next_count;
            FixedSettled { g: self }
        }
        pub const fn settled(&self) -> FixedSettled<'_> {
            FixedSettled { g: self }
        }
    }
    impl FixedSettled<'_> {
        pub const fn count(self) -> i64 {
            self.g.count
        }
        pub const fn count_changed(self) -> bool {
            self.g.count_changed
        }
        #[must_use]
        pub fn to_outputs(self) -> FixedOutputs {
            FixedOutputs { count: self.g.count }
        }
    }
    graph_runtime::impl_graph!(Fixed, FixedInputs, FixedOutputs, FixedSettled, Mismatch, result, Infallible, ok, view);
}

// ================================================================ Authored: a condition

mod authored {
    use super::{Comment, Mismatch};
    use core::convert::Infallible;

    #[derive(Clone, Debug)]
    pub struct Authored {
        author: i32,
        comments: graph_std::VecList<Comment>,
        count: i64,
        stale: bool,
        count_changed: bool,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct AuthoredInputs {
        pub author: i32,
        pub comments: graph_std::VecList<Comment>,
    }
    #[derive(Clone, Copy)]
    pub struct AuthoredSettled<'a> {
        g: &'a Authored,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct AuthoredOutputs {
        pub count: i64,
    }

    fn by_author(author: i32, comments: &graph_std::VecList<Comment>) -> bool {
        comments.iter().all(|c| c.user == author)
    }

    impl Authored {
        /// `user: author` does not hold.
        pub const CONDITION_4_37: Mismatch = Mismatch::at(4, 37);

        /// # Errors
        ///
        /// [`Self::CONDITION_4_37`] when `user: author` does not hold.
        pub fn new(inputs: AuthoredInputs) -> Result<Self, Mismatch> {
            if !by_author(inputs.author, &inputs.comments) {
                return Err(Self::CONDITION_4_37);
            }
            let AuthoredInputs { author, comments } = inputs;
            let count = comments.len() as i64;
            Ok(Self { author, comments, count, stale: false, count_changed: false })
        }
        /// # Errors
        ///
        /// [`Self::CONDITION_4_37`] when `user: author` does not hold; the struct keeps the
        /// old `author`.
        pub fn set_author(&mut self, v: i32) -> Result<(), Mismatch> {
            if !by_author(v, &self.comments) {
                return Err(Self::CONDITION_4_37);
            }
            self.author = v;
            Ok(())
        }
        /// # Errors
        ///
        /// [`Self::CONDITION_4_37`] when `user: author` does not hold; the struct keeps the
        /// old `comments`.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) -> Result<(), Mismatch> {
            let v = v.into();
            if !by_author(self.author, &v) {
                return Err(Self::CONDITION_4_37);
            }
            if self.comments != v {
                self.comments = v;
                self.stale = true;
            }
            Ok(())
        }
        pub const fn is_stale(&self) -> bool {
            self.stale
        }
        pub fn settle(&mut self) -> AuthoredSettled<'_> {
            self.count_changed = false;
            if self.stale {
                let count = self.comments.len() as i64;
                self.count_changed = self.count != count;
                self.count = count;
                self.stale = false;
            }
            AuthoredSettled { g: self }
        }
        pub const fn settled(&self) -> AuthoredSettled<'_> {
            AuthoredSettled { g: self }
        }
    }
    impl AuthoredSettled<'_> {
        pub const fn count(self) -> i64 {
            self.g.count
        }
        pub const fn count_changed(self) -> bool {
            self.g.count_changed
        }
        #[must_use]
        pub fn to_outputs(self) -> AuthoredOutputs {
            AuthoredOutputs { count: self.g.count }
        }
    }
    graph_runtime::impl_graph!(Authored, AuthoredInputs, AuthoredOutputs, AuthoredSettled, Mismatch, result, Infallible, ok, view);
}

// ================================================================ Thread: `in ids`

mod thread {
    use super::{Comment, Mismatch};
    use core::convert::Infallible;

    #[derive(Clone, Debug)]
    pub struct Thread {
        comments: graph_std::VecList<Comment>,
        ids: graph_std::VecList<i32>,
        count: i64,
        stale: bool,
        count_changed: bool,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct ThreadInputs {
        pub comments: graph_std::VecList<Comment>,
        pub ids: graph_std::VecList<i32>,
    }
    #[derive(Clone, Copy)]
    pub struct ThreadSettled<'a> {
        g: &'a Thread,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ThreadOutputs {
        pub count: i64,
    }

    fn known_users(comments: &graph_std::VecList<Comment>, ids: &graph_std::VecList<i32>) -> bool {
        comments.iter().all(|c| ids.as_slice().contains(&c.user))
    }

    impl Thread {
        /// `user: in ids` does not hold.
        pub const CONDITION_5_41: Mismatch = Mismatch::at(5, 41);

        /// # Errors
        ///
        /// [`Self::CONDITION_5_41`] when `user: in ids` does not hold.
        pub fn new(inputs: ThreadInputs) -> Result<Self, Mismatch> {
            if !known_users(&inputs.comments, &inputs.ids) {
                return Err(Self::CONDITION_5_41);
            }
            let ThreadInputs { comments, ids } = inputs;
            let count = comments.len() as i64;
            Ok(Self { comments, ids, count, stale: false, count_changed: false })
        }
        /// # Errors
        ///
        /// [`Self::CONDITION_5_41`] when `user: in ids` does not hold; the struct keeps the
        /// old `comments`.
        pub fn set_comments(&mut self, v: impl Into<graph_std::VecList<Comment>>) -> Result<(), Mismatch> {
            let v = v.into();
            if !known_users(&v, &self.ids) {
                return Err(Self::CONDITION_5_41);
            }
            if self.comments != v {
                self.comments = v;
                self.stale = true;
            }
            Ok(())
        }
        /// # Errors
        ///
        /// [`Self::CONDITION_5_41`] when `user: in ids` does not hold; the struct keeps the
        /// old `ids`.
        pub fn set_ids(&mut self, v: impl Into<graph_std::VecList<i32>>) -> Result<(), Mismatch> {
            let v = v.into();
            if !known_users(&self.comments, &v) {
                return Err(Self::CONDITION_5_41);
            }
            self.ids = v;
            Ok(())
        }
        pub const fn is_stale(&self) -> bool {
            self.stale
        }
        pub fn settle(&mut self) -> ThreadSettled<'_> {
            self.count_changed = false;
            if self.stale {
                let count = self.comments.len() as i64;
                self.count_changed = self.count != count;
                self.count = count;
                self.stale = false;
            }
            ThreadSettled { g: self }
        }
        pub const fn settled(&self) -> ThreadSettled<'_> {
            ThreadSettled { g: self }
        }
    }
    impl ThreadSettled<'_> {
        pub const fn count(self) -> i64 {
            self.g.count
        }
        pub const fn count_changed(self) -> bool {
            self.g.count_changed
        }
        #[must_use]
        pub fn to_outputs(self) -> ThreadOutputs {
            ThreadOutputs { count: self.g.count }
        }
    }
    graph_runtime::impl_graph!(Thread, ThreadInputs, ThreadOutputs, ThreadSettled, Mismatch, result, Infallible, ok, view);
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
    let mut g = Plain::new(PlainInputs { comments: list(vec![comment(-7, "a"), comment(4, "b")]) });
    assert_eq!(g.settle().count(), 2);
}

#[test]
fn a_member_narrowed_by_a_constant_set_is_tested_at_the_door() {
    let mut g = Fixed::new(FixedInputs { comments: list(vec![comment(3, "a"), comment(8, "b")]) }).unwrap();
    assert_eq!(g.settle().count(), 2);
    assert_eq!(g.set_comments(list(vec![comment(4, "c")])), Err(Fixed::COMMENTS_NOT_IN_SET));
    assert_eq!(g.settle().count(), 2);
    assert!(Fixed::new(FixedInputs { comments: list(vec![comment(5, "a"), comment(6, "b")]) }).is_err());
}

#[test]
fn a_member_narrowed_by_another_input_is_a_condition() {
    let mut g = Authored::new(AuthoredInputs { author: 5, comments: list(vec![comment(5, "a")]) }).unwrap();
    assert_eq!(g.settle().count(), 1);
    // the author may not change away from the comments' user, nor a comment from the author
    assert_eq!(g.set_author(6), Err(Authored::CONDITION_4_37));
    assert_eq!(g.set_comments(list(vec![comment(6, "b")])), Err(Authored::CONDITION_4_37));
    g.set_comments(list(vec![comment(5, "b"), comment(5, "c")])).unwrap();
    assert_eq!(g.settle().count(), 2);

    let mut t = Thread::new(ThreadInputs { comments: list(vec![comment(1, "a")]), ids: graph_std::VecList::from_vec(vec![1, 2]) }).unwrap();
    assert_eq!(t.settle().count(), 1);
    assert_eq!(t.set_ids(graph_std::VecList::from_vec(vec![2])), Err(Thread::CONDITION_5_41));
    assert_eq!(t.set_comments(list(vec![comment(3, "b")])), Err(Thread::CONDITION_5_41));
    t.set_comments(list(vec![comment(2, "b"), comment(1, "c")])).unwrap();
    assert_eq!(t.settle().count(), 2);
}
