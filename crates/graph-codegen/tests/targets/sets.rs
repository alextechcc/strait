//! Targets for exported sets of many values (book, "What the compiler makes"):
//!
//! ```text
//! Percent: in 0..=100;
//! Byte:    in 0..=255;
//! level:   Int32: >= 0;
//! Unit:    F64: >= 0.0: <= 1.0;
//! Percent.build.visible: true; Byte.build.visible: true; level.build.visible: true; Unit.build.visible: true;
//! ```
//!
//! A set narrower than the Rust type its members have is a type of its own (the designer,
//! 2026-11-24: "parse, don't validate"): a struct of one private field that only its `new`
//! makes, and `new` refuses a value not in the set, naming it. So a `Percent` is always in
//! `0..=100`, and whatever takes one has nothing left to test. `get` gives the value back.
//! A set that is every value of its Rust type has nothing to test: it is that type, named
//! (`Byte` is `u8`), with no wrapper.
//!
//! A range test is a range pattern; a bound on one side is a comparison. A name written in
//! lower case is named in UpperCamel for its type.

use graph_runtime::Refusal;

/// `Percent`: `in 0..=100`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Percent(i32);
impl Percent {
    /// A value is refused when it is not in `Percent`.
    pub const REFUSAL: Refusal = Refusal::new("Percent", "", "`in 0..=100` does not hold", 1, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `Percent`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        match v {
            0..=100 => Ok(Self(v)),
            _ => Err(Self::REFUSAL),
        }
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// `Byte`: `in 0..=255`.
/// Every value of the type is in the set.
pub type Byte = u8;

/// `level`: `Int32: >= 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Level(i32);
impl Level {
    /// A value is refused when it is not in `level`.
    pub const REFUSAL: Refusal = Refusal::new("level", "", "`x >= 0` does not hold", 3, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `level`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        if v >= 0 { Ok(Self(v)) } else { Err(Self::REFUSAL) }
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// `Unit`: `F64: >= 0.0: <= 1.0`.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct Unit(f64);
impl Unit {
    /// A value is refused when it is not in `Unit`.
    pub const REFUSAL: Refusal = Refusal::new("Unit", "", "`x >= 0.0 && x <= 1.0` does not hold", 4, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `Unit`.
    pub const fn new(v: f64) -> Result<Self, Refusal> {
        if v >= 0.0 && v <= 1.0 { Ok(Self(v)) } else { Err(Self::REFUSAL) }
    }
    /// The value.
    pub const fn get(self) -> f64 {
        self.0
    }
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn a_set_narrower_than_its_type_is_a_type_of_its_own() {
    let p = Percent::new(42).unwrap();
    assert_eq!(p.get(), 42);
    assert_eq!(Percent::new(101), Err(Percent::REFUSAL));
    assert!(Percent::new(-1).is_err());
    assert_eq!(Percent::new(101).unwrap_err().to_string(), "not in `Percent`: `in 0..=100` does not hold (line 1, column 0)");
    let b: Byte = 255;
    assert_eq!(b, u8::MAX);
    assert!(Level::new(0).is_ok() && Level::new(-1).is_err());
    assert!(Unit::new(0.5).is_ok() && Unit::new(1.5).is_err() && Unit::new(f64::NAN).is_err());
}

#[test]
fn the_types_are_const() {
    const OK: bool = Percent::new(100).is_ok() && Level::new(i32::MAX).is_ok() && Unit::new(1.0).is_ok();
    const HALF: f64 = match Unit::new(0.5) {
        Ok(u) => u.get(),
        Err(_) => 0.0,
    };
    assert!(OK);
    assert_eq!(HALF, 0.5);
}
