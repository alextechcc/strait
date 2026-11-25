// Target: the Messages runner cell of the counter's `update` (`counter.rs`). `step` is in the
// set the prelude's `run` takes as its `update` (`{ was: _, message: _, now: _ }`), and its
// `now` is kept as the next message's `was`: the model. Each run is one message; the model is
// the runner's state, shown after each run and restored after a rebuild.
// `graph_codegen::runner::cell(Some(Kind::Messages), …)` writes this
// (`the_messages_cell_matches_its_target`).

use graph_runtime::Graph;
use graph_ui::{runner, Interface};
use notebook::*;

/// What is kept from one message to the next: the model, once a message has come.
#[derive(Default, Interface)]
pub struct App {
    model: Option<Count>,
}

/// What a message gives: each exported struct's outputs.
#[derive(Interface)]
pub struct Out {
    pub step: StepOutputs,
}

#[runner(state)]
impl App {
    /// Each parameter is an input the notebook gives. `was` is the model before the first
    /// message: it is read then only.
    pub fn run(&mut self, message: StepMessage, was: Count) -> Result<Out, String> {
        let was = self.model.unwrap_or(was);
        let step = Step::eval(StepInputs { message, was }).map_err(|e| format!("step: {e}"))?;
        self.model = Some(step.now);
        Ok(Out { step })
    }
}
