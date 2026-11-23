//! The Codex provider: a turn of the assistant run by OpenAI's `codex` CLI on the
//! designer's ChatGPT subscription, in a sandbox.
//!
//! Each turn is one `codex exec --json` (the first of a conversation) or
//! `codex exec resume <thread> --json` (every later one), run in a Docker container made for
//! it (`deploy/codex/`): only the `codex` binary and CA certificates, a read-only root, a
//! small `/tmp`, no capabilities, capped memory, CPU and processes, as the server's own user.
//! It sees two paths of the host: the sandbox's own Codex home (`home`: its sessions, so a
//! conversation can be resumed) and the login file (`auth_file`, bind-mounted read-write
//! because Codex refreshes it; graph-web never opens it). It is on a Docker network made with
//! `--internal`, so it has no route out; the one address it reaches is graph-web's sandbox
//! port (`listen`, on the network's gateway), which answers two things:
//!
//! - `POST /mcp`: the notebook's tools as an MCP server (streamable HTTP, JSON answers), with
//!   a bearer token made for the turn (it reaches the container as an environment variable,
//!   never on a command line). A call goes to the turn's thread, which runs it as the local
//!   model's calls are run (`Turn::tool`) and logs it (`tool_call`, `tool_result`,
//!   `proposal`, …).
//! - `CONNECT host:443` to the hosts of `allow_hosts` (OpenAI's), for Codex's own
//!   connection to the model. The tunnel carries TLS end to end: graph-web sees only the
//!   host's name.
//!
//! Codex's own tools are turned off as far as it allows (no shell, no web search, no apps,
//! plugins, images or browser; its sandbox `read-only`, approvals `never`); what is left
//! (its JavaScript tool runner, which calls the notebook's tools) runs inside the container,
//! which has nothing in it to read or change.
//!
//! What Codex prints (`--json`: one event a line) becomes the turn's events (`translate`):
//! reasoning summaries as `thinking`, messages as `text`, a failure as `error`. Stop kills
//! the container. The thread's id comes back in `done` (`thread`); the browser sends it with
//! the next message, and the server resumes it only for the session that started it.

use super::settings::{self, safe_name};
use super::*;
use std::io::{BufRead, BufReader, Read};
use std::net::{TcpListener, ToSocketAddrs};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};

/// The environment variable the turn's token reaches the container in.
pub const TOKEN_VAR: &str = "NEWLANG_TOOLS_TOKEN";
/// The MCP server's name for Codex.
const SERVER: &str = "notebook";
/// Codex features turned off: everything that is not the model and the notebook's tools.
const DISABLED: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "shell_snapshot",
    "multi_agent",
    "sleep_tool",
    "apps",
    "plugins",
    "remote_plugin",
    "image_generation",
    "view_image",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "in_app_browser",
    "hooks",
    "goals",
    "tool_suggest",
    "skill_search",
    "skill_mcp_dependency_install",
    "memories",
    "workspace_dependencies",
    "tool_call_mcp_elicitation",
];

/// What reaches a Codex turn's thread: a line Codex printed, its end, or a tool call.
pub(super) enum Msg {
    Line(String),
    Eof,
    Tool {
        name: String,
        args: Value,
        reply: Sender<(String, bool)>,
    },
}

/// One model Codex offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub id: String,
    pub label: String,
    pub about: String,
    pub efforts: Vec<String>,
    pub default_effort: String,
}

/// The models of `codex debug models` (its JSON) that it lists for people.
pub fn parse_catalog(json: &str) -> Vec<Model> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for m in v["models"].as_array().into_iter().flatten() {
        let id = m["slug"].as_str().unwrap_or("");
        if !safe_name(id) || m["visibility"].as_str().is_some_and(|s| s != "list") {
            continue;
        }
        let efforts: Vec<String> = m["supported_reasoning_levels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["effort"].as_str())
            .filter(|e| safe_name(e))
            .map(String::from)
            .collect();
        out.push(Model {
            id: id.into(),
            label: m["display_name"].as_str().unwrap_or(id).into(),
            about: m["description"].as_str().unwrap_or("").into(),
            default_effort: m["default_reasoning_level"]
                .as_str()
                .filter(|e| efforts.iter().any(|x| x == e))
                .or(efforts.first().map(String::as_str))
                .unwrap_or("")
                .into(),
            efforts,
        });
    }
    out
}

/// The Codex provider's state in the server.
pub struct Codex {
    pub s: settings::Codex,
    /// The running turns' tokens, each with where its tool calls go.
    calls: Mutex<HashMap<String, Sender<Msg>>>,
    pub(super) running: AtomicUsize,
    /// The models Codex said it offers, and when (asked again after an hour).
    catalog: Mutex<(Option<Instant>, Vec<Model>, bool)>,
    /// Which session started each thread (only it may resume the thread).
    owners: Mutex<Option<HashMap<String, String>>>,
    /// Why the sandbox port is not open, if it is not.
    port_error: Mutex<Option<String>>,
    /// The last look at the sandbox image (whether it is built), kept a minute.
    image: Mutex<Option<(Instant, bool)>>,
    tunnels: Arc<AtomicUsize>,
}

/// Uncounts a running Codex turn and forgets its token when dropped.
pub(super) struct Running<'a>(&'a Codex, String);
impl Drop for Running<'_> {
    fn drop(&mut self) {
        lock(&self.0.calls).remove(&self.1);
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A random hex text from the system's generator.
fn random_hex(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut b);
    }
    if b.iter().all(|x| *x == 0) {
        // no /dev/urandom: the time and the address of a stack value, hashed
        use std::hash::{Hash, Hasher};
        for (k, x) in b.iter_mut().enumerate() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (std::time::SystemTime::now(), k, &h as *const _ as usize).hash(&mut h);
            *x = h.finish() as u8;
        }
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A thread's id as Codex gives it: a UUID.
pub fn is_thread_id(s: &str) -> bool {
    s.len() == 36
        && s.chars().enumerate().all(|(k, c)| {
            if [8, 13, 18, 23].contains(&k) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// A value for Codex's `-c key=value` (TOML): a quoted string.
fn toml_text(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Long runs of key-like characters in a message, cut out (Codex's own messages should not
/// hold anything secret; this is in case).
pub fn redact(s: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |w: &mut String, out: &mut String| {
        if w.len() >= 40 {
            out.push_str("[…]");
        } else {
            out.push_str(w);
        }
        w.clear();
    };
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '+' | '=') {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

impl Codex {
    pub fn new(s: settings::Codex) -> Codex {
        Codex {
            s,
            calls: Mutex::new(HashMap::new()),
            running: AtomicUsize::new(0),
            catalog: Mutex::new((None, Vec::new(), false)),
            owners: Mutex::new(None),
            port_error: Mutex::new(Some("the sandbox port is not open yet".into())),
            image: Mutex::new(None),
            tunnels: Arc::new(AtomicUsize::new(0)),
        }
    }

    // ------------------------------------------------------------ the container

    /// `docker run …` for one container named `name`, running `codex` with `codex_args`.
    pub fn docker_args(&self, name: &str, codex_args: &[String]) -> Vec<String> {
        let s = &self.s;
        let proxy = format!("http://{}", s.listen);
        #[cfg(unix)]
        let user = unsafe { format!("{}:{}", libc::getuid(), libc::getgid()) };
        #[cfg(not(unix))]
        let user = "1000:1000".to_string();
        let mut a: Vec<String> = [
            "run",
            "--rm",
            "-i",
            "--name",
            name,
            "--network",
            &s.network,
            "--read-only",
            "--tmpfs",
            "/tmp:rw,nosuid,nodev,size=64m,mode=1777",
            "--memory",
            &s.memory,
            "--memory-swap",
            &s.memory,
            "--cpus",
            &s.cpus,
            "--pids-limit",
            &s.pids.to_string(),
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--user",
            &user,
            "--workdir",
            "/tmp",
            "--log-driver",
            "none",
            "-e",
            "CODEX_HOME=/codex",
            "-e",
            "HOME=/tmp",
            "-e",
            &format!("HTTPS_PROXY={proxy}"),
            "-e",
            &format!("https_proxy={proxy}"),
            "-e",
            &format!("HTTP_PROXY={proxy}"),
            "-e",
            &format!("http_proxy={proxy}"),
            "-e",
            &format!("NO_PROXY={}", s.host()),
            "-e",
            &format!("no_proxy={}", s.host()),
            // the value comes from graph-web's environment for this one `docker` process
            "-e",
            TOKEN_VAR,
            "-v",
            &format!("{}:/codex:rw", s.home.display()),
            "-v",
            &format!("{}:/codex/auth.json:rw", s.auth_file.display()),
            &s.image,
        ]
        .iter()
        .map(|x| x.to_string())
        .collect();
        a.extend(codex_args.iter().cloned());
        a
    }

    /// `codex exec …` for one turn: a new thread, or `resume` of `thread`; the prompt comes
    /// on standard input (`-`).
    pub fn exec_args(
        &self,
        model: &str,
        effort: &str,
        thread: Option<&str>,
        instructions: &str,
    ) -> Vec<String> {
        let mcp = format!("http://{}/mcp", self.s.listen);
        let mut a: Vec<String> = vec!["exec".into()];
        if thread.is_some() {
            a.push("resume".into());
        }
        for x in [
            "--json",
            "--skip-git-repo-check",
            "--ignore-user-config",
            "--ignore-rules",
        ] {
            a.push(x.into());
        }
        if thread.is_none() {
            a.extend(["--sandbox".into(), "read-only".into()]);
        }
        a.extend(["-m".into(), model.into()]);
        let mut c = |k: &str, v: String| {
            a.push("-c".into());
            a.push(format!("{k}={v}"));
        };
        c("model_reasoning_effort", toml_text(effort));
        c("model_reasoning_summary", toml_text("auto"));
        c("sandbox_mode", toml_text("read-only"));
        c("approval_policy", toml_text("never"));
        c("web_search", toml_text("disabled"));
        c("cli_auth_credentials_store", toml_text("file"));
        c("check_for_update_on_startup", "false".into());
        c("analytics.enabled", "false".into());
        c(&format!("mcp_servers.{SERVER}.url"), toml_text(&mcp));
        c(
            &format!("mcp_servers.{SERVER}.bearer_token_env_var"),
            toml_text(TOKEN_VAR),
        );
        c(
            &format!("mcp_servers.{SERVER}.default_tools_approval_mode"),
            toml_text("approve"),
        );
        c(
            &format!("mcp_servers.{SERVER}.startup_timeout_sec"),
            "30".into(),
        );
        c(
            &format!("mcp_servers.{SERVER}.tool_timeout_sec"),
            "180".into(),
        );
        c("developer_instructions", toml_text(instructions));
        for f in DISABLED {
            a.push("--disable".into());
            a.push(f.to_string());
        }
        if let Some(t) = thread {
            a.push(t.into());
        }
        a.push("-".into());
        a
    }

    /// Runs `docker` with `args` to its end (within `timeout`): its output, or why not.
    fn docker_output(&self, args: &[String], timeout: Duration) -> Result<String, String> {
        let mut child = Command::new(&self.s.docker)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run {}: {e}", self.s.docker))?;
        let mut out = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(o) = out.as_mut() {
                let _ = o.take(16 << 20).read_to_end(&mut s);
            }
            s
        });
        let mut err = child.stderr.take();
        let err_reader = std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(o) = err.as_mut() {
                let _ = o.take(64 << 10).read_to_end(&mut s);
            }
            s
        });
        let until = Instant::now() + timeout;
        let status = loop {
            if let Ok(Some(s)) = child.try_wait() {
                break s;
            }
            if Instant::now() >= until {
                let _ = child.kill();
                let _ = child.wait();
                return Err("it took too long".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let out = reader.join().unwrap_or_default();
        let err = err_reader.join().unwrap_or_default();
        if !status.success() {
            return Err(redact(&tail(&String::from_utf8_lossy(&err), 400)));
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// Whether the sandbox image is built (looked at once a minute).
    fn image_built(&self) -> bool {
        let mut i = lock(&self.image);
        if let Some((at, ok)) = *i {
            if at.elapsed() < Duration::from_secs(60) {
                return ok;
            }
        }
        let ok = self
            .docker_output(
                &[
                    "image".into(),
                    "inspect".into(),
                    "--format".into(),
                    "{{.Id}}".into(),
                    self.s.image.clone(),
                ],
                Duration::from_secs(10),
            )
            .is_ok();
        *i = Some((Instant::now(), ok));
        ok
    }

    /// Kills the container `name` (and with it the turn).
    fn kill(&self, name: &str, child: &mut Child) {
        let _ = self.docker_output(&["kill".into(), name.into()], Duration::from_secs(10));
        let _ = child.kill();
        let _ = child.wait();
    }

    // ------------------------------------------------------------ the models

    /// The models to offer: Codex's list (asked in the sandbox, at most once an hour, in the
    /// background; until then the one Codex last kept in the sandbox's home), or the file's
    /// while there is none. `true` when it is Codex's.
    pub fn models(self: &Arc<Self>) -> (Vec<Model>, bool) {
        let mut c = lock(&self.catalog);
        let stale = c.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3600));
        if stale && !c.2 && lock(&self.port_error).is_none() {
            c.2 = true;
            let me = self.clone();
            let _ = std::thread::Builder::new()
                .name("codex-models".into())
                .spawn(move || {
                    let name = format!("newlang-codex-models-{}", random_hex(4));
                    let args = me.docker_args(
                        &name,
                        &[
                            "debug".into(),
                            "models".into(),
                            "-c".into(),
                            "check_for_update_on_startup=false".into(),
                        ],
                    );
                    let got = me
                        .docker_output(&args, Duration::from_secs(90))
                        .map(|o| parse_catalog(&o))
                        .unwrap_or_default();
                    let mut c = lock(&me.catalog);
                    c.0 = Some(Instant::now());
                    if !got.is_empty() {
                        c.1 = got;
                    }
                    c.2 = false;
                });
        }
        if c.1.is_empty() {
            // until it answers: the list Codex keeps in the sandbox's home (from an earlier run)
            if let Ok(t) = std::fs::read_to_string(self.s.home.join("models_cache.json")) {
                c.1 = parse_catalog(&t);
            }
        }
        if !c.1.is_empty() {
            return (c.1.clone(), true);
        }
        let fallback = self
            .s
            .models
            .iter()
            .map(|m| Model {
                id: m.clone(),
                label: m.clone(),
                about: String::new(),
                efforts: self.s.efforts.clone(),
                default_effort: self.s.default_effort.clone(),
            })
            .collect();
        (fallback, false)
    }

    /// The model and effort to use: the ones asked for when they are offered, else the
    /// defaults.
    pub fn choose(self: &Arc<Self>, model: &str, effort: &str) -> Result<(String, String), String> {
        let (models, _) = self.models();
        let model = if model.is_empty() {
            self.s.default_model.as_str()
        } else {
            model
        };
        let m = models
            .iter()
            .find(|m| m.id == model)
            .or_else(|| models.iter().find(|m| m.id == self.s.default_model))
            .or(models.first())
            .ok_or("no Codex model is set: list them under [codex] models in assistant.toml")?;
        if !model.is_empty() && m.id != model {
            return Err(format!("Codex does not offer the model {model:?} here"));
        }
        let effort = if effort.is_empty() {
            m.default_effort.as_str()
        } else {
            effort
        };
        if !m.efforts.iter().any(|e| e == effort) {
            return Err(format!("{} does not take the effort {effort:?}", m.id));
        }
        Ok((m.id.clone(), effort.to_string()))
    }

    /// The models for the picker.
    pub fn options(self: &Arc<Self>) -> Value {
        let (models, from_codex) = self.models();
        json!({
            "id": "codex",
            "label": self.s.label,
            "models": models.iter().map(|m| json!({ "id": m.id, "label": m.label, "about": m.about, "efforts": m.efforts, "default_effort": m.default_effort })).collect::<Vec<_>>(),
            "default_model": self.s.default_model,
            "catalog": if from_codex { "codex" } else { "config" },
        })
    }

    /// The state for the panel: `ready`, `no_key` (not logged in), `offline` (no image) or
    /// `error` (no sandbox port).
    pub fn status(&self) -> Value {
        if let Some(e) = lock(&self.port_error).clone() {
            return json!({ "state": "error", "text": format!("Codex: {e}") });
        }
        if !self.s.auth_file.is_file() {
            return json!({ "state": "no_key", "text": "Codex is not logged in on the server: run `codex login` there (see deploy/codex/README.md)" });
        }
        if !self.image_built() {
            return json!({ "state": "offline", "text": format!("Codex: the sandbox image {} is not built: run deploy/codex/build.sh", self.s.image) });
        }
        json!({ "state": "ready", "text": "ready (Codex)" })
    }

    // ------------------------------------------------------------ who may resume a thread

    fn owners_file(&self) -> PathBuf {
        self.s.home.join("newlang-threads.json")
    }

    /// Whether `thread` was started by the session `owner`.
    fn owns(&self, thread: &str, owner: &str) -> bool {
        let mut o = lock(&self.owners);
        let map = o.get_or_insert_with(|| {
            std::fs::read_to_string(self.owners_file())
                .ok()
                .and_then(|t| serde_json::from_str::<HashMap<String, String>>(&t).ok())
                .unwrap_or_default()
        });
        map.get(thread).is_some_and(|x| x == owner)
    }

    fn own(&self, thread: &str, owner: &str) {
        let mut o = lock(&self.owners);
        let map = o.get_or_insert_with(HashMap::new);
        if map.len() > 5000 {
            map.clear();
        }
        map.insert(thread.into(), owner.into());
        let _ = std::fs::write(
            self.owners_file(),
            serde_json::to_string(map).unwrap_or_default(),
        );
    }

    // ------------------------------------------------------------ the sandbox port

    /// Opens the sandbox port (`listen`) and answers it on threads of its own.
    pub fn serve(self: &Arc<Self>) -> Result<(), String> {
        let l = TcpListener::bind(&self.s.listen).map_err(|e| {
            let e = format!(
                "the sandbox port {} cannot be opened ({e}); make the network with deploy/codex/build.sh",
                self.s.listen
            );
            *lock(&self.port_error) = Some(e.clone());
            e
        })?;
        *lock(&self.port_error) = None;
        let me = self.clone();
        std::thread::Builder::new()
            .name("codex-sandbox-port".into())
            .spawn(move || {
                for s in l.incoming() {
                    let Ok(s) = s else { continue };
                    let me = me.clone();
                    let _ = std::thread::Builder::new()
                        .name("codex-sandbox-conn".into())
                        .spawn(move || me.answer(s));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Whether the sandbox may reach `host` (on 443).
    pub fn allowed(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        self.s.allow_hosts.iter().any(|a| {
            let a = a.to_ascii_lowercase();
            host == a || host.ends_with(&format!(".{a}"))
        })
    }

    /// One connection to the sandbox port: a `CONNECT` tunnel, or an MCP request.
    fn answer(&self, mut s: TcpStream) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        let end = loop {
            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break p;
            }
            if buf.len() > 64 << 10 {
                return;
            }
            match s.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        };
        let head = String::from_utf8_lossy(&buf[..end]).into_owned();
        let mut rest = buf[end + 4..].to_vec();
        let mut lines = head.split("\r\n");
        let first = lines.next().unwrap_or("");
        let mut parts = first.split(' ');
        let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let headers: Vec<(String, String)> = lines
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
            .collect();
        let header = |k: &str| {
            headers
                .iter()
                .find(|(x, _)| x == k)
                .map(|(_, v)| v.as_str())
        };
        let reply = |s: &mut TcpStream, status: &str, ctype: &str, body: &str| {
            let _ = s.write_all(
                format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
        };
        if method == "CONNECT" {
            return self.tunnel(s, target);
        }
        if target.split('?').next() != Some("/mcp") {
            return reply(&mut s, "404 Not Found", "text/plain", "not found");
        }
        if method != "POST" {
            return reply(&mut s, "405 Method Not Allowed", "text/plain", "POST only");
        }
        let token = header("authorization")
            .and_then(|a| a.strip_prefix("Bearer "))
            .unwrap_or("")
            .trim();
        let to = (token.len() >= 32)
            .then(|| lock(&self.calls).get(token).cloned())
            .flatten();
        let Some(to) = to else {
            return reply(&mut s, "401 Unauthorized", "text/plain", "no such turn");
        };
        let len: usize = header("content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if len > 1 << 20 {
            return reply(&mut s, "413 Payload Too Large", "text/plain", "too large");
        }
        while rest.len() < len {
            match s.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(n) => rest.extend_from_slice(&chunk[..n]),
            }
        }
        let body = String::from_utf8_lossy(&rest[..len]).into_owned();
        let mut call = |name: &str, args: &Value| -> ToolAnswer {
            let (tx, rx) = mpsc::channel();
            to.send(Msg::Tool {
                name: name.into(),
                args: args.clone(),
                reply: tx,
            })
            .map_err(|_| "the turn has ended".to_string())?;
            rx.recv_timeout(Duration::from_secs(170))
                .map_err(|_| "the turn ended before the tool answered".to_string())
        };
        match mcp_reply(&body, &mut call) {
            Some(v) => reply(&mut s, "200 OK", "application/json", &v.to_string()),
            None => reply(&mut s, "202 Accepted", "text/plain", ""),
        }
    }

    /// A `CONNECT` to an allowed host on 443: a byte-for-byte tunnel (at most 64 at once).
    fn tunnel(&self, mut s: TcpStream, target: &str) {
        let refuse = |s: &mut TcpStream, why: &str| {
            let _ = s.write_all(
                format!("HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{why}", why.len())
                    .as_bytes(),
            );
        };
        let Some((host, port)) = target.rsplit_once(':') else {
            return refuse(&mut s, "host:port");
        };
        if port != "443" || !self.allowed(host) {
            return refuse(&mut s, "not an allowed host");
        }
        if self.tunnels.fetch_add(1, Ordering::SeqCst) >= 64 {
            self.tunnels.fetch_sub(1, Ordering::SeqCst);
            return refuse(&mut s, "too many tunnels");
        }
        struct Count(Arc<AtomicUsize>);
        impl Drop for Count {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::SeqCst);
            }
        }
        let _count = Count(self.tunnels.clone());
        let up = (host, 443u16).to_socket_addrs().ok().and_then(|mut a| {
            a.find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(10)).ok())
        });
        let Some(up) = up else {
            let _ = s.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        };
        if s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .is_err()
        {
            return;
        }
        // an idle tunnel ends after ten minutes
        for x in [&s, &up] {
            let _ = x.set_read_timeout(Some(Duration::from_secs(600)));
            let _ = x.set_write_timeout(Some(Duration::from_secs(60)));
        }
        let (Ok(mut s2), Ok(mut up2)) = (s.try_clone(), up.try_clone()) else {
            return;
        };
        let mut up = up;
        let t = std::thread::spawn(move || {
            let _ = std::io::copy(&mut s2, &mut up2);
            let _ = up2.shutdown(std::net::Shutdown::Write);
        });
        let _ = std::io::copy(&mut up, &mut s);
        let _ = s.shutdown(std::net::Shutdown::Both);
        let _ = up.shutdown(std::net::Shutdown::Both);
        let _ = t.join();
    }
}

/// What a tool gave (its text, and whether it went well), or why it could not be run.
pub type ToolAnswer = Result<(String, bool), String>;

/// The MCP server's answer to one JSON-RPC message (`None` for a notification): `initialize`,
/// `ping`, `tools/list` (the notebook's tools) and `tools/call` (given to `call`).
pub fn mcp_reply(body: &str, call: &mut dyn FnMut(&str, &Value) -> ToolAnswer) -> Option<Value> {
    let Ok(v) = serde_json::from_str::<Value>(body) else {
        return Some(
            json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "not JSON" } }),
        );
    };
    if let Some(batch) = v.as_array() {
        let out: Vec<Value> = batch
            .iter()
            .filter_map(|m| mcp_reply(&m.to_string(), call))
            .collect();
        return (!out.is_empty()).then_some(Value::Array(out));
    }
    let id = v.get("id").cloned();
    let method = v["method"].as_str().unwrap_or("");
    let id = match id {
        Some(id) if !id.is_null() => id,
        // a notification (or an answer to a request of ours, which we never make)
        _ => return None,
    };
    let ok = |result: Value| json!({ "jsonrpc": "2.0", "id": id, "result": result });
    let err = |code: i64, m: &str| json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": m } });
    Some(match method {
        "initialize" => ok(json!({
            "protocolVersion": v["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "newlang-notebook", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "The notebook's tools: read its cells, the book and the library, run the cells in a sandbox, and propose changes the person accepts or rejects."
        })),
        "ping" => ok(json!({})),
        "tools/list" => ok(
            json!({ "tools": tools::schemas().as_array().into_iter().flatten().map(|t| json!({
            "name": t["function"]["name"],
            "description": t["function"]["description"],
            "inputSchema": t["function"]["parameters"],
        })).collect::<Vec<_>>() }),
        ),
        "tools/call" => {
            let name = v["params"]["name"].as_str().unwrap_or("");
            let args = match &v["params"]["arguments"] {
                Value::Null => json!({}),
                a => a.clone(),
            };
            match call(name, &args) {
                Ok((text, good)) => {
                    ok(json!({ "content": [{ "type": "text", "text": text }], "isError": !good }))
                }
                Err(e) => {
                    ok(json!({ "content": [{ "type": "text", "text": e }], "isError": true }))
                }
            }
        }
        "resources/list" => ok(json!({ "resources": [] })),
        "resources/templates/list" => ok(json!({ "resourceTemplates": [] })),
        "prompts/list" => ok(json!({ "prompts": [] })),
        _ => err(-32601, &format!("no method {method}")),
    })
}

/// What one line of `codex exec --json` means for the turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// The thread's id (a new thread, or the one resumed).
    Thread(String),
    Thinking(String),
    /// A message of the model (the last one is the answer).
    Text(String),
    /// One of Codex's own steps (a command, a search, a change of a file): it should have
    /// none, and it is shown as a step that went wrong.
    Step {
        name: String,
        text: String,
    },
    /// A message about a problem the turn goes on after.
    Note(String),
    Completed(Value),
    Failed(String),
}

/// Reads one line Codex printed (`thread.started`, `item.completed`, `turn.completed`,
/// `turn.failed`, `error`, …); a line that is not an event gives nothing.
pub fn translate(line: &str) -> Vec<Out> {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
        return Vec::new();
    };
    let s = |x: &Value| x.as_str().unwrap_or("").to_string();
    match v["type"].as_str().unwrap_or("") {
        "thread.started" => {
            let id = s(&v["thread_id"]);
            if is_thread_id(&id) {
                vec![Out::Thread(id)]
            } else {
                vec![]
            }
        }
        "item.completed" => {
            let it = &v["item"];
            match it["type"].as_str().unwrap_or("") {
                "reasoning" => vec![Out::Thinking(s(&it["text"]))],
                "agent_message" => vec![Out::Text(s(&it["text"]))],
                "error" => vec![Out::Note(s(&it["message"]))],
                "command_execution" => vec![Out::Step {
                    name: "codex: command".into(),
                    text: format!(
                        "{}\n{}",
                        s(&it["command"]),
                        tools::cap(&s(&it["aggregated_output"]), 1500)
                    ),
                }],
                "web_search" => vec![Out::Step {
                    name: "codex: web search".into(),
                    text: s(&it["query"]),
                }],
                "file_change" => vec![Out::Step {
                    name: "codex: file change".into(),
                    text: it["changes"].to_string(),
                }],
                // the notebook's tools are logged as graph-web runs them
                _ => vec![],
            }
        }
        "turn.completed" => vec![Out::Completed(v["usage"].clone())],
        "turn.failed" => vec![Out::Failed(s(&v["error"]["message"]))],
        "error" => vec![Out::Note(s(&v["message"]))],
        _ => vec![],
    }
}

fn tail(s: &str, n: usize) -> String {
    let t = s.trim();
    let k = t.char_indices().rev().nth(n).map_or(0, |(k, _)| k);
    t[k..].to_string()
}

/// What the model is told beyond `system_prompt`, for Codex.
fn instructions() -> String {
    format!(
        "{}\n\nHere your tools are the notebook's, from the MCP server `{SERVER}`: {names}. Call them from `exec` as `await tools.mcp__{SERVER}__<name>(<arguments object>)`, e.g. `text(await tools.mcp__{SERVER}__read_cells({{}}))` or `text(await tools.mcp__{SERVER}__run_cells({{ edits: [{{ cell_id: \"c1\", new_text: \"…\" }}] }}))` (they may be left out of the list in `exec`'s description; they are in `ALL_TOOLS`). There is no workspace: no files, no shell, no network. Do not try commands, patches or sub-agents. Your last message is what the person reads, next to your proposals.",
        system_prompt(),
        names = tools::names().join(", ")
    )
}

// ---------------------------------------------------------------- a Codex turn

impl Assistant {
    /// One Codex turn: runs `codex exec` (or `resume`) in the sandbox, answers its tool calls
    /// and logs what it says, until it ends, Stop, or the turn's time is up.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_codex(
        &self,
        cx: &Codex,
        app: &App,
        job: &Job,
        ask: Ask,
        model: String,
        effort: String,
        owner: String,
        base: String,
        ev: &mut Events,
    ) -> Result<Value, String> {
        let started = Instant::now();
        let deadline = started + cx.s.turn_time;
        let token = random_hex(24);
        let (tx, rx) = mpsc::channel::<Msg>();
        lock(&cx.calls).insert(token.clone(), tx.clone());
        let _running = Running(cx, token.clone());
        let resume = ask
            .thread
            .as_deref()
            .filter(|t| is_thread_id(t) && cx.owns(t, &owner))
            .map(String::from);
        let mut turn = Turn {
            app,
            cfg: &self.cfg,
            server: llm::Server {
                host: String::new(),
                port: 0,
            },
            key: String::new(),
            effort: effort.clone(),
            base,
            cells: ask.cells.clone(),
            before: None,
            proposals: Vec::new(),
            stop: job.stop.clone(),
            deadline,
            chars_per_token: 3.0,
        };
        let prompt = codex_prompt(&ask, resume.is_some(), &turn.notebook_text(true));
        let name = format!("newlang-codex-{}", job.id);
        let args = cx.docker_args(
            &name,
            &cx.exec_args(&model, &effort, resume.as_deref(), &instructions()),
        );
        let mut child = Command::new(&cx.s.docker)
            .args(&args)
            .env(TOKEN_VAR, &token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start the Codex sandbox ({}): {e}", cx.s.docker))?;
        if let Some(mut i) = child.stdin.take() {
            std::thread::spawn(move || {
                let _ = i.write_all(prompt.as_bytes());
            });
        }
        if let Some(o) = child.stdout.take() {
            let tx = tx.clone();
            // what Codex prints, kept as it is when NEWLANG_CODEX_RECORD names a file (for
            // the tests' recorded turns; it holds the model's words, no keys)
            let mut record = std::env::var_os("NEWLANG_CODEX_RECORD").and_then(|f| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(f)
                    .ok()
            });
            std::thread::spawn(move || {
                for l in BufReader::new(o).lines() {
                    match l {
                        Ok(l) => {
                            if let Some(f) = record.as_mut() {
                                let _ = writeln!(f, "{l}");
                            }
                            if tx.send(Msg::Line(l)).is_err() {
                                return;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = tx.send(Msg::Eof);
            });
        }
        let errs = Arc::new(Mutex::new(VecDeque::<String>::new()));
        if let Some(e) = child.stderr.take() {
            let errs = errs.clone();
            std::thread::spawn(move || {
                for l in BufReader::new(e).lines().map_while(Result::ok) {
                    let mut q = lock(&errs);
                    q.push_back(tools::cap(&l, 300));
                    if q.len() > 12 {
                        q.pop_front();
                    }
                }
            });
        }
        drop(tx);
        ev.status(
            "thinking",
            &format!(
                "Codex ({model}, {effort}) is {}",
                if resume.is_some() {
                    "continuing the conversation"
                } else {
                    "starting"
                }
            ),
            json!({}),
        );
        let mut thread = resume.clone();
        let mut answer = String::new();
        let mut completed = None;
        let mut failed = None;
        let mut notes: Vec<String> = Vec::new();
        let mut calls = 0usize;
        let mut since_tool = false;
        loop {
            ev.tick();
            if job.stop.load(Ordering::SeqCst) {
                cx.kill(&name, &mut child);
                return Err("stopped".into());
            }
            if Instant::now() >= deadline {
                cx.kill(&name, &mut child);
                return Err(format!(
                    "the request took longer than {} minutes and was given up",
                    cx.s.turn_time.as_secs() / 60
                ));
            }
            let m = match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(m) => m,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            match m {
                Msg::Eof => break,
                Msg::Line(l) => {
                    for out in translate(&l) {
                        match out {
                            Out::Thread(t) => thread = Some(t),
                            Out::Thinking(t) if !t.trim().is_empty() => ev.send(
                                "thinking",
                                json!({ "text": format!("{}\n\n", t.trim_end()) }),
                            ),
                            Out::Thinking(_) => {}
                            Out::Text(t) => {
                                let sep = if since_tool { "\n\n" } else { "" };
                                ev.send("text", json!({ "text": format!("{sep}{t}") }));
                                since_tool = true;
                                answer = t;
                            }
                            Out::Step { name, text } => {
                                calls += 1;
                                let id = format!("codex_step_{calls}");
                                ev.send(
                                    "tool_call",
                                    json!({ "id": id, "name": name, "args": null }),
                                );
                                ev.send("tool_result", json!({ "id": id, "name": name, "ok": false, "text": tools::cap(&text, 3000) }));
                                since_tool = false;
                            }
                            Out::Note(n) => {
                                let n = redact(&n);
                                if !n.trim().is_empty() && !notes.contains(&n) {
                                    ev.status(
                                        "retrying",
                                        &format!("Codex: {}", tools::cap(&n, 300)),
                                        json!({}),
                                    );
                                    notes.push(n);
                                }
                            }
                            Out::Completed(u) => completed = Some(u),
                            Out::Failed(e) => failed = Some(redact(&e)),
                        }
                    }
                }
                Msg::Tool { name, args, reply } => {
                    calls += 1;
                    let id = format!("codex_call_{calls}");
                    let checked = tools::check(&name, &args).map(|_| args.clone());
                    ev.send(
                        "tool_call",
                        json!({ "id": id, "name": name, "args": checked.as_ref().ok() }),
                    );
                    let out = match &checked {
                        Ok(a) => {
                            ev.status("tool", &format!("running {name}"), json!({}));
                            turn.tool(&name, a, ev)
                        }
                        Err(e) => bad(e.clone()),
                    };
                    let text = tools::cap(&out.text, tools::MAX_RESULT);
                    ev.send("tool_result", json!({ "id": id, "name": name, "ok": out.ok, "text": tools::cap(&text, 3000) }));
                    let _ = reply.send((text, out.ok));
                    since_tool = false;
                    ev.status("thinking", "Codex is working", json!({}));
                }
            }
        }
        // the end of its output: the process ends too
        let until = Instant::now() + Duration::from_secs(10);
        while child.try_wait().ok().flatten().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
        }
        if child.try_wait().ok().flatten().is_none() {
            cx.kill(&name, &mut child);
        }
        if let Some(t) = &thread {
            cx.own(t, &owner);
        }
        if let Some(e) = failed {
            return Err(format!("Codex: {e}"));
        }
        let Some(usage) = completed else {
            let errs: Vec<String> = lock(&errs).iter().map(|l| redact(l)).collect();
            let why = notes
                .last()
                .cloned()
                .unwrap_or_else(|| tail(&errs.join("\n"), 600));
            return Err(format!(
                "Codex ended without an answer{}",
                if why.is_empty() {
                    String::new()
                } else {
                    format!(": {why}")
                }
            ));
        };
        let history = turn.history(&answer);
        Ok(json!({
            "reason": "answered", "text": answer, "history": history,
            "proposals": turn.proposals.len(), "steps": calls,
            "thread": thread, "model": model, "effort": effort,
            "usage": usage,
        }))
    }
}

/// What Codex is sent on standard input: the message and the notebook; for a new thread
/// the conversation so far, and for a resumed one a word that the notebook may have changed.
pub(crate) fn codex_prompt(ask: &Ask, resumed: bool, notebook: &str) -> String {
    let mut p = String::new();
    if resumed {
        p.push_str("(The notebook may have changed since your last answer: the person may have edited cells, or accepted or rejected your proposals. Its cells as they are now are below; read_cells gives them again. Proposals of earlier answers no longer count: propose again what is still needed.)\n\n");
    } else if !ask.conversation.is_empty() {
        p.push_str("The conversation so far (from another session):\n");
        for (role, content) in &ask.conversation {
            p.push_str(&format!("\n[{role}]\n{content}\n"));
        }
        p.push_str("\n(End of the conversation so far.)\n\n");
    }
    p.push_str(&ask.message);
    p.push_str("\n\n");
    p.push_str(notebook);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_ids_and_redaction() {
        assert!(is_thread_id("019a7b2c-1d2e-7f30-8a41-5b6c7d8e9f00"));
        assert!(!is_thread_id("../../etc/passwd"));
        assert_eq!(
            redact("bad key sk-ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnop here"),
            "bad key […] here"
        );
        assert_eq!(tail("abcdef", 3), "cdef");
        assert!(toml_text("a \"b\"\nc").starts_with("\"a \\\"b\\\"\\nc"));
    }
}
