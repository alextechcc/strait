//! The runner cell: the notebook's Rust cell, compiled and run on the server.
//!
//! A notebook has one Rust cell, first: a struct `App` you write, with a
//! `run(&mut self, …inputs)` whose parameters are the run-time inputs (crate graph-ui,
//! `#[runner]`). This module builds it and runs it:
//!
//! - **The crate.** For each session, `s/<session>/`: `src/notebook.rs` (the program's
//!   expansion, with `Interface` derived for what crosses the door:
//!   `graph_repl::runner`), `src/cell.rs` (the cell as written) and a `main.rs` and
//!   `Cargo.toml` that are the server's. The cell cannot add a dependency or a build script.
//!   The crates it is built with are kept in this program and written out once (`lib/`).
//! - **Building.** `cargo build --offline`, one at a time, all sessions into one target
//!   folder, so the libraries are built once and a cell edited is a fraction of a second.
//!   In bubblewrap: no network, the toolchain, the registry and the libraries read-only,
//!   only this session's folder and the target folder writable; memory, processors and
//!   time capped. Without bubblewrap on the server nothing is built or run.
//! - **Running.** One long-lived process for a session, in a second sandbox with nothing
//!   writable and no network: requests as lines of JSON on its stdin (`describe`, `run`,
//!   `reset`), answers on a descriptor of their own (3), so what `run` prints is only its
//!   log. A run over its time is stopped, and the state starts again.

use super::*;
use crate::assistant::tools;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};

include!(concat!(env!("OUT_DIR"), "/runner_lib.rs"));

/// What a build or a run may cost.
#[derive(Clone, Copy, Debug)]
pub struct RunnerLimits {
    /// A build with the libraries built already; the first build has `first_build`.
    pub build: Duration,
    pub first_build: Duration,
    /// One request to the runner (`describe`, a `run`).
    pub run: Duration,
    /// The memory of a build and of a running runner, in bytes.
    pub build_memory: u64,
    pub run_memory: u64,
    /// The most runners alive at once; the one unused longest is stopped for a new one.
    pub max_alive: usize,
    /// The largest runner cell, in bytes.
    pub max_cell: usize,
}

impl Default for RunnerLimits {
    fn default() -> Self {
        RunnerLimits {
            build: Duration::from_secs(40),
            first_build: Duration::from_secs(600),
            run: Duration::from_secs(3),
            build_memory: 2 << 30,
            run_memory: 256 << 20,
            max_alive: 8,
            max_cell: 64 * 1024,
        }
    }
}

/// The tools of the server: found once.
struct Tools {
    bwrap: PathBuf,
    cargo: PathBuf,
    /// The toolchain's folder (`rustc --print sysroot`), and the folder of rustup's
    /// toolchains when it is one of those.
    sysroot: PathBuf,
    registry: Option<PathBuf>,
    /// `systemd-run --user --scope` works here: memory and tasks are capped by a cgroup.
    scope: bool,
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|d| Path::new(d).join(name))
        .find(|p| p.is_file())
}
use std::path::Path;

fn find_tools() -> Result<Tools, String> {
    let bwrap = which("bwrap").ok_or(
        "the runner cell needs bubblewrap (`bwrap`) on the server, to compile and run Rust shut off from it; it is not installed, so nothing is run",
    )?;
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .map_err(|_| "the runner cell needs a Rust toolchain on the server (`rustc` was not found)".to_string())?;
    let sysroot = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    if !out.status.success() || !sysroot.is_dir() {
        return Err("the runner cell needs a Rust toolchain on the server (`rustc --print sysroot` failed)".into());
    }
    let cargo = [sysroot.join("bin/cargo")]
        .into_iter()
        .find(|p| p.is_file())
        .or_else(|| which("cargo").and_then(|p| p.canonicalize().ok()))
        .ok_or("the runner cell needs `cargo` on the server")?;
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo")));
    let registry = home.map(|h| h.join("registry")).filter(|r| r.is_dir());
    let scope = which("systemd-run").is_some()
        && Command::new("systemd-run")
            .args(["--user", "--scope", "-q", "true"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
    Ok(Tools { bwrap, cargo, sysroot, registry, scope })
}

/// A command inside a cgroup that caps its memory and its tasks, where the server can
/// make one; else the command itself (its address space is capped by `rlimits`).
fn capped(tools: &Tools, memory: u64, tasks: u32) -> Command {
    if tools.scope {
        let mut c = Command::new("systemd-run");
        c.args(["--user", "--scope", "-q", "-p"])
            .arg(format!("MemoryMax={memory}"))
            .args(["-p", "MemorySwapMax=0", "-p"])
            .arg(format!("TasksMax={tasks}"))
            .arg(&tools.bwrap);
        c
    } else {
        Command::new(&tools.bwrap)
    }
}

/// The parts of the host every sandbox sees, read-only: `/usr`, and `/lib`, `/lib64`,
/// `/bin` as the host has them (links into `/usr`, or folders of their own).
fn host(c: &mut Command) {
    c.args(["--unshare-all", "--die-with-parent", "--new-session", "--clearenv"]);
    c.args(["--ro-bind", "/usr", "/usr"]);
    for p in ["/lib", "/lib64", "/lib32", "/bin"] {
        let path = Path::new(p);
        match std::fs::read_link(path) {
            Ok(to) => {
                c.arg("--symlink").arg(to).arg(p);
            }
            Err(_) if path.is_dir() => {
                c.args(["--ro-bind", p, p]);
            }
            Err(_) => {}
        }
    }
}

/// Limits set in the child before it starts (async-signal-safe calls only).
#[cfg(unix)]
fn rlimits(cmd: &mut Command, address_space: Option<u64>, cpu_seconds: u64, answers: Option<i32>) {
    use std::os::unix::process::CommandExt;
    // SAFETY: only setrlimit, nice and dup2 run between fork and exec.
    unsafe {
        cmd.pre_exec(move || {
            let set = |what, n: u64| {
                let l = libc::rlimit { rlim_cur: n as libc::rlim_t, rlim_max: n as libc::rlim_t };
                libc::setrlimit(what, &l)
            };
            if let Some(n) = address_space {
                set(libc::RLIMIT_AS, n);
            }
            set(libc::RLIMIT_CPU, cpu_seconds);
            set(libc::RLIMIT_CORE, 0);
            libc::nice(19);
            // the descriptor the runner answers on
            if let Some(fd) = answers {
                if libc::dup2(fd, 3) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
}

/// A running runner: its process, and the lines it answers with.
struct Proc {
    child: Child,
    stdin: ChildStdin,
    answers: Receiver<String>,
    /// What it printed (stdout and stderr), the last of it.
    log: Arc<Mutex<String>>,
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const LOG_KEPT: usize = 16 * 1024;

fn keep_log(log: &Arc<Mutex<String>>, r: impl std::io::Read + Send + 'static) {
    let log = log.clone();
    std::thread::spawn(move || {
        let mut r = BufReader::new(r);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match r.by_ref().take(4096).read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let mut l = lock(&log);
                    l.push_str(&String::from_utf8_lossy(&buf));
                    if l.len() > LOG_KEPT {
                        let mut cut = l.len() - LOG_KEPT;
                        while !l.is_char_boundary(cut) {
                            cut += 1;
                        }
                        *l = format!("…{}", &l[cut..]);
                    }
                }
            }
        }
    });
}

/// What is known of a session's runner.
#[derive(Default)]
struct State {
    /// The crate last built, by what it was made of; its build's answer; its binary.
    key: u64,
    build: Value,
    bin: Option<PathBuf>,
    describe: Value,
    proc: Option<Proc>,
    used: Option<Instant>,
}

pub(crate) struct Runners {
    dir: PathBuf,
    limits: RunnerLimits,
    tools: std::sync::OnceLock<Result<Tools, String>>,
    /// One build at a time, over all sessions.
    building: Mutex<()>,
    /// The thread that starts the runners. A sandbox ends with the thread that started it
    /// (`--die-with-parent`), so they are started from one that lives as long as the
    /// server, not from the thread of a request.
    starter: Mutex<Option<std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>>>,
    states: Mutex<HashMap<String, Arc<Mutex<State>>>>,
}

impl Runners {
    pub(crate) fn new(dir: PathBuf, limits: RunnerLimits) -> Runners {
        Runners { dir, limits, tools: Default::default(), building: Mutex::new(()), starter: Mutex::new(None), states: Mutex::new(HashMap::new()) }
    }

    /// Where runners are built when nothing says: `$NEWLANG_RUNNER_DIR`, else the user's
    /// cache folder.
    pub(crate) fn default_dir() -> PathBuf {
        if let Some(d) = std::env::var_os("NEWLANG_RUNNER_DIR") {
            return PathBuf::from(d);
        }
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
            .unwrap_or_else(std::env::temp_dir)
            .join("newlang-runner")
    }

    fn tools(&self) -> Result<&Tools, String> {
        self.tools.get_or_init(find_tools).as_ref().map_err(Clone::clone)
    }

    /// Writes the libraries' sources where runners are built, when they are not there or
    /// are another build's.
    fn lay_out(&self) -> Result<(), String> {
        let io = |e: std::io::Error| format!("the runner's folder {} cannot be written: {e}", self.dir.display());
        let mut h = std::collections::hash_map::DefaultHasher::new();
        LIB.hash(&mut h);
        LOCK.hash(&mut h);
        let stamp = format!("{:x}", h.finish());
        let mark = self.dir.join("lib/.stamp");
        if std::fs::read_to_string(&mark).is_ok_and(|s| s == stamp) {
            return Ok(());
        }
        let _ = std::fs::remove_dir_all(self.dir.join("lib"));
        // sessions of a server that is gone
        let _ = std::fs::remove_dir_all(self.dir.join("s"));
        for (path, text) in LIB {
            let to = self.dir.join("lib").join(path);
            std::fs::create_dir_all(to.parent().unwrap()).map_err(io)?;
            std::fs::write(&to, text).map_err(io)?;
        }
        std::fs::create_dir_all(self.dir.join("target")).map_err(io)?;
        std::fs::create_dir_all(self.dir.join("s")).map_err(io)?;
        // the workspace the libraries are members of: what their manifests inherit
        std::fs::write(
            self.dir.join("Cargo.toml"),
            "[workspace]\nresolver = \"2\"\nmembers = [\"lib/*\"]\n\n[workspace.package]\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace.dependencies]\nproc-macro2 = { version = \"1\", features = [\"span-locations\"] }\nquote = \"1\"\nnum-bigint = \"0.4\"\nnum-rational = \"0.4\"\nnum-traits = \"0.2\"\ngraph-std = { path = \"lib/graph-std\" }\ngraph-runtime = { path = \"lib/graph-runtime\" }\n",
        )
        .map_err(io)?;
        std::fs::write(&mark, stamp).map_err(io)
    }

    fn state(&self, sid: &str) -> Arc<Mutex<State>> {
        let mut states = lock(&self.states);
        if !states.contains_key(sid) {
            // room for one more runner alive: the one unused longest is stopped
            let alive: Vec<(String, Option<Instant>)> = states
                .iter()
                .filter_map(|(k, s)| s.try_lock().ok().filter(|s| s.proc.is_some()).map(|s| (k.clone(), s.used)))
                .collect();
            if alive.len() >= self.limits.max_alive {
                if let Some((k, _)) = alive.iter().min_by_key(|(_, u)| *u) {
                    if let Some(s) = states.get(k) {
                        if let Ok(mut s) = s.try_lock() {
                            s.proc = None;
                        }
                    }
                }
            }
        }
        states.entry(sid.to_string()).or_default().clone()
    }

    /// Forgets a session's runner: its process, its crate.
    pub(crate) fn forget(&self, sid: &str) {
        lock(&self.states).remove(sid);
        let _ = std::fs::remove_dir_all(self.dir.join("s").join(sid));
    }

    /// Builds the session's crate in the sandbox. The answer: `ok`, the compiler's
    /// messages (`errors`, as rustc writes them), the places in the cell they are about
    /// (`marks`), and how long it took.
    fn build(&self, sid: &str, notebook: &str, cell: &str) -> Result<(Value, Option<PathBuf>), String> {
        let tools = self.tools()?;
        let _one = lock(&self.building);
        self.lay_out()?;
        let name = format!("r-{sid}");
        let dir = self.dir.join("s").join(sid);
        let io = |e: std::io::Error| format!("the runner's crate cannot be written: {e}");
        std::fs::create_dir_all(dir.join("src")).map_err(io)?;
        let write = |file: &str, text: &str| -> Result<(), String> {
            let p = dir.join(file);
            // (a file that is the same keeps its time: nothing built from it is built again)
            if std::fs::read_to_string(&p).is_ok_and(|t| t == text) {
                return Ok(());
            }
            std::fs::write(p, text).map_err(io)
        };
        // graph-std's number features, as the generated code names them
        let features = graph_codegen::std_features(&format!("{notebook}\n{cell}"))
            .iter()
            .map(|f| format!("\"{f}\""))
            .collect::<Vec<_>>()
            .join(", ");
        write(
            "Cargo.toml",
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n\n[dependencies]\ngraph-ui = {{ path = \"../../lib/graph-ui\", features = [\"num\", \"stores\"] }}\ngraph-std = {{ path = \"../../lib/graph-std\", features = [{features}] }}\ngraph-runtime = {{ path = \"../../lib/graph-runtime\" }}\n\n[profile.dev]\ndebug = false\n\n[profile.dev.package.\"*\"]\nopt-level = 1\n"
            ),
        )?;
        if !dir.join("Cargo.lock").exists() {
            std::fs::write(dir.join("Cargo.lock"), LOCK).map_err(io)?;
        }
        write("src/notebook.rs", notebook)?;
        write("src/cell.rs", cell)?;
        write("src/main.rs", MAIN)?;
        let first = !self.dir.join("target/debug").is_dir();
        let limit = if first { self.limits.first_build } else { self.limits.build };

        let mut c = capped(tools, self.limits.build_memory, 256);
        host(&mut c);
        c.args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]);
        let ro = |c: &mut Command, p: &Path| {
            c.arg("--ro-bind").arg(p).arg(p);
        };
        let rw = |c: &mut Command, p: &Path| {
            c.arg("--bind").arg(p).arg(p);
        };
        ro(&mut c, &tools.sysroot);
        ro(&mut c, &self.dir.join("lib"));
        ro(&mut c, &self.dir.join("Cargo.toml"));
        rw(&mut c, &self.dir.join("target"));
        rw(&mut c, &dir);
        if let Some(r) = &tools.registry {
            c.arg("--ro-bind").arg(r).arg("/cargo/registry");
        }
        c.arg("--chdir").arg(&dir);
        c.arg("--setenv").arg("PATH").arg(format!("{}:/usr/bin:/bin", tools.sysroot.join("bin").display()));
        c.args(["--setenv", "CARGO_HOME", "/cargo", "--setenv", "HOME", "/tmp"]);
        c.arg("--setenv").arg("CARGO_TARGET_DIR").arg(self.dir.join("target"));
        c.arg(&tools.cargo)
            .args(["build", "--offline", "-j", "2", "--message-format=json", "--color", "never"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        rlimits(&mut c, None, limit.as_secs() * 2 + 10, None);
        let started = Instant::now();
        let mut child = c.spawn().map_err(|e| format!("the build could not be started: {e}"))?;
        let read = |r: Option<Box<dyn std::io::Read + Send>>| {
            std::thread::spawn(move || {
                let mut out = Vec::new();
                if let Some(mut r) = r {
                    let _ = r.by_ref().take(8 << 20).read_to_end(&mut out);
                }
                String::from_utf8_lossy(&out).into_owned()
            })
        };
        let out = read(child.stdout.take().map(|x| Box::new(x) as Box<dyn std::io::Read + Send>));
        let err = read(child.stderr.take().map(|x| Box::new(x) as Box<dyn std::io::Read + Send>));
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
        let seconds = started.elapsed().as_secs_f64();
        let Some(status) = status else {
            return Ok((
                json!({ "ok": false, "errors": format!("the build took longer than {} s, and was given up", limit.as_secs()), "marks": [], "seconds": seconds }),
                None,
            ));
        };
        // the compiler's messages, as it writes them; those about the cell say where
        let mut errors = String::new();
        let mut warnings = String::new();
        let mut marks = Vec::new();
        for line in out.lines() {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            if v["reason"] != "compiler-message" || !v["target"]["name"].as_str().is_some_and(|n| n == name) {
                continue;
            }
            let m = &v["message"];
            let level = m["level"].as_str().unwrap_or("");
            let rendered = m["rendered"].as_str().unwrap_or("").replace("src/cell.rs", "runner cell").replace("src/notebook.rs", "the notebook's Rust");
            if level.starts_with("error") {
                // (the count of errors at the end is no message of its own)
                if m["spans"].as_array().is_some_and(|s| !s.is_empty()) || !rendered.contains("aborting due to") {
                    errors.push_str(&rendered);
                    errors.push('\n');
                }
            } else if level == "warning" && m["spans"].as_array().is_some_and(|s| s.iter().any(|s| s["file_name"] == "src/cell.rs")) {
                warnings.push_str(&rendered);
                warnings.push('\n');
            }
            for s in m["spans"].as_array().into_iter().flatten() {
                if s["file_name"] == "src/cell.rs" && s["is_primary"] == true && (level.starts_with("error") || level == "warning") {
                    marks.push(json!({ "line": s["line_start"], "column": s["column_start"], "end_line": s["line_end"], "end_column": s["column_end"],
                                       "level": if level == "warning" { "warning" } else { "error" }, "message": m["message"] }));
                }
            }
        }
        let ok = status.success();
        if !ok && errors.is_empty() {
            // not the compiler's: cargo's own (a library it could not find, say)
            errors = tools::cap(err.trim(), 6000);
        }
        let bin = self.dir.join("target/debug").join(&name);
        Ok((
            json!({ "ok": ok, "errors": tools::cap(errors.trim_end(), 20000), "warnings": tools::cap(warnings.trim_end(), 6000), "marks": marks, "seconds": seconds, "first": first }),
            (ok && bin.is_file()).then_some(bin),
        ))
    }

    /// Starts the runner in its sandbox: nothing writable, no network, only the host's
    /// libraries and its own binary.
    fn start(&self, bin: &Path) -> Result<Proc, String> {
        let tools = self.tools()?;
        let mut fds = [0i32; 2];
        // SAFETY: `fds` is two ints, as pipe2 asks.
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            return Err("the runner could not be started: no pipe".into());
        }
        let (read_end, write_end) = (fds[0], fds[1]);
        let mut c = capped(tools, self.limits.run_memory, 32);
        host(&mut c);
        c.arg("--ro-bind").arg(bin).arg("/runner");
        // (the root itself is read-only too: nothing can be written anywhere)
        c.args(["--remount-ro", "/", "--chdir", "/", "--setenv", "GRAPH_UI_FD", "3", "/runner"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        rlimits(&mut c, (!tools.scope).then_some(self.limits.run_memory * 4), 120, Some(write_end));
        let spawned = {
            let (tx, rx) = std::sync::mpsc::channel();
            let mut starter = lock(&self.starter);
            let job: Box<dyn FnOnce() + Send> = Box::new(move || {
                let _ = tx.send(c.spawn());
            });
            let job = match starter.as_ref() {
                Some(s) => s.send(job).err().map(|e| e.0),
                None => Some(job),
            };
            if let Some(job) = job {
                let (jobs, todo) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
                std::thread::spawn(move || {
                    for job in todo {
                        job();
                    }
                });
                let _ = jobs.send(job);
                *starter = Some(jobs);
            }
            rx.recv().unwrap_or_else(|_| Err(std::io::Error::other("the runners' thread is gone")))
        };
        // SAFETY: both ends are ours; the child has its own copy of the write end.
        unsafe { libc::close(write_end) };
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => {
                unsafe { libc::close(read_end) };
                return Err(format!("the runner could not be started: {e}"));
            }
        };
        use std::os::fd::FromRawFd;
        // SAFETY: the read end is ours alone from here.
        let answers_file = unsafe { std::fs::File::from_raw_fd(read_end) };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut r = BufReader::new(answers_file);
            let mut line = Vec::new();
            loop {
                line.clear();
                // an answer is a line; one over 4 MB is cut (and then is no JSON)
                match r.by_ref().take(4 << 20).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        let log = Arc::new(Mutex::new(String::new()));
        if let Some(o) = child.stdout.take() {
            keep_log(&log, o);
        }
        if let Some(e) = child.stderr.take() {
            keep_log(&log, e);
        }
        let stdin = child.stdin.take().ok_or("the runner could not be started")?;
        Ok(Proc { child, stdin, answers: rx, log })
    }

    /// One request to a runner, and its answer; `Err` when it gave none in time (it is
    /// stopped then) or is gone.
    fn ask(&self, p: &mut Proc, request: &Value) -> Result<Value, String> {
        writeln!(p.stdin, "{request}")
            .and_then(|_| p.stdin.flush())
            .map_err(|_| "the runner has stopped".to_string())?;
        match p.answers.recv_timeout(self.limits.run) {
            Ok(line) => serde_json::from_str(&line).map_err(|_| "the runner's answer could not be read (it was too long)".to_string()),
            Err(RecvTimeoutError::Timeout) => {
                let _ = p.child.kill();
                Err(format!("it took longer than {} s and was stopped", self.limits.run.as_secs()))
            }
            Err(RecvTimeoutError::Disconnected) => Err("the runner stopped before it answered (out of memory, or it ended the process)".into()),
        }
    }
}

/// The crate's root: the server's, so that a cell cannot undo what it says. The notebook's
/// Rust is a module; the cell is put in as it is written, so the compiler's lines are its
/// lines.
const MAIN: &str = r#"//! Written by the notebook: the runner cell (cell.rs) on the Rust of its cells (notebook.rs).
#![deny(unsafe_code)]

#[allow(dead_code, unused_imports, unused_variables, unsafe_code, clippy::all)]
mod notebook;

include!("cell.rs");

fn main() -> std::io::Result<()> {
    graph_ui::serve_main::<App>()
}
"#;

/// Why a cell is not built at all, before the compiler sees it. The sandbox is what keeps
/// the server safe; this keeps a cell from reading other files into itself and from
/// switching off what the crate's root says.
fn refused(cell: &str, max: usize) -> Option<String> {
    if cell.len() > max {
        return Some(format!("the runner cell is over {max} bytes"));
    }
    let Ok(ts) = cell.parse::<proc_macro2::TokenStream>() else {
        return None; // not Rust tokens: the compiler says why, with the place
    };
    fn walk(ts: proc_macro2::TokenStream, bad: &mut Option<String>) {
        let toks: Vec<proc_macro2::TokenTree> = ts.into_iter().collect();
        for (k, t) in toks.iter().enumerate() {
            match t {
                proc_macro2::TokenTree::Group(g) => walk(g.stream(), bad),
                proc_macro2::TokenTree::Ident(i) => {
                    let name = i.to_string();
                    let bang = matches!(toks.get(k + 1), Some(proc_macro2::TokenTree::Punct(p)) if p.as_char() == '!');
                    let why = match name.as_str() {
                        "unsafe" | "unsafe_code" => Some("`unsafe` is not for a runner cell"),
                        "include" | "include_str" | "include_bytes" if bang => Some("a runner cell cannot read files into itself"),
                        "extern" => Some("a runner cell cannot link other code (`extern`)"),
                        "path" if matches!(toks.get(k + 1), Some(proc_macro2::TokenTree::Punct(p)) if p.as_char() == '=') => {
                            Some("a runner cell cannot name files (`#[path]`)")
                        }
                        "no_mangle" | "link" | "link_section" | "export_name" | "global_allocator" => Some("a runner cell cannot change how it is linked"),
                        _ => None,
                    };
                    if let (Some(w), None) = (why, &bad) {
                        let at = i.span().start();
                        *bad = Some(format!("line {}: {w}", at.line));
                    }
                }
                _ => {}
            }
        }
    }
    let mut bad = None;
    walk(ts, &mut bad);
    // `mod name;` would read a file
    if bad.is_none() {
        if let Ok(f) = syn::parse_file(cell) {
            if f.items.iter().any(|i| matches!(i, syn::Item::Mod(m) if m.content.is_none())) {
                bad = Some("a runner cell cannot read other files (`mod name;`): write the module's body here".into());
            }
        }
    }
    bad
}

/// A struct's refusal in an error `run` gave (a `Refusal` written out, `` `P` refuses `n`: …
/// (line 2, column 5) ``): where the program says the set (`site`), the refusal's
/// constant in the notebook's Rust (`constant`, `P::N_NOT_POSITIVE`) and what its doc says
/// fails (`why`), the struct (`struct`, the word before the first `:` of the error when it is
/// a name, as the generated cell writes it), and the parameter of `run` it is about
/// (`input`): the name written at the site, when `run` takes it (or `struct_name` does).
pub(crate) fn refusal(src: &str, rust: &str, err: &str, describe: &Value) -> Option<Value> {
    let at = err.find("line ")?;
    let mut nums = err[at + 5..].split(|c: char| !c.is_ascii_digit()).filter(|w| !w.is_empty());
    let line: usize = nums.next()?.parse().ok()?;
    let rest = &err[at..];
    let col: usize = rest[rest.find("column ")? + 7..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    // the constant and its doc, in the notebook's Rust
    // (`Refusal::new(set, inputs, reason, line, column)`, written on one line or several)
    let lines: Vec<&str> = rust.lines().collect();
    let at_site = |k: usize| -> bool {
        let mut text = String::new();
        for l in &lines[k..] {
            text.push_str(l);
            if l.contains(';') {
                break;
            }
        }
        let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let squeezed = squeezed.replace(",)", ")");
        squeezed.contains("Refusal::new(") && squeezed.ends_with(&format!(",{line},{col});"))
    };
    let mut constant = None;
    let mut why = String::new();
    if let Some(k) = (0..lines.len()).find(|&k| lines[k].contains("pub const ") && at_site(k)) {
        let name = lines[k].split("pub const ").nth(1).and_then(|r| r.split(':').next()).unwrap_or("").trim();
        let owner = lines[..k].iter().rev().find_map(|l| l.trim().strip_prefix("impl ").and_then(|r| r.strip_suffix(" {")));
        constant = Some(match owner {
            Some(o) => format!("{o}::{name}"),
            None => name.to_string(),
        });
        let mut doc = Vec::new();
        for l in lines[..k].iter().rev() {
            match l.trim().strip_prefix("///") {
                Some(d) => doc.push(d.trim()),
                None => break,
            }
        }
        doc.reverse();
        why = doc.join(" ");
    }
    if why.is_empty() {
        why = format!("the value is not in the set said at line {line}, column {col}");
    }
    let structure = err.split(':').next().map(str::trim).filter(|w| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || c == '_'));
    // the name written at the site
    let word: String = src
        .lines()
        .nth(line.checked_sub(1)?)
        .map(|l| l.chars().skip(col).take_while(|c| c.is_alphanumeric() || *c == '_').collect())
        .unwrap_or_default();
    let takes = |n: &str| describe["inputs"].as_array().is_some_and(|ins| ins.iter().any(|i| i[0] == n));
    let input = [Some(word.clone()), structure.map(|s| format!("{s}_{word}"))]
        .into_iter()
        .flatten()
        .find(|n| !word.is_empty() && takes(n));
    Some(json!({ "site": [line, col], "constant": constant, "why": why, "struct": structure, "field": (!word.is_empty()).then_some(word), "input": input }))
}

/// A line diff of two texts: each line with ` `, `-` (only in `a`) or `+` (only in `b`).
pub(crate) fn line_diff(a: &str, b: &str) -> Vec<String> {
    let (x, y): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    // the longest common subsequence, by lengths from the ends
    let mut l = vec![vec![0u32; y.len() + 1]; x.len() + 1];
    for i in (0..x.len()).rev() {
        for j in (0..y.len()).rev() {
            l[i][j] = if x[i] == y[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < x.len() || j < y.len() {
        if i < x.len() && j < y.len() && x[i] == y[j] {
            out.push(format!(" {}", x[i]));
            i += 1;
            j += 1;
        } else if j < y.len() && (i == x.len() || l[i][j + 1] >= l[i + 1][j]) {
            out.push(format!("+{}", y[j]));
            j += 1;
        } else {
            out.push(format!("-{}", x[i]));
            i += 1;
        }
    }
    out
}

impl App {
    /// The Rust a runner of the session's program is built on (`runner_rust` job), worked
    /// out again only when the program changes.
    pub(crate) fn runner_rust_of(&self, s: &mut Session) -> Value {
        let src = s.repl.program_text();
        let tabs: Vec<(String, String)> = s.tabs.iter().map(|t| (t.name.clone(), t.text())).collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&src, &tabs).hash(&mut h);
        let program_key = h.finish();
        if !s.runner_rust.as_ref().is_some_and(|(k, _)| *k == program_key) {
            let typed = s.repl.typed().join("\n");
            let valid: Vec<notebook::Cell> = s.cells.iter().filter(|c| s.outputs.get(&c.id).is_none_or(|r| r["error"] != true)).cloned().collect();
            let job = json!({ "job": "runner_rust", "src": src, "names": defined_names(&typed), "questions": notebook::questions(&valid) });
            // (worked out once for each program, and lowering it once for each name tried
            // for a `build.visible` line: given four times a job's time)
            let mut job = job;
            job["tabs"] = json!(s.tabs.iter().map(|t| json!([t.name, t.text()])).collect::<Vec<_>>());
            match self.job_within(job, self.limits.timeout * 4) {
                Ok(v) => s.runner_rust = Some((program_key, v)),
                // a job given up (the server busy, a time limit) is no answer about the
                // program: it is not kept, and is asked again next time
                Err(e) => return json!({ "error": e }),
            }
        }
        s.runner_rust.as_ref().map(|(_, v)| v.clone()).unwrap_or_default()
    }

    /// The Runner panel's view of the session's program (`flow` job) with these values
    /// given (`[[path, value, kind]]`), kept while the program and the values stay the same.
    pub(crate) fn flow_of(&self, s: &mut Session, given: &Value) -> Value {
        let rust = self.runner_rust_of(s);
        let src = s.repl.program_text();
        let typed = s.repl.typed().join("\n");
        let valid: Vec<notebook::Cell> = s.cells.iter().filter(|c| s.outputs.get(&c.id).is_none_or(|r| r["error"] != true)).cloned().collect();
        let cells: Vec<Value> = s.cells.iter().filter(|c| !s.markdown.contains_key(&c.id)).map(|c| json!({ "id": c.id, "code": c.code })).collect();
        let job = json!({
            "job": "flow", "src": src, "exported": rust["program"], "names": defined_names(&typed),
            "questions": notebook::questions(&valid), "given": given, "cells": cells,
        });
        // the answer is kept for the same job (the program, its runner, the values given,
        // the questions and the cells); an answer that is an error is not kept: a job given
        // up (the worker busy, a time limit) is asked again next time, not answered so
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (job.to_string(), s.runner_rust.as_ref().map(|(k, _)| *k)).hash(&mut h);
        let key = h.finish();
        if let Some((k, v)) = &s.flow {
            if *k == key {
                return v.clone();
            }
        }
        // what a job of this program worked out before, that stays while it does
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&job["src"].to_string(), &job["exported"].to_string(), &job["names"].to_string(), &job["questions"].to_string()).hash(&mut h);
        let program_key = h.finish();
        let mut job = job;
        if let Some((k, known)) = &s.flow_known {
            if *k == program_key {
                job["known"] = known.clone();
            }
        }
        let mut v = self.job_for(s, job).unwrap_or_else(|e| json!({ "error": e }));
        if let Some(known) = v.as_object_mut().and_then(|o| o.remove("known")) {
            s.flow_known = Some((program_key, known));
        }
        s.flow = v.get("error").is_none().then(|| (key, v.clone()));
        v
    }

    /// `/api/flow`: the Runner panel's view of the program (`given`: the values given, as
    /// `/api/tree` takes them).
    pub(crate) fn flow(&self, s: &mut Session, f: &[(String, String)]) -> Response {
        let given = get(f, "given").and_then(|g| serde_json::from_str::<Value>(g).ok()).unwrap_or(json!([]));
        Response::json(self.flow_of(s, &given))
    }

    /// `/api/runner`: the runner cell of the session, built, and with `run` given, run.
    ///
    /// Fields: `kind` picks the runner (`auto`, the first kind that fits; `plain`; `Events`;
    /// `custom`, the Custom cell put aside when a kind was picked); `cell` sets
    /// the cell's text (Custom, made from the generated cell shown); `default=1` goes back
    /// to the generated cell; `run` is the inputs of one run, an object by name in their
    /// editors' JSON form; `reset=1` makes the state its `Default` again; `restore` gives the
    /// runner a state it answered with before (after a rebuild); `flow=1` (or `given`, the
    /// values given) adds the Runner panel's view (`flow`); `build=0` answers with the cells and
    /// kinds only, building nothing.
    ///
    /// The answer: the `cell`, whether it is the generated one (`default`), the `kind` it is
    /// (`null` the plain cell, `"custom"`), the `choice` made, every kind with whether it
    /// fits (`kinds`), the `plain` cell and each fitting kind's (`cells`), for a Custom cell
    /// whether the generated cell it was made from has changed (`base_changed`, with a line
    /// `diff`), whether a Custom cell is put aside (`custom_saved`), the `build.visible` lines added
    /// (`exports`), `build` (`ok`, `errors`, `marks`), `describe` (the inputs of `run`,
    /// where they start, the shape of its output and state) and, when asked, `run` (`ok`,
    /// `output`, `error`, `panic`, `log`, `state`) and `flow`.
    pub(crate) fn runner(&self, sid: Option<&str>, s: &mut Session, f: &[(String, String)]) -> Response {
        use graph_repl::runner::Kind;
        let src = s.repl.program_text();
        let rust = self.runner_rust_of(s);
        let generated_of = |k: Option<Kind>| -> String {
            match k {
                None => rust["default_cell"].as_str().unwrap_or("").to_string(),
                Some(k) => rust["cells"][k.name()].as_str().unwrap_or("").to_string(),
            }
        };
        let auto = rust["auto"].as_str().and_then(Kind::parse);
        let effective = |choice: RunnerChoice| -> Option<Kind> {
            match choice {
                RunnerChoice::Auto => auto,
                RunnerChoice::Plain => None,
                RunnerChoice::Kind(k) => rust["cells"][k.name()].is_string().then_some(k),
            }
        };
        let mut note: Option<String> = None;
        if let Some(k) = get(f, "kind") {
            let pick = match k {
                "auto" => Some(RunnerChoice::Auto),
                "plain" => Some(RunnerChoice::Plain),
                "custom" => None,
                other => match Kind::parse(other) {
                    Some(k) => Some(RunnerChoice::Kind(k)),
                    None => {
                        note = Some(format!("no kind of runner is called `{other}`"));
                        None
                    }
                },
            };
            match pick {
                Some(c) => {
                    // a Custom cell is put aside, to go back to
                    if let Some(text) = s.runner.take() {
                        s.runner_custom_saved = Some(text);
                    }
                    s.runner_kind = c;
                    if let RunnerChoice::Kind(k) = c {
                        if effective(c).is_none() {
                            let why = rust["kinds"].as_array().into_iter().flatten().find(|x| x["kind"] == k.name()).and_then(|x| x["why"].as_str()).unwrap_or("it does not fit");
                            note = Some(format!("{} does not fit: {why}", k.name()));
                        }
                    }
                }
                None if k == "custom" => match s.runner_custom_saved.take() {
                    Some(text) => {
                        s.runner = Some(text);
                    }
                    None => note = Some("no Custom cell was put aside".into()),
                },
                None => {}
            }
        }
        if let Some(text) = get(f, "cell") {
            if s.runner.is_none() || s.runner_base.is_none() {
                let k = effective(s.runner_kind);
                s.runner_base = Some((k, generated_of(k)));
            }
            s.runner = Some(text.to_string());
        }
        if get(f, "default") == Some("1") {
            s.runner = None;
            s.runner_base = None;
        }
        if s.runner.is_none() {
            s.runner_base = None;
        }
        let kind = effective(s.runner_kind);
        let default_cell = generated_of(kind);
        let is_default = s.runner.is_none();
        let cell = s.runner.clone().unwrap_or_else(|| default_cell.clone());
        let choice = match s.runner_kind {
            RunnerChoice::Auto => "auto".to_string(),
            RunnerChoice::Plain => "plain".to_string(),
            RunnerChoice::Kind(k) => k.name().to_string(),
        };
        let mut answer = json!({
            "cell": cell, "default": is_default, "default_cell": default_cell,
            "kind": if is_default { json!(kind.map(|k| k.name())) } else { json!("custom") },
            "generated_kind": kind.map(|k| k.name()),
            "choice": choice, "kinds": rust["kinds"], "auto": rust["auto"],
            "plain": rust["default_cell"], "cells": rust["cells"],
            "custom_saved": s.runner_custom_saved.is_some(),
            "exports": rust["exports"], "runs": rust["runs"], "skipped": rust["skipped"],
            "program_error": rust["error"],
        });
        if let Some(n) = note {
            answer["note"] = json!(n);
        }
        // a Custom cell, when the generated cell it was made from has changed since: said,
        // with the change; the Custom text is never touched
        if let (Some(_), Some((k, base))) = (&s.runner, &s.runner_base) {
            let now = generated_of(*k);
            let changed = now != *base;
            answer["base_changed"] = json!(changed);
            answer["base_kind"] = json!(k.map(|k| k.name()));
            if changed {
                answer["diff"] = json!(line_diff(base, &now));
            }
            // the kind it was made from fits no more: why
            if let (Some(k), true) = (k, now.is_empty()) {
                let why = rust["kinds"].as_array().into_iter().flatten().find(|x| x["kind"] == k.name()).and_then(|x| x["why"].as_str()).unwrap_or("");
                answer["base_gone"] = json!(format!("{} does not fit any more: {why}", k.name()));
            }
        } else {
            answer["base_changed"] = json!(false);
        }
        if get(f, "flow") == Some("1") || get(f, "given").is_some() {
            let given = get(f, "given").and_then(|g| serde_json::from_str::<Value>(g).ok()).unwrap_or(json!([]));
            answer["flow"] = self.flow_of(s, &given);
        }
        // (`build=0`: the cells and kinds only, nothing built)
        let Some(sid) = sid.filter(|_| get(f, "build") != Some("0")) else {
            return Response::json(answer);
        };
        if let Err(why) = self.runners.tools() {
            answer["unavailable"] = json!(why);
            return Response::json(answer);
        }
        if rust["error"].is_string() {
            // the program does not build (or a name Rust sees has no Rust form): nothing to run on
            answer["build"] = json!({ "ok": false, "errors": "", "marks": [] });
            return Response::json(answer);
        }
        if let Some(why) = refused(&cell, self.runners.limits.max_cell) {
            answer["build"] = json!({ "ok": false, "errors": format!("error: {why}"), "marks": [], "refused": true });
            return Response::json(answer);
        }
        let state = self.runners.state(sid);
        let mut st = lock(&state);
        st.used = Some(Instant::now());
        let notebook = rust["rust"].as_str().unwrap_or("");
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (notebook, &cell).hash(&mut h);
        let key = h.finish() | 1;
        if st.key != key {
            match self.runners.build(sid, notebook, &cell) {
                Ok((build, bin)) => {
                    st.key = key;
                    st.build = build;
                    st.proc = None;
                    st.describe = Value::Null;
                    st.bin = bin;
                }
                Err(why) => {
                    answer["unavailable"] = json!(why);
                    return Response::json(answer);
                }
            }
        }
        answer["build"] = st.build.clone();
        if st.build["ok"] != true {
            return Response::json(answer);
        }
        // the process: started when there is none (a new build, one stopped for its time)
        let mut restarted = false;
        if st.proc.as_mut().is_some_and(|p| !matches!(p.child.try_wait(), Ok(None))) {
            st.proc = None;
            restarted = true;
        }
        if st.proc.is_none() {
            let Some(bin) = st.bin.clone() else {
                answer["unavailable"] = json!("the runner's program is not there");
                return Response::json(answer);
            };
            match self.runners.start(&bin) {
                Ok(mut p) => match self.runners.ask(&mut p, &json!({ "op": "describe" })) {
                    Ok(d) => {
                        st.describe = d;
                        st.proc = Some(p);
                    }
                    Err(e) => {
                        let log = lock(&p.log).clone();
                        answer["run"] = json!({ "ok": false, "error": format!("the runner did not start: {e}"), "log": log });
                        return Response::json(answer);
                    }
                },
                Err(why) => {
                    answer["unavailable"] = json!(why);
                    return Response::json(answer);
                }
            }
        }
        answer["describe"] = st.describe.clone();
        let request = if get(f, "reset") == Some("1") {
            Some(json!({ "op": "reset" }))
        } else if let Some(state) = get(f, "restore") {
            Some(json!({ "op": "restore", "state": serde_json::from_str::<Value>(state).unwrap_or(Value::Null) }))
        } else {
            get(f, "run").map(|inputs| json!({ "op": "run", "inputs": serde_json::from_str::<Value>(inputs).unwrap_or(json!({})) }))
        };
        if let Some(request) = request {
            let limits = &self.runners;
            let p = st.proc.as_mut().expect("started above");
            lock(&p.log).clear();
            let mut run = match limits.ask(p, &request) {
                Ok(v) => v,
                Err(e) => json!({ "ok": false, "error": { "path": "", "why": e }, "stopped": true }),
            };
            // (what it printed may come a moment after its answer)
            std::thread::sleep(Duration::from_millis(2));
            run["log"] = json!(lock(&p.log).clone());
            if run["stopped"] == true {
                st.proc = None;
            }
            if restarted {
                run["restarted"] = json!(true);
            }
            // a door's refusal that `run` gave as its error: what refused it and why, and
            // the input it is about
            if let Some(err) = run["output"]["Err"].as_str() {
                if let Some(no) = refusal(&src, rust["rust"].as_str().unwrap_or(""), err, &st.describe) {
                    run["refusal"] = no;
                }
            }
            answer["run"] = run;
        }
        Response::json(answer)
    }
}
