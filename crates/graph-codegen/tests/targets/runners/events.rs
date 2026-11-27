// Target: the Events runner cell, over the sensor's monitor (`events_monitor.rs`). A program on
// events is its `App`: made at the first run (`App::new()` hands in `Start`) and kept; each run
// hands it one event and gives what the program sent outside because of it (at the first run,
// what `Start` sent first). `graph_codegen::runner::cell(Some(Kind::Events), …)` writes this
// (`the_events_cell_matches_its_target`).

use graph_ui::runner;
use notebook::{In, Out};

/// What is kept from one event to the next: the program, once the first event has come.
#[derive(Default)]
pub struct App {
    program: Option<notebook::App>,
}

#[runner]
impl App {
    /// `event` is handed in; the answer is what the program sent outside.
    pub fn run(&mut self, event: In) -> Result<Vec<Out>, String> {
        let (program, mut sent) = match &mut self.program {
            Some(p) => (p, Vec::new()),
            None => {
                let (p, start) = notebook::App::new();
                (self.program.insert(p), start)
            }
        };
        sent.extend(program.handle(event));
        Ok(sent)
    }
}
