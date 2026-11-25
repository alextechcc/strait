//! A runner: a struct you write, with a `run(&mut self, …inputs) -> output` whose
//! parameters are the run-time inputs. `#[runner]` on its `impl` writes [`Runner`] for it;
//! [`serve`] answers a line of JSON a request, so a notebook (or anything) can drive it.
//!
//! ```text
//! → {"op":"describe"}
//! ← {"ok":true,"inputs":[["celsius",{"kind":"float","type":"f64"}],…],"output":{…},"state":{…}|null}
//! → {"op":"run","inputs":{"celsius":21.5,…}}
//! ← {"ok":true,"output":…,"state":…|null,"ran":{"monitor":["smooth"]}}   (`ran`: when the runner says)
//! ← {"ok":false,"error":{"path":"celsius","why":"expected a number, got a text"}}
//! ← {"ok":false,"panic":"index out of bounds…","state":…|null}
//! → {"op":"reset"}                      the struct is its Default again
//! ← {"ok":true,"state":…|null}
//! → {"op":"restore","state":…}          the struct is this state (one a run answered with):
//! ← {"ok":true,"state":…}               how a runner built again goes on where it was
//! ```

use crate::{Error, Json, Ui};
use std::io::{BufRead, Write};

/// What `#[runner]` writes from `impl App { fn run(&mut self, …) -> … }`.
pub trait Runner {
    /// The parameters of `run` after `&mut self`, by name, in order.
    fn inputs() -> Vec<(&'static str, Ui)>;
    /// Where each input starts when it is not given: its type's `Default`, when it has one.
    fn starts() -> Vec<Option<Json>> {
        Vec::new()
    }
    /// What `run` returns.
    fn output() -> Ui;
    /// `run` with its parameters read from an object of them by name. A value that is not
    /// of its parameter's type is refused before `run` is entered.
    fn run_json(&mut self, inputs: &Json) -> Result<Json, Error>;
    /// The struct itself, when it is shown (`#[runner(state)]`, the struct an `Interface`).
    fn state_ui() -> Option<Ui> {
        None
    }
    fn state_json(&self) -> Option<Json> {
        None
    }
    /// Makes the struct the state given (what `state_json` wrote, maybe by an earlier build
    /// of the runner): refused when it is not a value of the struct as it is now.
    fn restore_json(&mut self, _state: &Json) -> Result<(), Error> {
        Err(Error::new("this runner does not show its state (#[runner(state)])"))
    }
    /// What the last run worked out, when the runner says (its `impl` has
    /// `fn ran(&self) -> &graph_ui::Ran`).
    fn ran_json(&self) -> Option<Json> {
        None
    }
}

/// What a run worked out: for each struct Rust runs that keeps steps in cells, by name, the
/// cells the run filled (`graph_runtime::worked_out`). A struct whose cells were all kept
/// from the run before is listed with none.
pub type Ran = Vec<(&'static str, Vec<&'static str>)>;

/// `{"monitor": ["sensor", "smooth"]}`.
pub fn ran_json(ran: &Ran) -> Json {
    Json::obj(ran.iter().map(|(s, cells)| (*s, Json::Arr(cells.iter().map(|c| Json::str(*c)).collect()))))
}

fn state<R: Runner>(app: &R) -> Json {
    app.state_json().unwrap_or(Json::Null)
}

/// The answer to one request line.
pub fn answer<R: Runner + Default>(app: &mut R, line: &str) -> Json {
    let fail = |why: String| Json::obj([("ok", Json::Bool(false)), ("error", Json::obj([("path", Json::str("")), ("why", Json::Str(why))]))]);
    let req = match Json::parse(line) {
        Ok(r) => r,
        Err(e) => return fail(format!("the request is not JSON: {e}")),
    };
    match req.get("op").and_then(Json::as_str) {
        Some("describe") => Json::obj([
            ("ok", Json::Bool(true)),
            ("inputs", Json::Arr(R::inputs().into_iter().map(|(n, u)| Json::Arr(vec![Json::str(n), u.to_json()])).collect())),
            ("starts", Json::Arr(R::starts().into_iter().map(|s| s.map_or(Json::Null, |v| Json::Arr(vec![v]))).collect())),
            ("output", R::output().to_json()),
            ("state", R::state_ui().map_or(Json::Null, |u| u.to_json())),
        ]),
        Some("reset") => {
            *app = R::default();
            Json::obj([("ok", Json::Bool(true)), ("state", state(app))])
        }
        Some("restore") => match app.restore_json(req.get("state").unwrap_or(&Json::Null)) {
            Ok(()) => Json::obj([("ok", Json::Bool(true)), ("state", state(app))]),
            Err(e) => Json::obj([
                ("ok", Json::Bool(false)),
                ("error", Json::obj([("path", Json::Str(e.path)), ("why", Json::Str(e.why))])),
            ]),
        },
        Some("run") => {
            let empty = Json::Obj(Vec::new());
            let inputs = req.get("inputs").unwrap_or(&empty);
            // a panic in `run` is an answer, not the end of the process; the struct is kept
            // as the panic left it, and shown
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.run_json(inputs)));
            match out {
                Ok(Ok(v)) => {
                    let mut fields = vec![("ok", Json::Bool(true)), ("output", v), ("state", state(app))];
                    if let Some(ran) = app.ran_json() {
                        fields.push(("ran", ran));
                    }
                    Json::obj(fields)
                }
                Ok(Err(e)) => Json::obj([
                    ("ok", Json::Bool(false)),
                    ("error", Json::obj([("path", Json::Str(e.path)), ("why", Json::Str(e.why))])),
                ]),
                Err(p) => {
                    let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
                    Json::obj([
                        ("ok", Json::Bool(false)),
                        ("panic", Json::Str(msg.unwrap_or_else(|| "run panicked".into()))),
                        ("state", state(app)),
                    ])
                }
            }
        }
        _ => fail("op is describe, run, reset or restore".into()),
    }
}

/// Answers requests from `input`, a line each, until it ends. A runner's `main` is
/// `graph_ui::serve::<App>(stdin().lock(), stdout().lock())`.
pub fn serve<R: Runner + Default>(input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    // what a panic prints goes to stderr, which the notebook shows as the run's log
    let mut app = R::default();
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        writeln!(output, "{}", answer(&mut app, &line))?;
        output.flush()?;
    }
    Ok(())
}

/// A runner's `main`: requests on stdin; answers on the file descriptor the environment
/// names in `GRAPH_UI_FD` (the notebook gives 3), so that nothing `run` prints on stdout
/// is taken for an answer; with no such variable, answers go to stdout.
pub fn serve_main<R: Runner + Default>() -> std::io::Result<()> {
    let stdin = std::io::stdin().lock();
    #[cfg(unix)]
    if let Some(fd) = std::env::var("GRAPH_UI_FD").ok().and_then(|v| v.parse::<i32>().ok()).filter(|fd| *fd > 2) {
        use std::os::fd::FromRawFd;
        // SAFETY: the one who started this process opened this descriptor for its answers
        // and named it; nothing else here uses it.
        let out = unsafe { std::fs::File::from_raw_fd(fd) };
        return serve::<R>(stdin, out);
    }
    serve::<R>(stdin, std::io::stdout().lock())
}
