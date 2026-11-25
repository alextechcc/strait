// Target: the plain runner cell of `thermostat_ui.rs`'s program (no kind: the notebook gives
// every input at each run). Each exported struct is made at the first run and kept: each
// later run gives it the inputs in one `update` (tested once, as one change), and its outputs
// are read through its getters, so that what reads only inputs that did not change is not
// worked out again. Neither struct here keeps a step in a cell (every output is a few
// operations, worked out where it is read), so there is nothing to say a run worked out: the
// cell has no `ran` (`plain_cells.rs` has one). `graph_codegen::runner::cell(None, …)` writes
// this (`the_plain_cell_matches_its_target`). Written for the module `notebook` of a runner's
// crate: the program's expansion.

use graph_ui::{runner, Interface};
use notebook::*;

/// What is kept from one run to the next: each exported struct, once made.
#[derive(Default)]
pub struct App {
    thermostat: Option<Thermostat>,
    acc: Option<Acc>,
}

/// What a run gives: each exported struct's outputs.
#[derive(Interface)]
pub struct Out {
    pub thermostat: ThermostatOutputs,
    pub acc: AccOutputs,
}

#[runner]
impl App {
    /// Each parameter is an input the notebook gives.
    pub fn run(
        &mut self,
        target: f64,
        celsius: f64,
        mode: Mode,
        total: i64,
        clicks: graph_std::VecList<i32>,
        step: i32,
    ) -> Result<Out, String> {
        let thermostat = match &mut self.thermostat {
            Some(g) => {
                g.update(|i| {
                    i.target = target;
                    i.celsius = celsius;
                    i.mode = mode;
                });
                g
            }
            None => self.thermostat.insert(Thermostat::new(ThermostatInputs { target, celsius, mode })),
        };
        let thermostat = thermostat.to_outputs();
        let acc = match &mut self.acc {
            Some(g) => {
                g.update(|i| {
                    i.total = total;
                    i.clicks = clicks;
                    i.step = step;
                });
                g
            }
            None => self.acc.insert(Acc::new(AccInputs { total, clicks, step })),
        };
        let acc = acc.to_outputs();
        Ok(Out { thermostat, acc })
    }
}
