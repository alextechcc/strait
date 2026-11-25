// Target: the Steps runner cell of the sensor's `monitor` (`monitor.rs`). A struct with kept
// fields (`next: { avg, last, alarm }`) is kept from one run to the next: the first run makes
// it from every input, the kept ones included (where they start); each later run steps it
// (the kept fields become what `next` says) and gives it the inputs that are not kept.
// `graph_codegen::runner::cell(Some(Kind::Steps), …)` writes this
// (`the_steps_cell_matches_its_target`).

use graph_runtime::Graph;
use graph_ui::{runner, Interface};
use notebook::*;

/// What is kept from one step to the next: each struct with kept fields, once made.
#[derive(Default)]
pub struct App {
    monitor: Option<Monitor>,
}

/// What a step gives: each exported struct's outputs.
#[derive(Interface)]
pub struct Out {
    pub monitor: MonitorOutputs,
}

#[runner]
impl App {
    /// Each parameter is an input the notebook gives. A kept one (`alarm`, `avg`, `last`) is
    /// where it starts: it is read at the first step only.
    pub fn run(&mut self, alarm: bool, avg: f64, last: f64, samples: Window) -> Result<Out, String> {
        let monitor = match &mut self.monitor {
            Some(g) => {
                g.step();
                g.set_samples(samples);
                g
            }
            None => self.monitor.insert(
                Monitor::try_new(MonitorInputs { alarm, avg, last, samples })
                    .map_err(|e| format!("monitor: {e}"))?,
            ),
        };
        let monitor = monitor.outputs().map_err(|e| format!("monitor: {e}"))?;
        Ok(Out { monitor })
    }
}
