//! A newer edit or request for the same notebook cancels the one still running (DESIGN_TYPES
//! §8, decided F; `graph_compiler::book::cancel`).
//!
//! A session's requests are answered one at a time (its lock), so a slow one (a run of the
//! notebook that takes seconds) used to hold every later one behind it, each worked out in
//! turn although only the newest answer is shown. Now each request of a kind the page asks
//! again and again ([`Lane`]: a run, the previews, a hover card, a definition, the outline,
//! the Runner's view, the names' diagnostics, the names of the cells, a completion) takes a number when it comes in, before it waits for the lock. A newer
//! request makes the older ones of its lane worthless, and a run of the notebook (an edit)
//! those of every lane. A request no longer wanted is answered "content modified"
//! ([`content_modified`], status 409, `{"cancelled": true}`), which the page ignores: at
//! once when it gets the lock, or, when its job is running, by stopping the job (a warm
//! worker is sent `{"cancel": id}` and stops at the compiler's next step; a worker of one
//! job is killed), or, when its job ended meanwhile, in place of its answer. So the page
//! never shows an answer older than one it asked after.

use super::*;
use graph_compiler::book::cancel::CONTENT_MODIFIED;

/// The kinds of request a newer one of the same kind (or an edit) makes worthless.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Lane {
    /// A run of the notebook (`/api/notebook`): an edit, which every other kind is about.
    Run,
    /// The previews and the Runtime pane (`/api/tree`).
    Tree,
    /// The hover card (`/api/inspect`).
    Card,
    /// Where a word is defined (`/api/definition`).
    Definition,
    /// The Docs pane's outline (`/api/outline`).
    Outline,
    /// The Runner panel's view of the program (`/api/flow`).
    Flow,
    /// What is wrong with the names of the cells (`/api/diagnostics`).
    Diagnostics,
    /// The names the cells define (`/api/symbols`).
    Symbols,
    /// What may be written at the caret (`/api/complete_at`).
    Complete,
}

const LANES: [Lane; 9] = [Lane::Run, Lane::Tree, Lane::Card, Lane::Definition, Lane::Outline, Lane::Flow, Lane::Diagnostics, Lane::Symbols, Lane::Complete];

impl Lane {
    /// The lane of a request, if it is of one.
    pub(crate) fn of(method: &str, path: &str) -> Option<Lane> {
        Some(match (method, path) {
            ("POST", "/api/notebook") => Lane::Run,
            ("GET", "/api/tree") => Lane::Tree,
            ("POST", "/api/inspect") => Lane::Card,
            ("POST", "/api/definition") => Lane::Definition,
            ("POST", "/api/outline") => Lane::Outline,
            ("GET" | "POST", "/api/flow") => Lane::Flow,
            ("POST", "/api/diagnostics") => Lane::Diagnostics,
            ("POST", "/api/symbols") => Lane::Symbols,
            ("POST", "/api/complete_at") => Lane::Complete,
            _ => return None,
        })
    }

    /// Whether a newer request of this lane makes an older one of `other` worthless.
    fn supersedes(self, other: Lane) -> bool {
        self == Lane::Run || self == other
    }
}

/// The answer of a request a newer one made worthless.
pub(crate) fn content_modified() -> Response {
    Response {
        status: 409,
        ..Response::json(json!({ "cancelled": true, "error": CONTENT_MODIFIED }))
    }
}

/// How the job of a request is stopped.
pub(crate) enum Stop {
    /// A warm worker's job, by its number: the worker is told on its standard input.
    Warm(Arc<Mutex<std::process::ChildStdin>>, u64),
    /// A worker of one job, which its runner kills when this is set.
    Child(Arc<std::sync::atomic::AtomicBool>),
}

impl Stop {
    fn stop(&self) {
        match self {
            Stop::Warm(stdin, id) => {
                let mut w = lock(stdin);
                let _ = writeln!(w, "{}", json!({ "cancel": id })).and_then(|_| w.flush());
            }
            Stop::Child(flag) => flag.store(true, Ordering::SeqCst),
        }
    }
}

/// A session's requests by number (`Kept::cancels`), outside its lock.
#[derive(Default)]
pub(crate) struct Cancels(Mutex<State>);

#[derive(Default)]
struct State {
    /// The number of the newest request.
    newest: u64,
    /// For each lane, the oldest request still wanted: one numbered below is not.
    wanted_from: HashMap<Lane, u64>,
    /// The jobs running, each with its request's lane and number.
    running: Vec<(Lane, u64, Stop)>,
}

impl State {
    fn wanted(&self, lane: Lane, n: u64) -> bool {
        n >= self.wanted_from.get(&lane).copied().unwrap_or(0)
    }
}

impl Cancels {
    /// A request of `lane` comes in: its number. Every older request it makes worthless is
    /// no longer wanted, and the job of one running is stopped.
    pub(crate) fn begin(&self, lane: Lane) -> u64 {
        let mut s = lock(&self.0);
        s.newest += 1;
        let n = s.newest;
        for l in LANES {
            if lane.supersedes(l) {
                s.wanted_from.insert(l, n);
            }
        }
        for (l, m, stop) in &s.running {
            if !s.wanted(*l, *m) {
                stop.stop();
            }
        }
        n
    }

    /// Whether the request of `lane` numbered `n` is still wanted.
    pub(crate) fn wanted(&self, lane: Lane, n: u64) -> bool {
        lock(&self.0).wanted(lane, n)
    }
}

thread_local! {
    /// The request this thread answers, when it is of a lane: its session's requests, its
    /// lane and its number (`asking`), for the jobs it runs (`running`).
    static ASKING: std::cell::RefCell<Option<(Arc<Cancels>, Lane, u64)>> = const { std::cell::RefCell::new(None) };
}

/// While this is alive, the thread answers the request of `lane` numbered `n`.
pub(crate) struct Asking;

impl Drop for Asking {
    fn drop(&mut self) {
        ASKING.with(|a| *a.borrow_mut() = None);
    }
}

pub(crate) fn asking(cancels: Arc<Cancels>, lane: Lane, n: u64) -> Asking {
    ASKING.with(|a| *a.borrow_mut() = Some((cancels, lane, n)));
    Asking
}

/// While this is alive, a job of the request this thread answers runs, stopped by `stop`.
pub(crate) struct Running(Option<(Arc<Cancels>, Lane, u64)>);

impl Drop for Running {
    fn drop(&mut self) {
        if let Some((c, lane, n)) = &self.0 {
            lock(&c.0).running.retain(|(l, m, _)| !(l == lane && m == n));
        }
    }
}

/// A job of the request this thread answers (if it is of a lane) runs now: a newer request
/// stops it by `stop`, at once when one came in already.
pub(crate) fn running(stop: Stop) -> Running {
    let Some((c, lane, n)) = ASKING.with(|a| a.borrow().clone()) else {
        return Running(None);
    };
    {
        let mut s = lock(&c.0);
        if !s.wanted(lane, n) {
            stop.stop();
        }
        s.running.push((lane, n, stop));
    }
    Running(Some((c, lane, n)))
}
