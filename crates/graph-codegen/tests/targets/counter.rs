//! Target: the counter's `update` (book, State: "Reducers"), exported on its own: what one
//! message does to the count. The Messages runner cell (`runners/messages.rs`) runs over this.
//!
//! The expansion as `graph!` writes it, with `::graph_ui::Interface` derived for what crosses
//! the door (as `thermostat_ui.rs` has it) and `[was + 1, 999].min` as Rust's `min`.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Count: 0..=999;
tag Inc;
tag Reset;
step: { was: Count, message: Inc | Reset,
    now: Count: match message {
        Inc   => [was + 1, 999].min,
        Reset => 0,
    },
};
export step;
"#;

pub use step::*;
mod step {
    use ::graph_runtime::Mismatch;
    use ::core::convert::Infallible;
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
        message: StepMessage,
        was: i32,
        now: i32,
        stale: bool,
        now_changed: bool,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub struct StepInputs {
        pub message: StepMessage,
        pub was: i32,
    }
    #[derive(Clone, Copy)]
    pub struct StepSettled<'a> {
        g: &'a Step,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
    pub struct StepOutputs {
        pub now: i32,
    }
    fn door_message(p0: StepMessage) -> bool {
        match &p0 {
            StepMessage::Inc => true,
            StepMessage::Reset => true,
        }
    }
    const fn door_was(p0: i32) -> bool {
        matches!(p0, 0..= 999)
    }
    fn now(message: &StepMessage, was: i32) -> i32 {
        match message {
            StepMessage::Inc => (was + 1).min(999),
            StepMessage::Reset => 0,
        }
    }
    impl Step {
        /// `message` is not in its set.
        pub const MESSAGE_NOT_IN_SET: Mismatch = Mismatch::at(4, 20);
        /// `was` is not in its set: `was >= 0 && was <= 999` does not hold.
        pub const WAS_OUT_OF_RANGE: Mismatch = Mismatch::at(4, 8);
        /// # Errors
        ///
        /// [`Self::MESSAGE_NOT_IN_SET`] when `message` is not in its set.
        /// [`Self::WAS_OUT_OF_RANGE`] when `was >= 0 && was <= 999` does not hold.
        pub fn new(inputs: StepInputs) -> Result<Self, Mismatch> {
            if !door_was(inputs.was) {
                return Err(Self::WAS_OUT_OF_RANGE);
            }
            if !door_message(inputs.message.clone()) {
                return Err(Self::MESSAGE_NOT_IN_SET);
            }
            let StepInputs { message, was } = inputs;
            let now = now(&message, was);
            Ok(Self {
                message,
                was,
                now,
                stale: false,
                now_changed: false,
            })
        }
        /// Set this input, if it is in its set and the struct's conditions
        /// hold; what reads it is worked out again by `settle`.
        ///
        /// # Errors
        ///
        /// [`Self::MESSAGE_NOT_IN_SET`] when `message` is not in its set; the struct keeps the old `message`.
        pub fn set_message(
            &mut self,
            v: impl Into<StepMessage>,
        ) -> Result<(), Mismatch> {
            let v = v.into();
            if !door_message(v.clone()) {
                return Err(Self::MESSAGE_NOT_IN_SET);
            }
            if self.message != v {
                self.message = v;
                self.stale = true;
            }
            Ok(())
        }
        /// Set this input, if it is in its set and the struct's conditions
        /// hold; what reads it is worked out again by `settle`.
        ///
        /// # Errors
        ///
        /// [`Self::WAS_OUT_OF_RANGE`] when `was >= 0 && was <= 999` does not hold; the struct keeps the old `was`.
        pub fn set_was(&mut self, v: i32) -> Result<(), Mismatch> {
            if !door_was(v) {
                return Err(Self::WAS_OUT_OF_RANGE);
            }
            if self.was != v {
                self.was = v;
                self.stale = true;
            }
            Ok(())
        }
        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }
        /// Bring every output up to date with the current inputs.
        pub fn settle(&mut self) -> StepSettled<'_> {
            self.now_changed = false;
            if self.stale {
                let message = &self.message;
                let now = now(&message, self.was);
                self.now_changed = self.now != now;
                self.now = now;
                self.stale = false;
            }
            StepSettled { g: self }
        }
        /// The outputs of the last settle.
        pub const fn settled(&self) -> StepSettled<'_> {
            StepSettled { g: self }
        }
    }
    impl StepSettled<'_> {
        pub const fn now(self) -> i32 {
            self.g.now
        }
        /// Whether this output changed in the last settle.
        pub const fn now_changed(self) -> bool {
            self.g.now_changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> StepOutputs {
            StepOutputs { now: self.g.now }
        }
    }
    ::graph_runtime::impl_graph!(
        Step, StepInputs, StepOutputs, StepSettled, Mismatch, result, Infallible, ok,
        view
    );
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_runtime::Graph;

    /// The book's table: +1, +1, reset.
    #[test]
    fn the_clicks_of_the_book() {
        let mut was = 0;
        for (message, now) in [(StepMessage::Inc, 1), (StepMessage::Inc, 2), (StepMessage::Reset, 0)] {
            was = Step::eval(StepInputs { message, was }).unwrap().now;
            assert_eq!(was, now);
        }
        assert_eq!(Step::eval(StepInputs { message: StepMessage::Inc, was: 999 }).unwrap().now, 999);
        assert!(Step::eval(StepInputs { message: StepMessage::Inc, was: 1000 }).is_err());
    }
}
