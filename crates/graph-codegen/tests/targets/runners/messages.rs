// Target: the Messages runner cell of the counter's `update` (`counter.rs`). `step` is in the
// set the prelude's `run` takes as its `update` (`{ was: _, message: _, now: _ }`), and its
// `now` is kept as the next message's `was`: the model. Each run is one message, given with
// the model in one `update` of the struct, made at the first message and kept; the model is
// the runner's state, shown after each run and restored after a rebuild (the struct is not
// part of the state: restored, it is made again from the model at the next message).
// `graph_codegen::runner::cell(Some(Kind::Messages), …)` writes this
// (`the_messages_cell_matches_its_target`).

use graph_ui::{runner, Interface};
use notebook::*;

/// What is kept from one message to the next: the model, once a message has come, and each
/// exported struct, once made.
#[derive(Default, Interface)]
pub struct App {
    model: Option<Count>,
    #[interface(skip)]
    step: Option<Step>,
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
        let step = match &mut self.step {
            Some(g) => {
                g.update(|i| {
                    i.message = message;
                    i.was = was;
                });
                g
            }
            None => self.step.insert(Step::new(StepInputs { message, was })),
        };
        let step = step.to_outputs();
        self.model = Some(step.now);
        Ok(Out { step })
    }
}
