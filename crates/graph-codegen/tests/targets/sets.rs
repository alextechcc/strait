//! Targets for exported sets of many values (book, "What the compiler makes"):
//!
//! ```text
//! Percent: in 0..=100;
//! Byte:    in 0..=255;
//! level:   Int32 & >= 0;
//! Unit:    Float64 & >= 0.0 & <= 1.0;
//! export Percent; export Byte; export level; export Unit;
//! ```
//!
//! A set of many values has no value of its own to be a constant; its Rust form is the Rust
//! type its members have, named for the set, as `Window` names its pool in `monitor.rs`, and,
//! when the set is narrower than the type, a `const fn` that tests a value of that type. No
//! newtype: a struct's door takes a value of the plain type (`PInputs { n: i32 }`) and tests
//! it there, so a newtype would be a second door for the same values, with a conversion at
//! every use. Rust code that wants to know before it gives a value asks the `fn`.
//!
//! A range test is a range pattern; a bound on one side is a comparison. `Byte` is every
//! `u8`: nothing to test, so no `fn`. A name written in lower case is named in UpperCamel
//! for its type and in snake case for its test.

/// `Percent`: `in 0..=100`.
pub type Percent = i32;
/// Whether a value of [`Percent`] is in `Percent`.
#[must_use]
pub const fn is_percent(x: i32) -> bool {
    matches!(x, 0..=100)
}

/// `Byte`: `in 0..=255`.
/// Every value of the type is in the set.
pub type Byte = u8;

/// `level`: `Int32 & >= 0`.
pub type Level = i32;
/// Whether a value of [`Level`] is in `level`.
#[must_use]
pub const fn is_level(x: i32) -> bool {
    x >= 0
}

/// `Unit`: `Float64 & >= 0.0 & <= 1.0`.
pub type Unit = f64;
/// Whether a value of [`Unit`] is in `Unit`.
#[must_use]
pub const fn is_unit(x: f64) -> bool {
    x >= 0.0 && x <= 1.0
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn a_set_is_its_type_and_its_test() {
    let p: Percent = 42;
    assert!(is_percent(p));
    assert!(!is_percent(101));
    assert!(!is_percent(-1));
    let b: Byte = 255;
    assert_eq!(b, u8::MAX);
    assert!(is_level(0) && !is_level(-1));
    assert!(is_unit(0.5) && !is_unit(1.5) && !is_unit(f64::NAN));
}

#[test]
fn the_tests_are_const() {
    const OK: bool = is_percent(100) && is_level(i32::MAX) && is_unit(1.0);
    assert!(OK);
}
