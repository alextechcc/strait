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
//! The door is a range test in `new`; `update` gives `f` a copy of the inputs and makes
//! the struct anew from what `f` leaves (`*self = Self::new(next)?`), so refused, nothing
//! changes. Each setter is `update` for one input. Every output is a cast, a `%` or a
//! `match` on the inputs, cheaper than the test of a cell, so a struct is its inputs alone
//! and each getter works its output out when read (a `const fn`). An input that passed the
//! door keeps its Rust type in the inputs, and what the door proved is used where it is read:
//! `n as i8` is exact once `Int8: n` held, `w % h` cannot divide by 0 once `h != 0` held.
//!
//! A refusal is an associated `const Refusal` of its struct, named for what fails
//! (`Clamp::VALUE_NOT_INT8`). Each struct's items are in a private module named as the
//! program names the struct, re-exported (README, "Where the items go").

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use graph_runtime::Refusal;

pub use clamp::{Clamp, ClampInputs, ClampOutputs};
pub use clamped::{Clamped, ClampedInputs, ClampedOutputs};
pub use room::{Room, RoomInputs, RoomOutputs};
pub use s::{S, SInputs, SOutputs};

// ================================================================ clamp: { n: Int32, value: Int8 & n }

mod clamp {
    use super::Refusal;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct ClampInputs {
        pub n: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ClampOutputs {
        pub value: i8,
    }

    #[derive(Clone, Debug)]
    pub struct Clamp {
        inputs: ClampInputs,
    }

    impl Clamp {
        /// `value: Int8: n` is empty.
        pub const VALUE_NOT_INT8: Refusal =
            Refusal::new("clamp", "n", "`value: Int8: n` is empty: `n` is not an `Int8`", 1, 0);

        /// # Errors
        ///
        /// [`Self::VALUE_NOT_INT8`] when `n` is not an `Int8`.
        pub const fn new(inputs: ClampInputs) -> Result<Self, Refusal> {
            match inputs.n {
                -128..=127 => Ok(Self { inputs }),
                _ => Err(Self::VALUE_NOT_INT8),
            }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ClampInputs {
            &self.inputs
        }

        /// Changes the inputs at once: `Int8: n` is tested on what `f` leaves, and refused,
        /// nothing changes.
        ///
        /// # Errors
        ///
        /// As [`Self::new`].
        pub fn update(&mut self, f: impl FnOnce(&mut ClampInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs;
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }

        /// `update(|i| i.n = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::VALUE_NOT_INT8`] when `v` is not an `Int8`; the struct keeps the old `n`.
        pub fn set_n(&mut self, v: i32) -> Result<(), Refusal> {
            self.update(|i| i.n = v)
        }

        /// `n`, an `Int8` since the door: the cast is exact.
        pub const fn value(&self) -> i8 {
            self.inputs.n as i8
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> ClampOutputs {
            ClampOutputs { value: self.value() }
        }
    }

    graph_runtime::impl_graph!(Clamp, ClampInputs, ClampOutputs, Refusal, result);
}

// ================================================================ room: { w: Int32, h: Int32, left: w % h }

mod room {
    use super::Refusal;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RoomInputs {
        pub w: i32,
        pub h: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RoomOutputs {
        pub left: i32,
    }

    #[derive(Clone, Debug)]
    pub struct Room {
        inputs: RoomInputs,
    }

    // `wrapping_rem` is exact for `left`: the one case where `%` overflows, `i32::MIN % -1`,
    // has the remainder 0, which is what it gives.
    const _: () = assert!(i32::MIN.wrapping_rem(-1) == 0);

    impl Room {
        /// `left: w % h` is empty: `h` is 0.
        pub const LEFT_EMPTY: Refusal =
            Refusal::new("room", "h", "`left: w % h` is empty: `h != 0` does not hold", 1, 0);

        /// # Errors
        ///
        /// [`Self::LEFT_EMPTY`] when `h` is 0.
        pub const fn new(inputs: RoomInputs) -> Result<Self, Refusal> {
            if inputs.h == 0 {
                return Err(Self::LEFT_EMPTY);
            }
            Ok(Self { inputs })
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &RoomInputs {
            &self.inputs
        }

        /// Changes the inputs at once: `h != 0` is tested on what `f` leaves, and refused,
        /// nothing changes.
        ///
        /// # Errors
        ///
        /// As [`Self::new`].
        pub fn update(&mut self, f: impl FnOnce(&mut RoomInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs;
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }

        /// `update(|i| i.w = v)`, which no test reads: it cannot be refused.
        pub const fn set_w(&mut self, v: i32) {
            self.inputs.w = v;
        }

        /// `update(|i| i.h = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::LEFT_EMPTY`] when `v` is 0; the struct keeps the old `h`.
        pub fn set_h(&mut self, v: i32) -> Result<(), Refusal> {
            self.update(|i| i.h = v)
        }

        /// `w % h`, `h` not 0 since the door.
        pub const fn left(&self) -> i32 {
            self.inputs.w.wrapping_rem(self.inputs.h)
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> RoomOutputs {
            RoomOutputs { left: self.left() }
        }
    }

    graph_runtime::impl_graph!(Room, RoomInputs, RoomOutputs, Refusal, result);
}

// ================================================================ s: { n: Int32, n > 0: true, small: Int8 & n }

mod s {
    use super::Refusal;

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
        inputs: SInputs,
    }

    impl S {
        /// `small: Int8: n` is empty.
        pub const SMALL_NOT_INT8: Refusal =
            Refusal::new("s", "n", "`small: Int8: n` is empty: `n` is not an `Int8`", 1, 0);
        /// `n > 0: true` does not hold.
        pub const N_NOT_POSITIVE: Refusal =
            Refusal::new("s", "n", "`n > 0: true` does not hold", 1, 15);

        /// Both tests as one range `match`. Where both fail (`n < -128`), the error is the
        /// one today's code gives, `SMALL_NOT_INT8` (which is meant is open, REVIEW.md C5).
        ///
        /// # Errors
        ///
        /// [`Self::N_NOT_POSITIVE`] when `n <= 0` and `n` is an `Int8`, else
        /// [`Self::SMALL_NOT_INT8`] when `n` is not an `Int8`.
        pub const fn new(inputs: SInputs) -> Result<Self, Refusal> {
            match inputs.n {
                1..=127 => Ok(Self { inputs }),
                -128..=0 => Err(Self::N_NOT_POSITIVE),
                _ => Err(Self::SMALL_NOT_INT8),
            }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &SInputs {
            &self.inputs
        }

        /// Changes the inputs at once: both tests are made on what `f` leaves, and refused,
        /// nothing changes.
        ///
        /// # Errors
        ///
        /// As [`Self::new`].
        pub fn update(&mut self, f: impl FnOnce(&mut SInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs;
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }

        /// `update(|i| i.n = v)`.
        ///
        /// # Errors
        ///
        /// As [`Self::new`]; the struct keeps the old `n`.
        pub fn set_n(&mut self, v: i32) -> Result<(), Refusal> {
            self.update(|i| i.n = v)
        }

        /// `n`, an `Int8` since the door: the cast is exact.
        pub const fn small(&self) -> i8 {
            self.inputs.n as i8
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> SOutputs {
            SOutputs { small: self.small() }
        }
    }

    graph_runtime::impl_graph!(S, SInputs, SOutputs, Refusal, result);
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

    #[derive(Clone, Debug)]
    pub struct Clamped {
        inputs: ClampedInputs,
    }

    impl Clamped {
        #[must_use]
        pub const fn new(inputs: ClampedInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ClampedInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut ClampedInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: i32) {
            self.update(|i| i.n = v);
        }

        /// The `match`, arm for arm: `m: Int8 => m`, `> 127 => 127`, `_ => -128`.
        pub const fn value(&self) -> i8 {
            match self.inputs.n {
                n @ -128..=127 => n as i8,
                128.. => 127,
                _ => -128,
            }
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> ClampedOutputs {
            ClampedOutputs { value: self.value() }
        }
    }

    graph_runtime::impl_graph!(Clamped, ClampedInputs, ClampedOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/door_checks.rs` and `book_rust.rs`

#[test]
fn rule4_clamp_from_rust() {
    let g = Clamp::new(ClampInputs { n: 5 }).expect("5 is an Int8");
    assert_eq!(g.value(), 5);
    assert!(Clamp::new(ClampInputs { n: 300 }).is_err());
    assert!(Clamp::new(ClampInputs { n: -128 }).is_ok());
    assert!(Clamp::new(ClampInputs { n: -129 }).is_err());
}

#[test]
fn rule4_room_with_h_zero_is_refused() {
    assert!(Room::new(RoomInputs { w: 7, h: 0 }).is_err());
    let g = Room::new(RoomInputs { w: 7, h: 2 }).unwrap();
    assert_eq!(g.left(), 1);
    // exact where `%` would overflow
    let g = Room::new(RoomInputs { w: i32::MIN, h: -1 }).unwrap();
    assert_eq!(g.left(), 0);
}

#[test]
fn rule4_a_condition_and_a_computed_emptiness_together() {
    assert_eq!(S::new(SInputs { n: -1 }).err(), Some(S::N_NOT_POSITIVE), "the condition");
    assert_eq!(S::new(SInputs { n: 300 }).err(), Some(S::SMALL_NOT_INT8), "the empty field");
    assert_eq!(S::new(SInputs { n: -300 }).err(), Some(S::SMALL_NOT_INT8), "both");
    let g = S::new(SInputs { n: 5 }).unwrap();
    assert_eq!(g.small(), 5);
}

#[test]
fn rule4_a_setter_that_would_empty_the_struct_is_refused_and_keeps_the_old_value() {
    let mut g = Clamp::new(ClampInputs { n: 5 }).unwrap();
    assert_eq!(g.set_n(300), Err(Clamp::VALUE_NOT_INT8));
    assert_eq!(*g.inputs(), ClampInputs { n: 5 });
    assert_eq!(g.value(), 5);
    g.set_n(-7).unwrap();
    assert_eq!(g.value(), -7);
    let mut r = Room::new(RoomInputs { w: 7, h: 3 }).unwrap();
    assert!(r.set_h(0).is_err());
    assert_eq!(r.left(), 1);
    r.set_w(8);
    assert_eq!(r.left(), 2);
    let mut s = S::new(SInputs { n: 5 }).unwrap();
    assert_eq!(s.set_n(0), Err(S::N_NOT_POSITIVE));
    assert_eq!(s.to_outputs(), SOutputs { small: 5 });
}

#[test]
fn rule4_the_books_clamp_with_a_match_builds_without_a_door_test() {
    // `new` returns the struct itself, not a `Result`
    let mut g: Clamped = Clamped::new(ClampedInputs { n: 300 });
    assert_eq!(g.value(), 127);
    g.set_n(-1000);
    assert_eq!(g.value(), -128);
}

/// `book_rust.rs`, `a_match_on_a_value_from_rust_is_tested_while_running`.
#[test]
fn a_match_on_a_value_from_rust_is_tested_while_running() {
    let mut g = Clamped::new(ClampedInputs { n: 5 });
    assert_eq!(g.value(), 5);
    g.set_n(1000);
    assert_eq!(g.value(), 127);
    g.set_n(-1000);
    assert_eq!(g.value(), -128);
}

/// Several inputs changed together are tested together; refused, the struct keeps its
/// inputs, and so its outputs.
#[test]
fn an_update_is_tested_whole_and_refused_whole() {
    let mut r = Room::new(RoomInputs { w: 7, h: 3 }).unwrap();
    assert_eq!(r.left(), 1);
    assert_eq!(
        r.update(|i| {
            i.w = 9;
            i.h = 0;
        }),
        Err(Room::LEFT_EMPTY)
    );
    assert_eq!(*r.inputs(), RoomInputs { w: 7, h: 3 });
    assert_eq!(r.left(), 1);
    r.update(|i| {
        i.w = 9;
        i.h = 5;
    })
    .unwrap();
    assert_eq!(r.left(), 4);
    let e = S::new(SInputs { n: -1 }).unwrap_err();
    assert_eq!((e.set, e.inputs), ("s", "n"));
    assert_eq!(e.to_string(), "`s` refuses `n`: `n > 0: true` does not hold (line 1, column 15)");
    let mut c = Clamped::new(ClampedInputs { n: 300 });
    c.update(|i| i.n += 1);
    assert_eq!(c.inputs().n, 301);
    assert_eq!(c.value(), 127, "301 clamps to 127 too");
}

#[test]
fn the_door_is_const_capable() {
    const REFUSED: bool = Clamp::new(ClampInputs { n: 300 }).is_err();
    const VALUE: i8 = match Clamp::new(ClampInputs { n: -3 }) {
        Ok(g) => g.value(),
        Err(_) => 0,
    };
    assert!(REFUSED);
    assert_eq!(VALUE, -3);
    assert!(<Room as graph_runtime::Graph>::eval(RoomInputs { w: 1, h: 0 }).is_err());
}
