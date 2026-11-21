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
//! value. An input proven narrower at the door is kept at its narrow type (`n: i8`), and
//! then the output is that input, with no conversion left. All `const`.

use crate::graph_runtime; // see targets.rs
use graph_runtime::{Mismatch, Site};

/// A refusal at a line and column of the program (where the set was said).
const fn mismatch(line: u32, column: u32) -> Mismatch {
    Mismatch { site: Site { line, column } }
}

/// `Int8 & n` for an `Int32` `n`: the value, or `None` when there is none.
const fn int8(n: i32) -> Option<i8> {
    if n >= i8::MIN as i32 && n <= i8::MAX as i32 {
        Some(n as i8)
    } else {
        None
    }
}

/// The `Graph` impl is the same for each struct here, apart from its error types.
macro_rules! graph_impl {
    ($g:ident, $inputs:ident, $outputs:ident, $settled:ident, $err:ty, $new:expr) => {
        impl graph_runtime::Graph for $g {
            type Inputs = $inputs;
            type Outputs = $outputs;
            type Settled<'a> = $settled<'a>;
            type InputError = $err;
            type Trap = core::convert::Infallible;
            fn try_new(inputs: $inputs) -> Result<Self, $err> {
                $new(inputs)
            }
            fn try_settle(&mut self) -> Result<$settled<'_>, Self::Trap> {
                Ok(self.settle())
            }
            fn last_settled(&self) -> Option<$settled<'_>> {
                self.settled()
            }
            fn needs_settle(&self) -> bool {
                self.is_stale()
            }
            fn outputs(&mut self) -> Result<$outputs, Self::Trap> {
                Ok(self.settle().to_outputs())
            }
        }
    };
}

// ================================================================ clamp: { n: Int32, value: Int8 & n }

pub mod door {
    use super::*;

    pub struct ClampInputs {
        pub n: i32,
    }

    #[derive(Clone, Debug)]
    pub struct ClampOutputs {
        pub value: i8,
    }

    /// `value` is `n` itself, so `n` is the one field kept; its output is a look at it.
    pub struct Clamp {
        n: i8,
        stale: bool,
        value_changed: bool,
    }

    pub struct ClampSettled<'a> {
        g: &'a Clamp,
    }

    const REFUSED: Mismatch = mismatch(1, 0);

    impl Clamp {
        pub const fn new(inputs: ClampInputs) -> Result<Clamp, Mismatch> {
            match int8(inputs.n) {
                Some(n) => Ok(Clamp { n, stale: false, value_changed: false }),
                None => Err(REFUSED),
            }
        }

        pub const fn set_n(&mut self, v: i32) -> Result<(), Mismatch> {
            let Some(v) = int8(v) else { return Err(REFUSED) };
            if self.n != v {
                self.n = v;
                self.stale = true;
            }
            Ok(())
        }

        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Nothing to work out: `value` is `n`. The settle only says whether it changed.
        pub const fn settle(&mut self) -> ClampSettled<'_> {
            self.value_changed = self.stale;
            self.stale = false;
            ClampSettled { g: self }
        }

        pub const fn settled(&self) -> Option<ClampSettled<'_>> {
            Some(ClampSettled { g: self })
        }
    }

    impl ClampSettled<'_> {
        pub const fn value(&self) -> &i8 {
            &self.g.n
        }
        pub const fn value_changed(&self) -> bool {
            self.g.value_changed
        }
        pub const fn to_outputs(&self) -> ClampOutputs {
            ClampOutputs { value: self.g.n }
        }
    }

    graph_impl!(Clamp, ClampInputs, ClampOutputs, ClampSettled, Mismatch, Clamp::new);
}

// ================================================================ room: { w: Int32, h: Int32, left: w % h }

pub mod room {
    use super::*;

    pub struct RoomInputs {
        pub w: i32,
        pub h: i32,
    }

    #[derive(Clone, Debug)]
    pub struct RoomOutputs {
        pub left: i32,
    }

    pub struct Room {
        w: i32,
        h: i32,
        left: i32,
        stale: bool,
        left_changed: bool,
    }

    pub struct RoomSettled<'a> {
        g: &'a Room,
    }

    const REFUSED: Mismatch = mismatch(1, 0);

    /// `w % h`, `h` not 0. `wrapping_rem` is exact here: the one case where `%` overflows,
    /// `i32::MIN % -1`, has the remainder 0, which is what it gives.
    const fn left(w: i32, h: i32) -> i32 {
        w.wrapping_rem(h)
    }

    impl Room {
        pub const fn new(inputs: RoomInputs) -> Result<Room, Mismatch> {
            let RoomInputs { w, h } = inputs;
            if h == 0 {
                return Err(REFUSED);
            }
            Ok(Room { w, h, left: left(w, h), stale: false, left_changed: false })
        }

        pub const fn set_w(&mut self, v: i32) {
            if self.w != v {
                self.w = v;
                self.stale = true;
            }
        }

        pub const fn set_h(&mut self, v: i32) -> Result<(), Mismatch> {
            if v == 0 {
                return Err(REFUSED);
            }
            if self.h != v {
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

        pub const fn settled(&self) -> Option<RoomSettled<'_>> {
            Some(RoomSettled { g: self })
        }
    }

    impl RoomSettled<'_> {
        pub const fn left(&self) -> &i32 {
            &self.g.left
        }
        pub const fn left_changed(&self) -> bool {
            self.g.left_changed
        }
        pub const fn to_outputs(&self) -> RoomOutputs {
            RoomOutputs { left: self.g.left }
        }
    }

    graph_impl!(Room, RoomInputs, RoomOutputs, RoomSettled, Mismatch, Room::new);
}

// ================================================================ s: { n: Int32, n > 0: true, small: Int8 & n }

pub mod both {
    use super::*;

    pub struct SInputs {
        pub n: i32,
    }

    #[derive(Clone, Debug)]
    pub struct SOutputs {
        pub small: i8,
    }

    pub struct S {
        n: i8,
        stale: bool,
        small_changed: bool,
    }

    pub struct SSettled<'a> {
        g: &'a S,
    }

    /// Both tests, in the order the program says them: `Int8 & n`, then `n > 0`.
    const fn door(n: i32) -> Result<i8, Mismatch> {
        match int8(n) {
            None => Err(mismatch(1, 0)),
            Some(n) if n <= 0 => Err(mismatch(1, 15)),
            Some(n) => Ok(n),
        }
    }

    impl S {
        pub const fn new(inputs: SInputs) -> Result<S, Mismatch> {
            match door(inputs.n) {
                Ok(n) => Ok(S { n, stale: false, small_changed: false }),
                Err(e) => Err(e),
            }
        }

        pub const fn set_n(&mut self, v: i32) -> Result<(), Mismatch> {
            let v = match door(v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            if self.n != v {
                self.n = v;
                self.stale = true;
            }
            Ok(())
        }

        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        pub const fn settle(&mut self) -> SSettled<'_> {
            self.small_changed = self.stale;
            self.stale = false;
            SSettled { g: self }
        }

        pub const fn settled(&self) -> Option<SSettled<'_>> {
            Some(SSettled { g: self })
        }
    }

    impl SSettled<'_> {
        pub const fn small(&self) -> &i8 {
            &self.g.n
        }
        pub const fn small_changed(&self) -> bool {
            self.g.small_changed
        }
        pub const fn to_outputs(&self) -> SOutputs {
            SOutputs { small: self.g.n }
        }
    }

    graph_impl!(S, SInputs, SOutputs, SSettled, Mismatch, S::new);
}

// ================================================================ the book's clamp, with a `match`: no door

pub mod clamped {
    use super::*;

    pub struct ClampInputs {
        pub n: i32,
    }

    #[derive(Clone, Debug)]
    pub struct ClampOutputs {
        pub value: i8,
    }

    pub struct Clamp {
        n: i32,
        value: i8,
        stale: bool,
        value_changed: bool,
    }

    pub struct ClampSettled<'a> {
        g: &'a Clamp,
    }

    /// The `match`: `m & Int8 => m`, `> 127 => 127`, `_ => -128`.
    const fn value(n: i32) -> i8 {
        match int8(n) {
            Some(m) => m,
            None if n > 127 => 127,
            None => -128,
        }
    }

    impl Clamp {
        pub const fn new(inputs: ClampInputs) -> Clamp {
            Clamp { n: inputs.n, value: value(inputs.n), stale: false, value_changed: false }
        }

        pub const fn set_n(&mut self, v: i32) {
            if self.n != v {
                self.n = v;
                self.stale = true;
            }
        }

        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        pub const fn settle(&mut self) -> ClampSettled<'_> {
            self.value_changed = false;
            if self.stale {
                let v = value(self.n);
                self.value_changed = v != self.value;
                self.value = v;
                self.stale = false;
            }
            ClampSettled { g: self }
        }

        pub const fn settled(&self) -> Option<ClampSettled<'_>> {
            Some(ClampSettled { g: self })
        }
    }

    impl ClampSettled<'_> {
        pub const fn value(&self) -> &i8 {
            &self.g.value
        }
        pub const fn value_changed(&self) -> bool {
            self.g.value_changed
        }
        pub const fn to_outputs(&self) -> ClampOutputs {
            ClampOutputs { value: self.g.value }
        }
    }

    graph_impl!(
        Clamp,
        ClampInputs,
        ClampOutputs,
        ClampSettled,
        core::convert::Infallible,
        |i| Ok(Clamp::new(i))
    );
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/total_door.rs` and `book_rust.rs`

#[test]
fn rule4_clamp_from_rust() {
    use door::*;
    let mut g = Clamp::new(ClampInputs { n: 5 }).expect("5 is an Int8");
    assert_eq!(*g.settle().value(), 5);
    assert!(Clamp::new(ClampInputs { n: 300 }).is_err());
    assert!(Clamp::new(ClampInputs { n: -128 }).is_ok());
    assert!(Clamp::new(ClampInputs { n: -129 }).is_err());
}

#[test]
fn rule4_room_with_h_zero_is_refused() {
    use room::*;
    assert!(Room::new(RoomInputs { w: 7, h: 0 }).is_err());
    let mut g = Room::new(RoomInputs { w: 7, h: 2 }).unwrap();
    assert_eq!(*g.settle().left(), 1);
    // exact where `%` would overflow
    let mut g = Room::new(RoomInputs { w: i32::MIN, h: -1 }).unwrap();
    assert_eq!(*g.settle().left(), 0);
}

#[test]
fn rule4_a_condition_and_a_computed_emptiness_together() {
    use both::*;
    assert_eq!(S::new(SInputs { n: -1 }).err(), Some(mismatch(1, 15)), "the condition");
    assert_eq!(S::new(SInputs { n: 300 }).err(), Some(mismatch(1, 0)), "the empty field");
    let mut g = S::new(SInputs { n: 5 }).unwrap();
    assert_eq!(*g.settle().small(), 5);
}

#[test]
fn rule4_a_setter_that_would_empty_the_struct_is_refused_and_keeps_the_old_value() {
    let mut g = door::Clamp::new(door::ClampInputs { n: 5 }).unwrap();
    assert!(g.set_n(300).is_err());
    {
        let s = g.settle();
        assert_eq!(*s.value(), 5);
        assert!(!s.value_changed());
    }
    g.set_n(-7).unwrap();
    {
        let s = g.settle();
        assert_eq!(*s.value(), -7);
        assert!(s.value_changed());
    }
    let mut r = room::Room::new(room::RoomInputs { w: 7, h: 3 }).unwrap();
    assert!(r.set_h(0).is_err());
    assert_eq!(*r.settle().left(), 1);
}

#[test]
fn rule4_the_books_clamp_with_a_match_builds_without_a_door_test() {
    use clamped::*;
    // `new` returns the struct itself, not a `Result`
    let mut g: Clamp = Clamp::new(ClampInputs { n: 300 });
    assert_eq!(*g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(*g.settle().value(), -128);
}

/// `book_rust.rs`, `a_match_on_a_value_from_rust_is_tested_while_running`.
#[test]
fn a_match_on_a_value_from_rust_is_tested_while_running() {
    use clamped::*;
    let mut g = Clamp::new(ClampInputs { n: 5 });
    assert_eq!(*g.settle().value(), 5);
    g.set_n(1000);
    assert_eq!(*g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(*g.settle().value(), -128);
}

#[test]
fn the_door_is_const_capable() {
    const REFUSED: bool = door::Clamp::new(door::ClampInputs { n: 300 }).is_err();
    const VALUE: i8 = match door::Clamp::new(door::ClampInputs { n: -3 }) {
        Ok(mut g) => *g.settle().value(),
        Err(_) => 0,
    };
    assert!(REFUSED);
    assert_eq!(VALUE, -3);
    use graph_runtime::Graph;
    assert!(room::Room::eval(room::RoomInputs { w: 1, h: 0 }).is_err());
}
