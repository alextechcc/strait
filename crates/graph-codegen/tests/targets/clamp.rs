//! Targets for inputs tested at the door (book sections 6 and 12,
//! `crates/graph/tests/door_checks.rs`):
//!
//! ```text
//! clamp: { n: Int32, value: Int8 & n };                      // door: n must be an Int8
//! room:  { w: Int32, h: Int32, left: w % h };                // door: h must not be 0
//! s:     { n: Int32, n > 0: true, small: Int8 & n };         // door: both
//! clamped: { n: Int32, value: Int8 & match n { m & Int8 => m, > 127 => 127, _ => -128 } };
//! ```
//!
//! The door is a range test in `new` and in the setter; a refused setter keeps the old
//! value. An input proven narrower at the door is kept at its narrow type (`n: i8`), with
//! no conversion left. An input read only through one value (`value`, `small`) is reduced
//! to that value by its setter, so a struct keeps two of them: `next`, what the next settle
//! reports, and the output, what the last settle reported (`settled()` is "the outputs of
//! the last successful settle", so the output must not move before a settle). Then there
//! is no `stale` flag: the struct is stale exactly when the two differ. All `const`.
//!
//! A refusal is an associated `const Refusal` of its struct, named for what fails
//! (`Clamp::VALUE_NOT_INT8`). Each struct's items are in a private module named as the
//! program names the struct, re-exported (README, "Where the items go").

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use graph_runtime::Refusal;

pub use clamp::{Clamp, ClampInputs, ClampOutputs, ClampSettled};
pub use clamped::{Clamped, ClampedInputs, ClampedOutputs, ClampedSettled};
pub use room::{Room, RoomInputs, RoomOutputs, RoomSettled};
pub use s::{S, SInputs, SOutputs, SSettled};

// ================================================================ clamp: { n: Int32, value: Int8 & n }

mod clamp {
    use super::Refusal;
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct ClampInputs {
        pub n: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ClampOutputs {
        pub value: i8,
    }

    /// `value` is `n` itself: `next` is `n` as given, `value` what the last settle reported.
    #[derive(Clone, Debug)]
    pub struct Clamp {
        next: i8,
        value: i8,
        value_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ClampSettled<'a> {
        g: &'a Clamp,
    }

    /// `Int8: n` for an `Int32` `n`: the value, or `None` when there is none. `Int8` is the
    /// range pattern, so the cast cannot truncate.
    const fn int8(n: i32) -> Option<i8> {
        match n {
            -128..=127 => Some(n as i8),
            _ => None,
        }
    }

    impl Clamp {
        /// `value: Int8: n` is empty.
        pub const VALUE_NOT_INT8: Refusal =
            Refusal::new("clamp", "n", "`value: Int8: n` is empty: `n` is not an `Int8`", 1, 0);

        /// # Errors
        ///
        /// [`Self::VALUE_NOT_INT8`] when `n` is not an `Int8`.
        pub const fn new(inputs: ClampInputs) -> Result<Self, Refusal> {
            match int8(inputs.n) {
                Some(n) => Ok(Self { next: n, value: n, value_changed: false }),
                None => Err(Self::VALUE_NOT_INT8),
            }
        }

        /// Sets `n`; the next `settle` reports what it reaches.
        ///
        /// # Errors
        ///
        /// [`Self::VALUE_NOT_INT8`] when `v` is not an `Int8`; the struct keeps the old `n`.
        pub const fn set_n(&mut self, v: i32) -> Result<(), Refusal> {
            let Some(v) = int8(v) else { return Err(Self::VALUE_NOT_INT8) };
            self.next = v;
            Ok(())
        }

        /// The inputs the next `settle` works from: `n` is kept as the `Int8` it was tested
        /// to be.
        pub const fn to_inputs(&self) -> ClampInputs {
            ClampInputs { n: self.next as i32 }
        }

        /// Changes the inputs at once, as their setters would; refused, nothing changes.
        ///
        /// # Errors
        ///
        /// As [`Self::set_n`].
        pub fn update(&mut self, f: impl FnOnce(&mut ClampInputs)) -> Result<(), Refusal> {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_n(next.n)
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.next != self.value
        }

        /// Nothing to work out: `value` is `n`. The settle only says whether it changed.
        pub const fn settle(&mut self) -> ClampSettled<'_> {
            self.value_changed = self.next != self.value;
            self.value = self.next;
            ClampSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ClampSettled<'_> {
            ClampSettled { g: self }
        }
    }

    impl ClampSettled<'_> {
        pub const fn value(self) -> i8 {
            self.g.value
        }
        /// Whether `value` changed in the last settle.
        pub const fn value_changed(self) -> bool {
            self.g.value_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> ClampOutputs {
            ClampOutputs { value: self.g.value }
        }
    }

    graph_runtime::impl_graph!(Clamp, ClampInputs, ClampOutputs, ClampSettled, Refusal, result, Infallible, ok, view);
}

// ================================================================ room: { w: Int32, h: Int32, left: w % h }

mod room {
    use super::Refusal;
    use core::convert::Infallible;
    use core::num::NonZeroI32;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RoomInputs {
        pub w: i32,
        pub h: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RoomOutputs {
        pub left: i32,
    }

    /// `h` passed `h != 0` at the door, so it is kept as a `NonZeroI32`.
    #[derive(Clone, Debug)]
    pub struct Room {
        w: i32,
        h: NonZeroI32,
        left: i32,
        stale: bool,
        left_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct RoomSettled<'a> {
        g: &'a Room,
    }

    /// `w % h`. `wrapping_rem` is exact here: the one case where `%` overflows,
    /// `i32::MIN % -1`, has the remainder 0, which is what it gives (checked when compiling).
    const fn left(w: i32, h: NonZeroI32) -> i32 {
        w.wrapping_rem(h.get())
    }
    const _: () = assert!(i32::MIN.wrapping_rem(-1) == 0);

    impl Room {
        /// `left: w % h` is empty: `h` is 0.
        pub const LEFT_EMPTY: Refusal =
            Refusal::new("room", "h", "`left: w % h` is empty: `h != 0` does not hold", 1, 0);

        /// # Errors
        ///
        /// [`Self::LEFT_EMPTY`] when `h` is 0.
        pub const fn new(inputs: RoomInputs) -> Result<Self, Refusal> {
            let Some(h) = NonZeroI32::new(inputs.h) else { return Err(Self::LEFT_EMPTY) };
            let w = inputs.w;
            Ok(Self { w, h, left: left(w, h), stale: false, left_changed: false })
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> RoomInputs {
            RoomInputs { w: self.w, h: self.h.get() }
        }

        /// Changes several inputs at once: the struct's conditions are tested on all of them
        /// together, then each that changed is set as its setter sets it. Refused, nothing
        /// changes.
        ///
        /// # Errors
        ///
        /// [`Self::LEFT_EMPTY`] when `h` is 0.
        pub fn update(&mut self, f: impl FnOnce(&mut RoomInputs)) -> Result<(), Refusal> {
            let mut next = self.to_inputs();
            f(&mut next);
            let Some(h) = NonZeroI32::new(next.h) else { return Err(Self::LEFT_EMPTY) };
            self.set_w(next.w);
            self.put_h(h);
            Ok(())
        }

        /// Sets `w`; the next `settle` reports what it reaches.
        pub const fn set_w(&mut self, v: i32) {
            if self.w != v {
                self.w = v;
                self.stale = true;
            }
        }

        /// Sets `h`; the next `settle` reports what it reaches.
        ///
        /// # Errors
        ///
        /// [`Self::LEFT_EMPTY`] when `v` is 0; the struct keeps the old `h`.
        pub const fn set_h(&mut self, v: i32) -> Result<(), Refusal> {
            let Some(v) = NonZeroI32::new(v) else { return Err(Self::LEFT_EMPTY) };
            self.put_h(v);
            Ok(())
        }

        /// `h`, tested.
        const fn put_h(&mut self, v: NonZeroI32) {
            if self.h.get() != v.get() {
                self.h = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> RoomSettled<'_> {
            self.left_changed = false;
            if self.stale {
                let v = left(self.w, self.h);
                self.left_changed = v != self.left;
                self.left = v;
                self.stale = false;
            }
            RoomSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> RoomSettled<'_> {
            RoomSettled { g: self }
        }
    }

    impl RoomSettled<'_> {
        pub const fn left(self) -> i32 {
            self.g.left
        }
        /// Whether `left` changed in the last settle.
        pub const fn left_changed(self) -> bool {
            self.g.left_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> RoomOutputs {
            RoomOutputs { left: self.g.left }
        }
    }

    graph_runtime::impl_graph!(Room, RoomInputs, RoomOutputs, RoomSettled, Refusal, result, Infallible, ok, view);
}

// ================================================================ s: { n: Int32, n > 0: true, small: Int8 & n }

mod s {
    use super::Refusal;
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SInputs {
        pub n: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SOutputs {
        pub small: i8,
    }

    #[derive(Clone, Debug)]
    pub struct S {
        next: i8,
        small: i8,
        small_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct SSettled<'a> {
        g: &'a S,
    }

    /// Both tests as one range `match`. Where both fail (`n < -128`), the error is the one
    /// today's code gives, `SMALL_NOT_INT8` (which is meant is open, REVIEW.md C5).
    const fn door(n: i32) -> Result<i8, Refusal> {
        match n {
            1..=127 => Ok(n as i8),
            -128..=0 => Err(S::N_NOT_POSITIVE),
            _ => Err(S::SMALL_NOT_INT8),
        }
    }

    impl S {
        /// `small: Int8: n` is empty.
        pub const SMALL_NOT_INT8: Refusal =
            Refusal::new("s", "n", "`small: Int8: n` is empty: `n` is not an `Int8`", 1, 0);
        /// `n > 0: true` does not hold.
        pub const N_NOT_POSITIVE: Refusal =
            Refusal::new("s", "n", "`n > 0: true` does not hold", 1, 15);

        /// # Errors
        ///
        /// [`Self::N_NOT_POSITIVE`] when `n <= 0` and `n` is an `Int8`, else
        /// [`Self::SMALL_NOT_INT8`] when `n` is not an `Int8`.
        pub const fn new(inputs: SInputs) -> Result<Self, Refusal> {
            match door(inputs.n) {
                Ok(n) => Ok(Self { next: n, small: n, small_changed: false }),
                Err(e) => Err(e),
            }
        }

        /// Sets `n`; the next `settle` reports what it reaches.
        ///
        /// # Errors
        ///
        /// As [`Self::new`]; the struct keeps the old `n`.
        pub const fn set_n(&mut self, v: i32) -> Result<(), Refusal> {
            match door(v) {
                Ok(v) => {
                    self.next = v;
                    Ok(())
                }
                Err(e) => Err(e),
            }
        }

        /// The inputs the next `settle` works from: `n` is kept as the `Int8` it was tested
        /// to be.
        pub const fn to_inputs(&self) -> SInputs {
            SInputs { n: self.next as i32 }
        }

        /// Changes the inputs at once, as their setters would; refused, nothing changes.
        ///
        /// # Errors
        ///
        /// As [`Self::set_n`].
        pub fn update(&mut self, f: impl FnOnce(&mut SInputs)) -> Result<(), Refusal> {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_n(next.n)
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.next != self.small
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> SSettled<'_> {
            self.small_changed = self.next != self.small;
            self.small = self.next;
            SSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> SSettled<'_> {
            SSettled { g: self }
        }
    }

    impl SSettled<'_> {
        pub const fn small(self) -> i8 {
            self.g.small
        }
        /// Whether `small` changed in the last settle.
        pub const fn small_changed(self) -> bool {
            self.g.small_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> SOutputs {
            SOutputs { small: self.g.small }
        }
    }

    graph_runtime::impl_graph!(S, SInputs, SOutputs, SSettled, Refusal, result, Infallible, ok, view);
}

// ================================================================ the book's clamp, with a `match`: no door

mod clamped {
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct ClampedInputs {
        pub n: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ClampedOutputs {
        pub value: i8,
    }

    /// `n` is read only through `value`, so the setter reduces it: `next` is `value` of the
    /// `n` given last. `set_n(300)` then `set_n(1000)` leaves the struct not stale.
    #[derive(Clone, Debug)]
    pub struct Clamped {
        n: i32,
        next: i8,
        value: i8,
        value_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ClampedSettled<'a> {
        g: &'a Clamped,
    }

    /// The `match`, arm for arm: `m: Int8 => m`, `> 127 => 127`, `_ => -128`.
    const fn value(n: i32) -> i8 {
        match n {
            -128..=127 => n as i8,
            128.. => 127,
            _ => -128,
        }
    }

    impl Clamped {
        #[must_use]
        pub const fn new(inputs: ClampedInputs) -> Self {
            let v = value(inputs.n);
            Self { n: inputs.n, next: v, value: v, value_changed: false }
        }

        /// The inputs the next `settle` works from: `n` as given (the `match` cannot be read
        /// backwards, so it is kept beside what the struct reads of it).
        pub const fn to_inputs(&self) -> ClampedInputs {
            ClampedInputs { n: self.n }
        }

        /// Changes the inputs at once, as their setters would (nothing here can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut ClampedInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_n(next.n);
        }

        /// Sets `n`; the next `settle` reports what it reaches.
        pub const fn set_n(&mut self, v: i32) {
            self.n = v;
            self.next = value(v);
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.next != self.value
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> ClampedSettled<'_> {
            self.value_changed = self.next != self.value;
            self.value = self.next;
            ClampedSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ClampedSettled<'_> {
            ClampedSettled { g: self }
        }
    }

    impl ClampedSettled<'_> {
        pub const fn value(self) -> i8 {
            self.g.value
        }
        /// Whether `value` changed in the last settle.
        pub const fn value_changed(self) -> bool {
            self.g.value_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> ClampedOutputs {
            ClampedOutputs { value: self.g.value }
        }
    }

    graph_runtime::impl_graph!(Clamped, ClampedInputs, ClampedOutputs, ClampedSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/door_checks.rs` and `book_rust.rs`

#[test]
fn rule4_clamp_from_rust() {
    let mut g = Clamp::new(ClampInputs { n: 5 }).expect("5 is an Int8");
    assert_eq!(g.settle().value(), 5);
    assert!(Clamp::new(ClampInputs { n: 300 }).is_err());
    assert!(Clamp::new(ClampInputs { n: -128 }).is_ok());
    assert!(Clamp::new(ClampInputs { n: -129 }).is_err());
}

#[test]
fn rule4_room_with_h_zero_is_refused() {
    assert!(Room::new(RoomInputs { w: 7, h: 0 }).is_err());
    let mut g = Room::new(RoomInputs { w: 7, h: 2 }).unwrap();
    assert_eq!(g.settle().left(), 1);
    // exact where `%` would overflow
    let mut g = Room::new(RoomInputs { w: i32::MIN, h: -1 }).unwrap();
    assert_eq!(g.settle().left(), 0);
}

#[test]
fn rule4_a_condition_and_a_computed_emptiness_together() {
    assert_eq!(S::new(SInputs { n: -1 }).err(), Some(S::N_NOT_POSITIVE), "the condition");
    assert_eq!(S::new(SInputs { n: 300 }).err(), Some(S::SMALL_NOT_INT8), "the empty field");
    assert_eq!(S::new(SInputs { n: -300 }).err(), Some(S::SMALL_NOT_INT8), "both");
    let mut g = S::new(SInputs { n: 5 }).unwrap();
    assert_eq!(g.settle().small(), 5);
}

#[test]
fn rule4_a_setter_that_would_empty_the_struct_is_refused_and_keeps_the_old_value() {
    let mut g = Clamp::new(ClampInputs { n: 5 }).unwrap();
    assert!(g.set_n(300).is_err());
    {
        let s = g.settle();
        assert_eq!(s.value(), 5);
        assert!(!s.value_changed());
    }
    g.set_n(-7).unwrap();
    {
        let s = g.settle();
        assert_eq!(s.value(), -7);
        assert!(s.value_changed());
    }
    let mut r = Room::new(RoomInputs { w: 7, h: 3 }).unwrap();
    assert!(r.set_h(0).is_err());
    assert_eq!(r.settle().left(), 1);
}

#[test]
fn rule4_the_books_clamp_with_a_match_builds_without_a_door_test() {
    // `new` returns the struct itself, not a `Result`
    let mut g: Clamped = Clamped::new(ClampedInputs { n: 300 });
    assert_eq!(g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(g.settle().value(), -128);
    // another `n` with the same `value`: nothing to do
    g.set_n(-5000);
    assert!(!g.is_stale());
}

/// `settled()` is the last settle's outputs: a setter does not move them.
#[test]
fn a_setter_does_not_move_the_settled_outputs() {
    let mut g = Clamp::new(ClampInputs { n: 5 }).unwrap();
    g.settle();
    g.set_n(-7).unwrap();
    assert!(g.is_stale());
    assert_eq!(g.settled().value(), 5);
    assert_eq!(g.settle().value(), -7);
    // back to the settled value before a settle: nothing to do
    g.set_n(9).unwrap();
    g.set_n(-7).unwrap();
    assert!(!g.is_stale());
    let mut s = S::new(SInputs { n: 5 }).unwrap();
    s.set_n(6).unwrap();
    assert_eq!(s.settled().small(), 5);
}

/// `book_rust.rs`, `a_match_on_a_value_from_rust_is_tested_while_running`.
#[test]
fn a_match_on_a_value_from_rust_is_tested_while_running() {
    let mut g = Clamped::new(ClampedInputs { n: 5 });
    assert_eq!(g.settle().value(), 5);
    g.set_n(1000);
    assert_eq!(g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(g.settle().value(), -128);
}

/// Several inputs changed together are tested together; refused, the struct keeps its inputs
/// and the outputs of its last settle.
#[test]
fn an_update_is_tested_whole_and_refused_whole() {
    let mut r = Room::new(RoomInputs { w: 7, h: 3 }).unwrap();
    assert_eq!(r.settle().left(), 1);
    assert_eq!(
        r.update(|i| {
            i.w = 9;
            i.h = 0;
        }),
        Err(Room::LEFT_EMPTY)
    );
    assert_eq!(r.to_inputs(), RoomInputs { w: 7, h: 3 });
    assert!(!r.is_stale());
    r.update(|i| {
        i.w = 9;
        i.h = 5;
    })
    .unwrap();
    assert_eq!(r.settle().left(), 4);
    let e = S::new(SInputs { n: -1 }).unwrap_err();
    assert_eq!((e.set, e.inputs), ("s", "n"));
    assert_eq!(e.to_string(), "`s` refuses `n`: `n > 0: true` does not hold (line 1, column 15)");
    let mut c = Clamped::new(ClampedInputs { n: 300 });
    c.update(|i| i.n += 1);
    assert_eq!(c.to_inputs().n, 301);
    assert!(!c.is_stale(), "301 clamps to 127 too");
}

#[test]
fn the_door_is_const_capable() {
    const REFUSED: bool = Clamp::new(ClampInputs { n: 300 }).is_err();
    const VALUE: i8 = match Clamp::new(ClampInputs { n: -3 }) {
        Ok(mut g) => g.settle().value(),
        Err(_) => 0,
    };
    assert!(REFUSED);
    assert_eq!(VALUE, -3);
    assert!(<Room as graph_runtime::Graph>::eval(RoomInputs { w: 1, h: 0 }).is_err());
}
