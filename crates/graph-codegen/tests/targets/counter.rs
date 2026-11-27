//! Target: the counter's `update` (book, State: "Reducers"), exported on its own: what one
//! message does to the count. The Messages runner cell (`runners/messages.rs`) runs over this.
//!
//! The expansion as `graph!` writes it, with `::graph_ui::Interface` derived for what crosses
//! the door (as `thermostat_ui.rs` has it). `Count` is a set narrower than its Rust type, so
//! it is a type of its own, `Count(i32)`, that only `new` makes from a number and that
//! refuses one not in the set; `was` is given as one, and `now` is one. With that, `step`
//! has nothing left to test: its `new` and its setters cannot fail.
//!
//! `now` is a `match` and a comparison, cheaper than the test of a cell, so `Step` is its
//! inputs alone and `now()` works it out when read.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Count: 0..=999;
Inc: tag;
Reset: tag;
step: { was: Count, message: Inc | Reset,
    now: Count: match message {
        Inc   => [was + 1, 999].min,
        Reset => 0,
    },
};
export step;
"#;

/// `Count`: `0..=999`. A value of it is one of the set: `new` tests it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default, ::graph_ui::Interface)]
#[interface(new)]
pub struct Count(i32);
impl Count {
    /// A value is refused when it is not in `Count`.
    pub const REFUSAL: ::graph_runtime::Refusal =
        ::graph_runtime::Refusal::new("Count", "", "`0..=999` does not hold", 1, 7);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `0..=999`.
    pub const fn new(v: i32) -> Result<Self, ::graph_runtime::Refusal> {
        match v {
            0..=999 => Ok(Self(v)),
            _ => Err(Self::REFUSAL),
        }
    }
    /// The number.
    pub const fn get(self) -> i32 {
        self.0
    }
}
pub use step::*;
mod step {
    use super::Count;
    #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, ::graph_ui::Interface)]
    pub struct Inc;
    #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, ::graph_ui::Interface)]
    pub struct Reset;
    /// A value or one of some tags (book section 12).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub enum StepMessage {
        Inc,
        Reset,
    }
    #[derive(Clone, Debug)]
    pub struct Step {
        inputs: StepInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub struct StepInputs {
        pub message: StepMessage,
        pub was: Count,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub struct StepOutputs {
        pub now: Count,
    }
    impl Step {
        /// The inputs are of their sets' types, so there is nothing left to test.
        #[must_use]
        pub const fn new(inputs: StepInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &StepInputs {
            &self.inputs
        }
        /// Changes the inputs at once (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut StepInputs)) {
            f(&mut self.inputs);
        }
        /// `update(|i| i.message = v)`.
        pub fn set_message(&mut self, v: StepMessage) {
            self.update(|i| i.message = v);
        }
        /// `update(|i| i.was = v)`.
        pub fn set_was(&mut self, v: Count) {
            self.update(|i| i.was = v);
        }
        /// `now`: in `Count` for every `was` in it (proven when compiling), so made as one.
        /// Not worth a cell.
        pub const fn now(&self) -> Count {
            let was = self.inputs.was.0;
            match self.inputs.message {
                StepMessage::Inc => Count(if was + 1 < 999 { was + 1 } else { 999 }),
                StepMessage::Reset => Count(0),
            }
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> StepOutputs {
            StepOutputs { now: self.now() }
        }
    }
    ::graph_runtime::impl_graph!(Step, StepInputs, StepOutputs, ::core::convert::Infallible, ok);
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_runtime::Graph;

    /// The book's table: +1, +1, reset.
    #[test]
    fn the_clicks_of_the_book() {
        let mut was = Count::default();
        for (message, now) in [(StepMessage::Inc, 1), (StepMessage::Inc, 2), (StepMessage::Reset, 0)] {
            was = Step::eval(StepInputs { message, was }).unwrap().now;
            assert_eq!(was.get(), now);
        }
        let top = Count::new(999).unwrap();
        assert_eq!(Step::eval(StepInputs { message: StepMessage::Inc, was: top }).unwrap().now, top);
        // a value not in `Count` is not a `Count`: refused where it is made, naming the set
        let e = Count::new(1000).unwrap_err();
        assert_eq!(e.set, "Count");
        assert_eq!(e.to_string(), "not in `Count`: `0..=999` does not hold (line 1, column 7)");
        // nothing is left for the struct to refuse
        let mut s = Step::new(StepInputs { message: StepMessage::Inc, was: top });
        assert_eq!(s.now(), top);
        s.update(|i| {
            i.message = StepMessage::Reset;
            i.was = Count::new(5).unwrap();
        });
        assert_eq!(s.now().get(), 0);
        s.set_message(StepMessage::Inc);
        assert_eq!(s.to_outputs().now.get(), 6);
    }
}
