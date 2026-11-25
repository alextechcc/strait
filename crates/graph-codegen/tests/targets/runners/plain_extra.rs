// Target: the plain runner cell of `thermostat_ui.rs`'s program with one input of the
// program that no exported struct takes (`users`, a value written in the language). `run`
// takes it all the same, so that the notebook gives it; the cell only names it, once, with
// nothing around it (no parentheses: one value is no tuple). `graph_codegen::runner::cell`
// writes this (`the_plain_cell_with_an_extra_input_matches_its_target`).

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
        users: graph_ui::Written,
    ) -> Result<Out, String> {
        let _ = &users;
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
