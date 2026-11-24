// Target: the plain runner cell of `thermostat_ui.rs`'s program (no kind: nothing is kept
// from one run to the next). The notebook gives every input at each run; each exported
// struct is worked out once for them, with `eval`. `graph_codegen::runner::cell(None, …)`
// writes this (`the_plain_cell_matches_its_target`). Written for the module `notebook` of
// a runner's crate: the program's expansion.

use graph_runtime::Graph;
use graph_ui::{runner, Interface};
use notebook::*;

/// The runner keeps nothing: each run is worked out from its inputs alone.
#[derive(Default)]
pub struct App;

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
        let thermostat = Thermostat::eval(ThermostatInputs { target, celsius, mode })
            .map_err(|e| format!("thermostat: {e}"))?;
        let acc = Acc::eval(AccInputs { total, clicks, step }).map_err(|e| format!("acc: {e}"))?;
        Ok(Out { thermostat, acc })
    }
}
