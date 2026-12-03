//! Sessions and their limits: the `App` that keeps them, runs each compile in a worker
//! process with its memory and time limits, and gives each session its requests one at a
//! time.

use super::*;
use std::sync::mpsc::RecvTimeoutError;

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
    /// Whether a newer edit or request for a notebook cancels the one still running
    /// (`cancel.rs`): off, each is worked out in turn.
    pub cancel: bool,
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
            cancel: true,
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
    /// The Rust panes' answer (`rust` job), by the program's text and its tabs.
    pub(crate) rust: Option<(u64, Value)>,
    /// The pages on events (`live.rs`): a lock of their own, so that a click is
    /// answered while the session is busy (a runner being built).
    pub(crate) live: Arc<Mutex<crate::live::Pages>>,
    /// The session's mark on the warm workers it used (`App::job_warm`).
    pub(crate) warm: u64,
    /// The statements the values given to its inputs add to the program (the last
    /// `/api/tree`): what the hover card reads as the program now.
    pub(crate) given_src: String,
}

/// The next session's `warm` mark.
static NEXT_WARM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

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
            given_src: String::new(),
            rust: None,
            live: Default::default(),
            warm: NEXT_WARM.fetch_add(1, Ordering::SeqCst),
        }
    }
}

/// Which runner cell a session's notebook runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RunnerChoice {
    /// The first kind that fits (Events, Page), else the plain cell.
    Auto,
    /// The plain cell: nothing kept.
    Plain,
    Kind(graph_repl::runner::Kind),
}

/// A session kept: its lock answers its requests one at a time.
pub(crate) struct Kept {
    pub(crate) session: Arc<Mutex<Session>>,
    /// Its requests by number, so that a newer one cancels an older still running
    /// (`cancel.rs`): outside its lock.
    pub(crate) cancels: Arc<crate::cancel::Cancels>,
    /// The session's pages on events (the same as its `live`).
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
    /// The warm workers free now, the one used last at the end (`job_warm`).
    pub(crate) warm: Mutex<Vec<Warm>>,
    /// The number of the last job given to a warm worker (what its `{"cancel": id}` names).
    pub(crate) jobs: std::sync::atomic::AtomicU64,
    /// Where the language's tools keep the library's outline (`tools.rs`).
    pub(crate) tools: crate::tools::Tools,
    /// The notebooks folder the page opens and saves `.notebook` files in (`files.rs`);
    /// `None`: none (the file routes say so).
    pub(crate) notebooks: Option<Arc<crate::files::Notebooks>>,
}

/// A worker's answer (`{"ok": …}` or `{"error": …}`), from one that ended well (`ended_well`).
fn answer_of(out: &[u8], ended_well: bool) -> Result<Value, String> {
    let answer: Option<Value> = serde_json::from_slice(out).ok();
    match answer {
        // (a job a newer request cancelled: `cancel.rs`)
        Some(v) if ended_well && v["cancelled"] == true => Err(graph_compiler::book::cancel::CONTENT_MODIFIED.into()),
        Some(v) if ended_well => {
            if let Some(e) = v.get("error").and_then(Value::as_str) {
                Err(e.to_string())
            } else {
                Ok(v["ok"].clone())
            }
        }
        _ => Err("the compile stopped: it ran out of memory or stack, or failed".into()),
    }
}

/// How long a warm worker is kept unused.
const WARM_IDLE: Duration = Duration::from_secs(5 * 60);

/// A warm worker (`graph-web --worker --warm`): a child that does a session's jobs one after
/// another, keeping what it compiled. It has the limits a compile has (its memory, its time
/// for each job), and ends when dropped.
pub(crate) struct Warm {
    /// The session it worked for last (`Session::warm`).
    owner: u64,
    child: std::process::Child,
    /// (shared with what cancels its job: `cancel.rs`)
    stdin: Arc<Mutex<std::process::ChildStdin>>,
    answers: std::sync::mpsc::Receiver<Vec<u8>>,
    used: Instant,
}

impl Drop for Warm {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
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
            warm: Mutex::new(Vec::new()),
            jobs: std::sync::atomic::AtomicU64::new(0),
            tools: crate::tools::Tools::new(),
            notebooks: None,
        }
    }

    /// The same app, opening and saving notebooks in this folder (`files.rs`).
    pub fn with_notebooks(mut self, folder: crate::files::Notebooks) -> App {
        self.notebooks = Some(Arc::new(folder));
        self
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
        self.job_of(None, job, timeout)
    }

    /// A job of a session (`Session::warm`): done in a warm worker that session used before
    /// when one is free, so that what it compiled for the session's last jobs is there.
    pub(crate) fn job_warm(&self, owner: u64, job: Value) -> Result<Value, String> {
        self.job_of(Some(owner), job, self.limits.timeout)
    }

    fn job_of(&self, owner: Option<u64>, job: Value, timeout: Duration) -> Result<Value, String> {
        if self.running.fetch_add(1, Ordering::SeqCst) >= self.limits.max_running {
            self.running.fetch_sub(1, Ordering::SeqCst);
            return Err("busy: too many programs are being compiled; try again in a moment".into());
        }
        let _slot = Slot(self.running.clone());
        let started = Instant::now();
        let kind = job["job"].as_str().unwrap_or("").to_string();
        if let Some(dir) = std::env::var_os("GRAPH_WEB_JOB_DUMP") {
            let n = self.next_id.fetch_add(1, Ordering::SeqCst);
            let _ = std::fs::write(PathBuf::from(dir).join(format!("{n:04}-{kind}.json")), job.to_string());
        }
        let out = match owner {
            Some(owner) => self.job_in_warm(owner, job, timeout),
            None => self.job_in_child(job, timeout),
        };
        if std::env::var_os("GRAPH_WEB_JOB_TIMES").is_some() {
            eprintln!("graph-web: job {kind} {} ms", started.elapsed().as_millis());
        }
        out
    }

    fn job_in_child(&self, job: Value, timeout: Duration) -> Result<Value, String> {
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
        // (a newer request stops it: `cancel.rs`)
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let _running = crate::cancel::running(crate::cancel::Stop::Child(stop.clone()));
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) if stop.load(Ordering::SeqCst) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = writer.join();
                    let _ = reader.join();
                    return Err(graph_compiler::book::cancel::CONTENT_MODIFIED.into());
                }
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
        answer_of(&out, status.success())
    }

    /// A job done in a warm worker of `owner`'s (one started when none is free). A worker
    /// that was warm and is gone (it ended after its last job, for its memory or its time) is
    /// replaced, and the job given to the new one.
    fn job_in_warm(&self, owner: u64, mut job: Value, timeout: Duration) -> Result<Value, String> {
        // (its number, which a `{"cancel": id}` names: `cancel.rs`)
        let id = self.jobs.fetch_add(1, Ordering::SeqCst) + 1;
        job["id"] = json!(id);
        let line = job.to_string();
        for _ in 0..2 {
            let (w, fresh) = match self.take_warm(owner) {
                Some(w) => (w, false),
                None => (self.start_warm(owner, timeout)?, true),
            };
            let sent = {
                let mut stdin = lock(&w.stdin);
                writeln!(stdin, "{line}").and_then(|_| stdin.flush())
            };
            let running = crate::cancel::running(crate::cancel::Stop::Warm(w.stdin.clone(), id));
            let answer = match sent {
                Ok(()) => w.answers.recv_timeout(timeout),
                Err(_) => Err(RecvTimeoutError::Disconnected),
            };
            drop(running);
            match answer {
                Ok(out) => {
                    let r = answer_of(&out, true);
                    self.give_back_warm(w);
                    return r;
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!("this took longer than {} s, and was given up", timeout.as_secs()));
                }
                Err(RecvTimeoutError::Disconnected) if !fresh => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Err("the compile stopped: it ran out of memory or stack, or failed".into())
    }

    /// A free warm worker of `owner`'s that is still running; those idle too long end.
    fn take_warm(&self, owner: u64) -> Option<Warm> {
        let mut pool = lock(&self.warm);
        pool.retain_mut(|w| w.used.elapsed() < WARM_IDLE && matches!(w.child.try_wait(), Ok(None)));
        let i = pool.iter().rposition(|w| w.owner == owner)?;
        Some(pool.remove(i))
    }

    /// A warm worker given back after a job: kept while it runs, the least recently used
    /// ending when more than `max_running` are kept.
    fn give_back_warm(&self, mut w: Warm) {
        if !matches!(w.child.try_wait(), Ok(None)) {
            return;
        }
        w.used = Instant::now();
        let mut pool = lock(&self.warm);
        pool.push(w);
        while pool.len() > self.limits.max_running {
            pool.remove(0);
        }
    }

    fn start_warm(&self, owner: u64, timeout: Duration) -> Result<Warm, String> {
        let mut cmd = std::process::Command::new(&self.worker);
        cmd.arg("--worker")
            .arg("--warm")
            .arg((self.limits.memory / 2).to_string())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(if std::env::var_os("GRAPH_WEB_JOB_TIMES").is_some() { std::process::Stdio::inherit() } else { std::process::Stdio::null() });
        // its processor time in all: what it may take before it ends, and one job more
        limit_child(&mut cmd, self.limits.memory, Duration::from_secs(crate::worker::WARM_CPU_SECONDS) + timeout);
        let mut child = cmd.spawn().map_err(|_| "cannot start a compile".to_string())?;
        let stdin = child.stdin.take().ok_or("cannot start a compile")?;
        let out = child.stdout.take().ok_or("cannot start a compile")?;
        let (tx, answers) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(out);
            let mut line = Vec::new();
            loop {
                line.clear();
                // an answer is a line; one over 64 MB is cut (and then is no JSON)
                match std::io::BufRead::read_until(&mut r.by_ref().take(64 << 20), b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(std::mem::take(&mut line)).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(Warm { owner, child, stdin: Arc::new(Mutex::new(stdin)), answers, used: Instant::now() })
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
    ) -> Result<(Option<String>, Arc<Mutex<Session>>, Arc<crate::cancel::Cancels>), Response> {
        let mut ss = lock(&self.sessions);
        if let Some(id) = &req.session {
            if let Some(k) = ss.get_mut(id) {
                k.used = Instant::now();
                return Ok((Some(id.clone()), k.session.clone(), k.cancels.clone()));
            }
        }
        if !make {
            return Ok((None, Arc::new(Mutex::new(Session::new())), Default::default()));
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
        let cancels: Arc<crate::cancel::Cancels> = Default::default();
        ss.insert(
            id.clone(),
            Kept {
                live: lock(&s).live.clone(),
                session: s.clone(),
                cancels: cancels.clone(),
                client: req.client,
                used: Instant::now(),
            },
        );
        Ok((Some(id), s, cancels))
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
