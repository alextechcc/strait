// Target: the plain runner cell of `thermostat_ui.rs`'s program with one input of the
// program that no exported struct takes (`users`, a value written in the language). `run`
// takes it all the same, so that the notebook gives it; the cell only names it, once, with
// nothing around it (no parentheses: one value is no tuple). `graph_codegen::runner::cell`
// writes this (`the_plain_cell_with_an_extra_input_matches_its_target`).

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
        users: graph_ui::Written,
    ) -> Result<Out, String> {
        let _ = &users;
        let thermostat = Thermostat::eval(ThermostatInputs { target, celsius, mode })
            .map_err(|e| format!("thermostat: {e}"))?;
        let acc = Acc::eval(AccInputs { total, clicks, step }).map_err(|e| format!("acc: {e}"))?;
        Ok(Out { thermostat, acc })
    }
}
