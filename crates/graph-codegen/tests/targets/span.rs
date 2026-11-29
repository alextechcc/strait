//! Target for an exported struct with inputs and a condition and nothing to work out
//! (`crates/graph/tests/export_fields.rs`):
//!
//! ```text
//! Span: { lo: Int32, hi: Int32, lo <= hi: true };
//! Span.build.visible: true;
//! ```
//!
//! A `Span` is a pair with `lo <= hi`: the condition is part of what a `Span` is, so Rust may
//! not make one where it does not hold. It is a struct Rust runs like any struct with
//! conditions (`clamp.rs`): its inputs are private, `new` tests the condition and refuses,
//! `update` tests what `f` leaves, and `inputs()` reads them. It has no outputs, so its
//! `SpanOutputs` has no fields.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use span::{Span, SpanInputs, SpanOutputs};

mod span {
    use graph_runtime::Refusal;

    // `Default`: the default inputs, `(0, 0)`, hold `lo <= hi`
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct SpanInputs {
        pub lo: i32,
        pub hi: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SpanOutputs {}

    #[derive(Clone, Debug)]
    pub struct Span {
        inputs: SpanInputs,
    }

    impl Span {
        /// `lo <= hi: true` does not hold (named by where it is written, as in `members.rs`).
        pub const CONDITION_1_30: Refusal =
            Refusal::new("Span", "lo, hi", "`lo <= hi: true` does not hold", 1, 30);

        /// # Errors
        ///
        /// [`Self::CONDITION_1_30`] when `lo > hi`.
        pub const fn new(inputs: SpanInputs) -> Result<Self, Refusal> {
            if inputs.lo <= inputs.hi {
                Ok(Self { inputs })
            } else {
                Err(Self::CONDITION_1_30)
            }
        }

        /// The inputs, which hold `lo <= hi`.
        pub const fn inputs(&self) -> &SpanInputs {
            &self.inputs
        }

        /// Changes the inputs at once: the condition is tested on what `f` leaves, and
        /// refused, nothing changes.
        ///
        /// # Errors
        ///
        /// As [`Self::new`].
        pub fn update(&mut self, f: impl FnOnce(&mut SpanInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs;
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }

        /// `update(|i| i.lo = v)`.
        ///
        /// # Errors
        ///
        /// As [`Self::new`]; the struct keeps the old `lo`.
        pub fn set_lo(&mut self, v: i32) -> Result<(), Refusal> {
            self.update(|i| i.lo = v)
        }

        /// `update(|i| i.hi = v)`.
        ///
        /// # Errors
        ///
        /// As [`Self::new`]; the struct keeps the old `hi`.
        pub fn set_hi(&mut self, v: i32) -> Result<(), Refusal> {
            self.update(|i| i.hi = v)
        }

        /// The outputs by value: there are none.
        #[must_use]
        pub fn to_outputs(&self) -> SpanOutputs {
            SpanOutputs {}
        }
    }

    graph_runtime::impl_graph!(Span, SpanInputs, SpanOutputs, Refusal, result);
}

// ---- the scenarios (`crates/graph/tests/export_fields.rs`)

#[test]
fn a_span_with_lo_above_hi_is_refused() {
    assert!(Span::new(SpanInputs { lo: 3, hi: 2 }).is_err());
    let mut s = Span::new(SpanInputs { lo: 2, hi: 2 }).unwrap();
    assert_eq!(*s.inputs(), SpanInputs { lo: 2, hi: 2 });
    assert_eq!(s.set_lo(5), Err(Span::CONDITION_1_30));
    assert_eq!(*s.inputs(), SpanInputs { lo: 2, hi: 2 });
    s.set_hi(i32::MAX).unwrap();
    s.set_lo(i32::MIN).unwrap();
    assert_eq!(*s.inputs(), SpanInputs { lo: i32::MIN, hi: i32::MAX });
    assert!(<Span as graph_runtime::Graph>::eval(SpanInputs { lo: 1, hi: 0 }).is_err());
}
