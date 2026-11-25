// Target: the plain runner cell of the sensor's `monitor` (`monitor.rs`), whose steps are kept
// in cells. Every input is given at each run, the kept ones too, in one `update`; the outputs
// are read through the getters, and the cells a run filled are said with its answer (`ran`):
// the same inputs again fill none, a new `avg` only `smooth` and `events`, and a new `last`
// none (only `rate` reads it, and it has no cell). `graph_codegen::runner::cell(None, …)`
// writes this (`the_plain_cell_with_cells_matches_its_target`).

use graph_ui::{runner, Interface};
use notebook::*;

/// What is kept from one run to the next: each exported struct, once made, and what the
/// last run worked out.
#[derive(Default)]
pub struct App {
    monitor: Option<Monitor>,
    ran: graph_ui::Ran,
}

/// What a run gives: each exported struct's outputs.
#[derive(Interface)]
pub struct Out {
    pub monitor: MonitorOutputs,
}

#[runner]
impl App {
    /// Each parameter is an input the notebook gives.
    pub fn run(&mut self, alarm: bool, avg: f64, last: f64, samples: Window) -> Result<Out, String> {
        let monitor = match &mut self.monitor {
            Some(g) => {
                g.update(|i| {
                    i.alarm = alarm;
                    i.avg = avg;
                    i.last = last;
                    i.samples = samples;
                });
                g
            }
            None => self.monitor.insert(Monitor::new(MonitorInputs { alarm, avg, last, samples })),
        };
        let (monitor, monitor_ran) = graph_runtime::worked_out(monitor, |g| g.to_outputs());
        self.ran = vec![("monitor", monitor_ran)];
        Ok(Out { monitor })
    }

    /// What the last run worked out: the cells it filled, by struct.
    pub fn ran(&self) -> &graph_ui::Ran {
        &self.ran
    }
}
