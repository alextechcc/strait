//! Targets for inputs tested at the door (book sections 6 and 12,
//! `crates/graph/tests/total_door.rs`):
//!
//! ```text
//! clamp: { n: Int32, value: Int8 & n };                      // door: n must be an Int8
//! room:  { w: Int32, h: Int32, left: w % h };                // door: h must not be 0
//! s:     { n: Int32, n > 0: true, small: Int8 & n };         // door: both
//! clamp: { n: Int32, value: Int8 & match n { m & Int8 => m, > 127 => 127, _ => -128 } };
//! ```
//!
//! The door is a range test in `new` and in the setter; a refused setter keeps the old
//! value. An input proven narrower at the door is kept at its narrow type (`n: i8`), with
//! no conversion left. An input read only through one value (`value`, `small`) is reduced
//! to that value by its setter, so a struct keeps two of them: `next`, what the next settle
//! reports, and the output, what the last settle reported (`settled()` is "the outputs of
//! the last successful settle", so the output must not move before a settle). Then there
//! is no `stale` flag: the struct is stale exactly when the two differ. All `const`.

use crate::graph_runtime; // see targets.rs
use core::convert::Infallible;
use core::num::NonZeroI32;
use graph_runtime::Mismatch;

/// `Int8 & n` for an `Int32` `n`: the value, or `None` when there is none. `Int8` is the
/// range pattern, so the cast cannot truncate.
const fn int8(n: i32) -> Option<i8> {
    match n {
        -128..=127 => Some(n as i8),
        _ => None,
    }
}

// ================================================================ clamp: { n: Int32, value: Int8 & n }

pub mod door {
    use super::*;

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

    /// `value: Int8 & n` is empty.
    pub const VALUE_NOT_INT8: Mismatch = Mismatch::at(1, 0);

    impl Clamp {
        pub const fn new(inputs: ClampInputs) -> Result<Clamp, Mismatch> {
            match int8(inputs.n) {
                Some(n) => Ok(Clamp { next: n, value: n, value_changed: false }),
                None => Err(VALUE_NOT_INT8),
            }
        }

        pub const fn set_n(&mut self, v: i32) -> Result<(), Mismatch> {
            let Some(v) = int8(v) else { return Err(VALUE_NOT_INT8) };
            self.next = v;
            Ok(())
        }

        pub const fn is_stale(&self) -> bool {
            self.next != self.value
        }

        /// Nothing to work out: `value` is `n`. The settle only says whether it changed.
        pub const fn settle(&mut self) -> ClampSettled<'_> {
            self.value_changed = self.next != self.value;
            self.value = self.next;
            ClampSettled { g: self }
        }

        pub const fn settled(&self) -> ClampSettled<'_> {
            ClampSettled { g: self }
        }
    }

    impl ClampSettled<'_> {
        pub const fn value(&self) -> i8 {
            self.g.value
        }
        pub const fn value_changed(&self) -> bool {
            self.g.value_changed
        }
        #[must_use]
        pub const fn to_outputs(&self) -> ClampOutputs {
            ClampOutputs { value: self.g.value }
        }
    }

    graph_runtime::impl_graph!(Clamp, ClampInputs, ClampOutputs, ClampSettled, Mismatch, result, Infallible, ok, view);
}

// ================================================================ room: { w: Int32, h: Int32, left: w % h }

pub mod room {
    use super::*;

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

    /// `left: w % h` is empty: `h` is 0.
    pub const LEFT_EMPTY: Mismatch = Mismatch::at(1, 0);

    /// `w % h`. `wrapping_rem` is exact here: the one case where `%` overflows,
    /// `i32::MIN % -1`, has the remainder 0, which is what it gives (checked when compiling).
    const fn left(w: i32, h: NonZeroI32) -> i32 {
        w.wrapping_rem(h.get())
    }
    const _: () = assert!(i32::MIN.wrapping_rem(-1) == 0);

    impl Room {
        pub const fn new(inputs: RoomInputs) -> Result<Room, Mismatch> {
            let Some(h) = NonZeroI32::new(inputs.h) else { return Err(LEFT_EMPTY) };
            let w = inputs.w;
            Ok(Room { w, h, left: left(w, h), stale: false, left_changed: false })
        }

        pub const fn set_w(&mut self, v: i32) {
            if self.w != v {
                self.w = v;
                self.stale = true;
            }
        }

        pub const fn set_h(&mut self, v: i32) -> Result<(), Mismatch> {
            let Some(v) = NonZeroI32::new(v) else { return Err(LEFT_EMPTY) };
            if self.h.get() != v.get() {
                self.h = v;
                self.stale = true;
            }
            Ok(())
        }

        pub const fn is_stale(&self) -> bool {
            self.stale
        }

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

        pub const fn settled(&self) -> RoomSettled<'_> {
            RoomSettled { g: self }
        }
    }

    impl RoomSettled<'_> {
        pub const fn left(&self) -> i32 {
            self.g.left
        }
        pub const fn left_changed(&self) -> bool {
            self.g.left_changed
        }
        #[must_use]
        pub const fn to_outputs(&self) -> RoomOutputs {
            RoomOutputs { left: self.g.left }
        }
    }

    graph_runtime::impl_graph!(Room, RoomInputs, RoomOutputs, RoomSettled, Mismatch, result, Infallible, ok, view);
}

// ================================================================ s: { n: Int32, n > 0: true, small: Int8 & n }

pub mod both {
    use super::*;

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

    /// `small: Int8 & n` is empty.
    pub const SMALL_NOT_INT8: Mismatch = Mismatch::at(1, 0);
    /// `n > 0: true` does not hold.
    pub const N_NOT_POSITIVE: Mismatch = Mismatch::at(1, 15);

    /// Both tests as one range `match`. Where both fail (`n < -128`), the error is the one
    /// today's code gives, `SMALL_NOT_INT8` (which is meant is open, REVIEW.md C5).
    const fn door(n: i32) -> Result<i8, Mismatch> {
        match n {
            1..=127 => Ok(n as i8),
            -128..=0 => Err(N_NOT_POSITIVE),
            _ => Err(SMALL_NOT_INT8),
        }
    }

    impl S {
        pub const fn new(inputs: SInputs) -> Result<S, Mismatch> {
            match door(inputs.n) {
                Ok(n) => Ok(S { next: n, small: n, small_changed: false }),
                Err(e) => Err(e),
            }
        }

        pub const fn set_n(&mut self, v: i32) -> Result<(), Mismatch> {
            match door(v) {
                Ok(v) => {
                    self.next = v;
                    Ok(())
                }
                Err(e) => Err(e),
            }
        }

        pub const fn is_stale(&self) -> bool {
            self.next != self.small
        }

        pub const fn settle(&mut self) -> SSettled<'_> {
            self.small_changed = self.next != self.small;
            self.small = self.next;
            SSettled { g: self }
        }

        pub const fn settled(&self) -> SSettled<'_> {
            SSettled { g: self }
        }
    }

    impl SSettled<'_> {
        pub const fn small(&self) -> i8 {
            self.g.small
        }
        pub const fn small_changed(&self) -> bool {
            self.g.small_changed
        }
        #[must_use]
        pub const fn to_outputs(&self) -> SOutputs {
            SOutputs { small: self.g.small }
        }
    }

    graph_runtime::impl_graph!(S, SInputs, SOutputs, SSettled, Mismatch, result, Infallible, ok, view);
}

// ================================================================ the book's clamp, with a `match`: no door

pub mod clamped {
    use super::*;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct ClampInputs {
        pub n: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ClampOutputs {
        pub value: i8,
    }

    /// `n` is read only through `value`, so the setter reduces it: `next` is `value` of the
    /// `n` given last. `set_n(300)` then `set_n(1000)` leaves the struct not stale.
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

    /// The `match`, arm for arm: `m & Int8 => m`, `> 127 => 127`, `_ => -128`.
    const fn value(n: i32) -> i8 {
        match n {
            -128..=127 => n as i8,
            128.. => 127,
            _ => -128,
        }
    }

    impl Clamp {
        #[must_use]
        pub const fn new(inputs: ClampInputs) -> Clamp {
            let v = value(inputs.n);
            Clamp { next: v, value: v, value_changed: false }
        }

        pub const fn set_n(&mut self, v: i32) {
            self.next = value(v);
        }

        pub const fn is_stale(&self) -> bool {
            self.next != self.value
        }

        pub const fn settle(&mut self) -> ClampSettled<'_> {
            self.value_changed = self.next != self.value;
            self.value = self.next;
            ClampSettled { g: self }
        }

        pub const fn settled(&self) -> ClampSettled<'_> {
            ClampSettled { g: self }
        }
    }

    impl ClampSettled<'_> {
        pub const fn value(&self) -> i8 {
            self.g.value
        }
        pub const fn value_changed(&self) -> bool {
            self.g.value_changed
        }
        #[must_use]
        pub const fn to_outputs(&self) -> ClampOutputs {
            ClampOutputs { value: self.g.value }
        }
    }

    graph_runtime::impl_graph!(Clamp, ClampInputs, ClampOutputs, ClampSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/total_door.rs` and `book_rust.rs`

#[test]
fn rule4_clamp_from_rust() {
    use door::*;
    let mut g = Clamp::new(ClampInputs { n: 5 }).expect("5 is an Int8");
    assert_eq!(g.settle().value(), 5);
    assert!(Clamp::new(ClampInputs { n: 300 }).is_err());
    assert!(Clamp::new(ClampInputs { n: -128 }).is_ok());
    assert!(Clamp::new(ClampInputs { n: -129 }).is_err());
}

#[test]
fn rule4_room_with_h_zero_is_refused() {
    use room::*;
    assert!(Room::new(RoomInputs { w: 7, h: 0 }).is_err());
    let mut g = Room::new(RoomInputs { w: 7, h: 2 }).unwrap();
    assert_eq!(g.settle().left(), 1);
    // exact where `%` would overflow
    let mut g = Room::new(RoomInputs { w: i32::MIN, h: -1 }).unwrap();
    assert_eq!(g.settle().left(), 0);
}

#[test]
fn rule4_a_condition_and_a_computed_emptiness_together() {
    use both::*;
    assert_eq!(S::new(SInputs { n: -1 }).err(), Some(N_NOT_POSITIVE), "the condition");
    assert_eq!(S::new(SInputs { n: 300 }).err(), Some(SMALL_NOT_INT8), "the empty field");
    assert_eq!(S::new(SInputs { n: -300 }).err(), Some(SMALL_NOT_INT8), "both");
    let mut g = S::new(SInputs { n: 5 }).unwrap();
    assert_eq!(g.settle().small(), 5);
}

#[test]
fn rule4_a_setter_that_would_empty_the_struct_is_refused_and_keeps_the_old_value() {
    let mut g = door::Clamp::new(door::ClampInputs { n: 5 }).unwrap();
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
    let mut r = room::Room::new(room::RoomInputs { w: 7, h: 3 }).unwrap();
    assert!(r.set_h(0).is_err());
    assert_eq!(r.settle().left(), 1);
}

#[test]
fn rule4_the_books_clamp_with_a_match_builds_without_a_door_test() {
    use clamped::*;
    // `new` returns the struct itself, not a `Result`
    let mut g: Clamp = Clamp::new(ClampInputs { n: 300 });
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
    let mut g = door::Clamp::new(door::ClampInputs { n: 5 }).unwrap();
    g.settle();
    g.set_n(-7).unwrap();
    assert!(g.is_stale());
    assert_eq!(g.settled().value(), 5);
    assert_eq!(g.settle().value(), -7);
    // back to the settled value before a settle: nothing to do
    g.set_n(9).unwrap();
    g.set_n(-7).unwrap();
    assert!(!g.is_stale());
    let mut s = both::S::new(both::SInputs { n: 5 }).unwrap();
    s.set_n(6).unwrap();
    assert_eq!(s.settled().small(), 5);
}

/// `book_rust.rs`, `a_match_on_a_value_from_rust_is_tested_while_running`.
#[test]
fn a_match_on_a_value_from_rust_is_tested_while_running() {
    use clamped::*;
    let mut g = Clamp::new(ClampInputs { n: 5 });
    assert_eq!(g.settle().value(), 5);
    g.set_n(1000);
    assert_eq!(g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(g.settle().value(), -128);
}

#[test]
fn the_door_is_const_capable() {
    const REFUSED: bool = door::Clamp::new(door::ClampInputs { n: 300 }).is_err();
    const VALUE: i8 = match door::Clamp::new(door::ClampInputs { n: -3 }) {
        Ok(mut g) => g.settle().value(),
        Err(_) => 0,
    };
    assert!(REFUSED);
    assert_eq!(VALUE, -3);
    assert!(<room::Room as graph_runtime::Graph>::eval(room::RoomInputs { w: 1, h: 0 }).is_err());
}
