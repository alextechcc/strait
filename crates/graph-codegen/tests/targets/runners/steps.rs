// Target: the Steps runner cell of the sensor's `monitor` (`monitor.rs`). A struct with kept
// fields (`next: { avg, last, alarm }`) is kept from one run to the next: the first run makes
// it from every input, the kept ones included (where they start); each later run steps it
// (the kept fields become what `next` says) and then gives it the inputs that are not kept,
// in one `update`, as the book drives it (`step()`, then the new window). The outputs are read
// through the getters, so that a cell nothing changed is not worked out again; the cells a
// run filled are said with its answer (`ran`). `graph_codegen::runner::cell(Some(Kind::Steps),
// …)` writes this (`the_steps_cell_matches_its_target`).

use graph_ui::{runner, Interface};
use notebook::*;

/// What is kept from one step to the next: each exported struct, once made, and what the
/// last step worked out.
#[derive(Default)]
pub struct App {
    monitor: Option<Monitor>,
    ran: graph_ui::Ran,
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
                g.update(|i| i.samples = samples);
                g
            }
            None => self.monitor.insert(Monitor::new(MonitorInputs { alarm, avg, last, samples })),
        };
        let (monitor, monitor_ran) = graph_runtime::worked_out(monitor, |g| g.to_outputs());
        self.ran = vec![("monitor", monitor_ran)];
        Ok(Out { monitor })
    }

    /// What the last step worked out: the cells it filled, by struct.
    pub fn ran(&self) -> &graph_ui::Ran {
        &self.ran
    }
}
