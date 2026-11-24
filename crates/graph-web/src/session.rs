//! Sessions and their limits: the `App` that keeps them, runs each compile in a worker
//! process with its memory and time limits, and gives each session its requests one at a
//! time.

use super::*;

/// Limits on what one session or one input may cost.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The longest a compile may take; its process is killed then.
    pub timeout: Duration,
    /// The most memory (address space) a compile's process may take, in bytes.
    pub memory: u64,
    /// The largest program (statements typed plus what is loaded), in bytes.
    pub max_program: usize,
    /// The most sessions kept at once.
    pub max_sessions: usize,
    /// The most sessions of one client (by address); its own oldest is forgotten first.
    pub max_sessions_per_client: usize,
    /// When all sessions are taken, one unused for this long may be forgotten for a new one.
    pub idle: Duration,
    /// The most compiles running at once.
    pub max_running: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            timeout: Duration::from_secs(15),
            memory: 1 << 30,
            max_program: 256 * 1024,
            max_sessions: 64,
            max_sessions_per_client: 8,
            idle: Duration::from_secs(30 * 60),
            max_running: 4,
        }
    }
}

/// One visitor's REPL.
#[derive(Clone)]
pub(crate) struct Session {
    pub(crate) repl: Repl,
    pub(crate) units: bool,
    /// The outputs of the last run of each struct, to say which changed.
    pub(crate) last: HashMap<String, HashMap<String, String>>,
    /// The notebook: its cells, and the last output of each (by the cell's id).
    pub(crate) cells: Vec<notebook::Cell>,
    pub(crate) outputs: HashMap<String, Value>,
    /// The notebook's other tabs: files its cells may include by name.
    pub(crate) tabs: Vec<notebook::Tab>,
    /// The notebook's Markdown cells, by id: their text. The program sees them as empty.
    pub(crate) markdown: HashMap<String, String>,
    /// The cells whose doc comments are shown rendered (`docs: true`), by id.
    pub(crate) docs_shown: std::collections::HashSet<String>,
    /// The Rust of one name (`/api/rust_for`), for the program it was made from: kept
    /// while the program stays the same.
    pub(crate) rust_for: Option<(String, HashMap<String, Value>)>,
    /// The runner cell as written (Custom); `None`: the one generated for the kind chosen.
    pub(crate) runner: Option<String>,
    /// The kind of runner chosen (`/api/runner` `kind=`): automatic (the first that fits),
    /// the plain cell, or a kind.
    pub(crate) runner_kind: RunnerChoice,
    /// For a Custom cell: the generated cell it was made from, and that cell's kind
    /// (`None`: the plain cell), so that a change of the generated one can be said.
    pub(crate) runner_base: Option<(Option<graph_repl::runner::Kind>, String)>,
    /// A Custom cell put aside when a kind was picked: one slot, to go back to.
    pub(crate) runner_custom_saved: Option<String>,
    /// The Runner panel's view of the program (`flow`), for the program and values it was
    /// worked out for (a hash of them).
    pub(crate) flow: Option<(u64, Value)>,
    /// What the `flow` job worked out that stays while the program and its runner's Rust
    /// do (the structs Rust runs, what each output reads, the probes answered), by them:
    /// given to the next `flow` job of the same program.
    pub(crate) flow_known: Option<(u64, Value)>,
    /// The Rust a runner is built on (`graph_repl::runner`), for the program it was made
    /// from (a hash of its text and tabs).
    pub(crate) runner_rust: Option<(u64, Value)>,
    /// The pages that keep state (`live.rs`): a lock of their own, so that a click is
    /// answered while the session is busy (a runner being built).
    pub(crate) live: Arc<Mutex<crate::live::Pages>>,
}

impl Session {
    pub(crate) fn new() -> Session {
        Session {
            repl: Repl::new(),
            units: false,
            last: HashMap::new(),
            cells: Vec::new(),
            outputs: HashMap::new(),
            tabs: Vec::new(),
            markdown: HashMap::new(),
            docs_shown: Default::default(),
            rust_for: None,
            runner: None,
            runner_kind: RunnerChoice::Auto,
            runner_base: None,
            runner_custom_saved: None,
            flow: None,
            flow_known: None,
            runner_rust: None,
            live: Default::default(),
        }
    }
}

/// Which runner cell a session's notebook runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RunnerChoice {
    /// The first kind that fits (Page, Messages, Steps), else the plain cell.
    Auto,
    /// The plain cell: nothing kept.
    Plain,
    Kind(graph_repl::runner::Kind),
}

/// A session kept: its lock answers its requests one at a time.
pub(crate) struct Kept {
    pub(crate) session: Arc<Mutex<Session>>,
    /// The session's pages that keep state (the same as its `live`).
    pub(crate) live: Arc<Mutex<crate::live::Pages>>,
    pub(crate) client: Option<IpAddr>,
    pub(crate) used: Instant,
}

pub struct App {
    pub(crate) sessions: Mutex<HashMap<String, Kept>>,
    pub(crate) running: Arc<AtomicUsize>,
    pub(crate) limits: Limits,
    pub(crate) next_id: AtomicUsize,
    /// The program run as a worker for each compile (`<it> --worker`).
    pub(crate) worker: PathBuf,
    /// The runner cells: where they are built, and those running.
    pub(crate) runners: crate::runner::Runners,
}

/// A compile slot, given back when dropped (whatever happens to the compile).
pub(crate) struct Slot(Arc<AtomicUsize>);
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl App {
    /// The app, with this program itself as the worker (`main.rs` answers `--worker`).
    pub fn new(limits: Limits) -> App {
        let worker = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("graph-web"));
        App::with_worker(limits, worker)
    }

    /// The app, with the given program as the worker.
    pub fn with_worker(limits: Limits, worker: impl Into<PathBuf>) -> App {
        App {
            sessions: Mutex::new(HashMap::new()),
            running: Arc::new(AtomicUsize::new(0)),
            limits,
            next_id: AtomicUsize::new(1),
            worker: worker.into(),
            runners: crate::runner::Runners::new(crate::runner::Runners::default_dir(), Default::default()),
        }
    }

    /// The same app, building its runner cells in `dir`, within `limits`.
    pub fn with_runner_dir(mut self, dir: impl Into<PathBuf>, limits: crate::RunnerLimits) -> App {
        self.runners = crate::runner::Runners::new(dir.into(), limits);
        self
    }

    /// Does one job in a child process, within the limits: at most `max_running` at once,
    /// killed after `timeout`, its memory capped.
    pub(crate) fn job(&self, job: Value) -> Result<Value, String> {
        self.job_within(job, self.limits.timeout)
    }

    /// The same, given `timeout` (a job done once for each program, its runner's Rust, is
    /// given longer than one asked on every edit).
    pub(crate) fn job_within(&self, job: Value, timeout: Duration) -> Result<Value, String> {
        if self.running.fetch_add(1, Ordering::SeqCst) >= self.limits.max_running {
            self.running.fetch_sub(1, Ordering::SeqCst);
            return Err("busy: too many programs are being compiled; try again in a moment".into());
        }
        let _slot = Slot(self.running.clone());
        let mut cmd = std::process::Command::new(&self.worker);
        cmd.arg("--worker")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        limit_child(&mut cmd, self.limits.memory, timeout);
        let mut child = cmd
            .spawn()
            .map_err(|_| "cannot start a compile".to_string())?;
        let mut stdin = child.stdin.take();
        let input = job.to_string();
        let writer = std::thread::spawn(move || {
            if let Some(w) = stdin.as_mut() {
                let _ = w.write_all(input.as_bytes());
            }
        });
        let mut stdout = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(r) = stdout.as_mut() {
                let _ = r.take(64 << 20).read_to_end(&mut out);
            }
            out
        });
        let deadline = Instant::now() + timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let _ = writer.join();
        let out = reader.join().unwrap_or_default();
        let Some(status) = status else {
            return Err(format!(
                "this took longer than {} s, and was given up",
                timeout.as_secs()
            ));
        };
        let answer: Option<Value> = serde_json::from_slice(&out).ok();
        match answer {
            Some(v) if status.success() => {
                if let Some(e) = v.get("error").and_then(Value::as_str) {
                    Err(e.to_string())
                } else {
                    Ok(v["ok"].clone())
                }
            }
            _ => Err("the compile stopped: it ran out of memory or stack, or failed".into()),
        }
    }

    pub(crate) fn new_id(&self) -> String {
        let n = self.next_id.fetch_add(1, Ordering::SeqCst);
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        // not a secret (the page is for a private network): only distinct
        format!("{:x}{:x}", t ^ ((n as u128) << 64), n)
    }

    /// The session of a request. One is made only when `make` (the request changes it): a
    /// client over its own limit forgets its own oldest session; when all sessions are taken,
    /// only one unused for `idle` is forgotten, else the request is refused.
    pub(crate) fn session(
        &self,
        req: &Request,
        make: bool,
    ) -> Result<(Option<String>, Arc<Mutex<Session>>), Response> {
        let mut ss = lock(&self.sessions);
        if let Some(id) = &req.session {
            if let Some(k) = ss.get_mut(id) {
                k.used = Instant::now();
                return Ok((Some(id.clone()), k.session.clone()));
            }
        }
        if !make {
            return Ok((None, Arc::new(Mutex::new(Session::new()))));
        }
        let oldest = |ss: &HashMap<String, Kept>, f: &dyn Fn(&Kept) -> bool| {
            ss.iter()
                .filter(|(_, k)| f(k))
                .min_by_key(|(_, k)| k.used)
                .map(|(id, _)| id.clone())
        };
        let mine = ss.values().filter(|k| k.client == req.client).count();
        if mine >= self.limits.max_sessions_per_client {
            if let Some(id) = oldest(&ss, &|k| k.client == req.client) {
                ss.remove(&id);
            }
        }
        if ss.len() >= self.limits.max_sessions {
            let idle = self.limits.idle;
            match oldest(&ss, &|k| k.used.elapsed() >= idle) {
                Some(id) => {
                    ss.remove(&id);
                }
                None => {
                    return Err(Response::json(
                        json!({ "error": "the server has too many sessions; try again later" }),
                    ))
                }
            }
        }
        let id = self.new_id();
        let s = Arc::new(Mutex::new(Session::new()));
        ss.insert(
            id.clone(),
            Kept {
                live: lock(&s).live.clone(),
                session: s.clone(),
                client: req.client,
                used: Instant::now(),
            },
        );
        Ok((Some(id), s))
    }
}

/// The child's limits, set in it before it starts: its address space, its processor time
/// (a second over the time limit, should the kill be missed), and no core file.
#[cfg(unix)]
pub(crate) fn limit_child(cmd: &mut std::process::Command, memory: u64, timeout: Duration) {
    use std::os::unix::process::CommandExt;
    let cpu = timeout.as_secs() + 2;
    // SAFETY: only setrlimit runs between fork and exec, which is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            let set = |what, n: u64| {
                let l = libc::rlimit {
                    rlim_cur: n as libc::rlim_t,
                    rlim_max: n as libc::rlim_t,
                };
                libc::setrlimit(what, &l)
            };
            set(libc::RLIMIT_AS, memory);
            set(libc::RLIMIT_CPU, cpu);
            set(libc::RLIMIT_CORE, 0);
            Ok(())
        });
    }
}

#[cfg(not(unix))]
pub(crate) fn limit_child(_: &mut std::process::Command, _: u64, _: Duration) {}
