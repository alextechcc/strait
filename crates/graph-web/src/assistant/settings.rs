//! The assistant's providers, read from a small TOML file (`assistant.toml` in the server's
//! working directory, or the file `NEWLANG_ASSISTANT_CONFIG` / `--assistant-config` names):
//! which models the picker offers and how the Codex sandbox is set up. Nothing secret is in
//! it: the Codex login stays in the file `auth_file` names, which graph-web never opens (it
//! is bind-mounted into the sandbox for the `codex` binary to use).
//!
//! ```toml
//! default_provider = "codex"
//!
//! [local]
//! label = "Local: Swift-Bonsai-2"
//! efforts = ["low", "medium", "high", "xhigh"]
//!
//! [codex]
//! image = "newlang-codex:0.167.2"
//! network = "newlang-codex"
//! listen = "172.31.240.1:8795"
//! home = "/srv/newlang/codex-home"
//! auth_file = "/home/me/.codex/auth.json"
//! models = ["gpt-6.2-sol", "gpt-6.2-astra"]
//! default_model = "gpt-6.2-sol"
//! ```
//!
//! The reader takes the part of TOML this file needs: `[table]`, `key = value` with a
//! string, a whole number, `true`/`false` or a one-line list of strings, and `#` comments.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A value of the file.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Text(String),
    Number(i64),
    Bool(bool),
    List(Vec<String>),
}

/// Reads the file's text: each table's keys (the keys before any table are under `""`).
pub fn parse(text: &str) -> Result<HashMap<String, HashMap<String, Item>>, String> {
    let mut out: HashMap<String, HashMap<String, Item>> = HashMap::new();
    let mut table = String::new();
    out.insert(table.clone(), HashMap::new());
    for (n, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim().to_string();
        if line.is_empty() {
            continue;
        }
        let at = |e: &str| format!("line {}: {e}", n + 1);
        if let Some(t) = line.strip_prefix('[') {
            let t = t
                .strip_suffix(']')
                .ok_or_else(|| at("a table's name ends with ]"))?;
            table = t.trim().to_string();
            out.entry(table.clone()).or_default();
            continue;
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| at("expected `key = value`"))?;
        let k = k.trim().trim_matches('"').to_string();
        let v = value(v.trim()).map_err(|e| at(&e))?;
        out.entry(table.clone()).or_default().insert(k, v);
    }
    Ok(out)
}

fn strip_comment(s: &str) -> String {
    let (mut inside, mut esc) = (false, false);
    for (k, c) in s.char_indices() {
        if inside {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                inside = false;
            }
        } else if c == '"' {
            inside = true;
        } else if c == '#' {
            return s[..k].to_string();
        }
    }
    s.to_string()
}

fn value(v: &str) -> Result<Item, String> {
    if v == "true" || v == "false" {
        return Ok(Item::Bool(v == "true"));
    }
    if v.starts_with('"') || v.starts_with('\'') {
        return Ok(Item::Text(text(v)?));
    }
    if let Some(inner) = v.strip_prefix('[') {
        let inner = inner
            .strip_suffix(']')
            .ok_or("a list ends with ] on its line")?;
        let mut items = Vec::new();
        for part in split_list(inner) {
            let part = part.trim();
            if !part.is_empty() {
                items.push(text(part)?);
            }
        }
        return Ok(Item::List(items));
    }
    v.replace('_', "")
        .parse()
        .map(Item::Number)
        .map_err(|_| format!("not a value: {v}"))
}

fn split_list(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let (mut inside, mut esc) = (false, false);
    for c in s.chars() {
        if inside {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                inside = false;
            }
        } else if c == '"' {
            inside = true;
        } else if c == ',' {
            out.push(String::new());
            continue;
        }
        out.last_mut().unwrap().push(c);
    }
    out
}

/// A quoted string (`"…"` with JSON's escapes, or `'…'` taken as it is).
fn text(v: &str) -> Result<String, String> {
    if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        return Ok(v[1..v.len() - 1].to_string());
    }
    serde_json::from_str::<String>(v).map_err(|_| format!("not a quoted text: {v}"))
}

/// The local model's choices.
#[derive(Clone, Debug)]
pub struct Local {
    pub label: String,
    pub efforts: Vec<String>,
}

/// How Codex runs: the sandbox (a Docker container) and what the picker offers.
#[derive(Clone, Debug)]
pub struct Codex {
    pub label: String,
    /// The `docker` program (a path, or a name on `PATH`).
    pub docker: String,
    pub image: String,
    /// A Docker network made with `--internal`: its only way out is graph-web's port.
    pub network: String,
    /// graph-web's port for the sandbox, on the network's gateway address: the notebook's
    /// tools (MCP, `/mcp`) and `CONNECT` to `allow_hosts` only.
    pub listen: String,
    /// The sandbox's own Codex home (its sessions, so that a conversation can be resumed).
    pub home: PathBuf,
    /// The Codex login, bind-mounted read-write into the sandbox (Codex refreshes it); never
    /// opened by graph-web.
    pub auth_file: PathBuf,
    /// Hosts the sandbox may reach (port 443, through `CONNECT`); a name also allows its
    /// subdomains.
    pub allow_hosts: Vec<String>,
    /// The models offered when Codex cannot be asked for its list.
    pub models: Vec<String>,
    pub default_model: String,
    /// The efforts offered when Codex does not say which a model takes.
    pub efforts: Vec<String>,
    pub default_effort: String,
    /// The container's limits (`--memory`, `--cpus`, `--pids-limit`).
    pub memory: String,
    pub cpus: String,
    pub pids: u32,
    /// The most Codex turns running at once (over all sessions).
    pub max_running: usize,
    /// The longest one Codex turn may take.
    pub turn_time: Duration,
}

impl Codex {
    /// The address the sandbox reaches graph-web at (`listen`'s host).
    pub fn host(&self) -> &str {
        self.listen
            .rsplit_once(':')
            .map_or(self.listen.as_str(), |(h, _)| h)
    }
}

/// What the file says (or the defaults, when there is no file).
#[derive(Clone, Debug)]
pub struct Settings {
    /// `local` or `codex`.
    pub default_provider: String,
    pub local: Local,
    pub codex: Option<Codex>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            default_provider: "local".into(),
            local: Local {
                label: "Local: Swift-Bonsai-2".into(),
                efforts: ["low", "medium", "high", "xhigh"]
                    .map(String::from)
                    .to_vec(),
            },
            codex: None,
        }
    }
}

impl Settings {
    /// Reads the file at `path`.
    pub fn read(path: &Path) -> Result<Settings, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Settings::from_text(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn from_text(text: &str) -> Result<Settings, String> {
        let t = parse(text)?;
        let empty = HashMap::new();
        let top = t.get("").unwrap_or(&empty);
        let mut s = Settings::default();
        let get_text = |m: &HashMap<String, Item>, k: &str| match m.get(k) {
            Some(Item::Text(v)) => Ok(Some(v.clone())),
            None => Ok(None),
            Some(_) => Err(format!("`{k}` must be a text")),
        };
        let get_list = |m: &HashMap<String, Item>, k: &str| match m.get(k) {
            Some(Item::List(v)) => Ok(Some(v.clone())),
            None => Ok(None),
            Some(_) => Err(format!("`{k}` must be a list of texts")),
        };
        let get_number = |m: &HashMap<String, Item>, k: &str| match m.get(k) {
            Some(Item::Number(v)) if *v > 0 => Ok(Some(*v as u64)),
            None => Ok(None),
            Some(_) => Err(format!("`{k}` must be a whole number above 0")),
        };
        if let Some(p) = get_text(top, "default_provider")? {
            s.default_provider = p;
        }
        if let Some(l) = t.get("local") {
            if let Some(v) = get_text(l, "label")? {
                s.local.label = v;
            }
            if let Some(v) = get_list(l, "efforts")? {
                s.local.efforts = v;
            }
        }
        if let Some(c) = t.get("codex") {
            if c.get("enabled") != Some(&Item::Bool(false)) {
                let need = |k: &str| get_text(c, k)?.ok_or_else(|| format!("[codex] needs `{k}`"));
                let models = get_list(c, "models")?.unwrap_or_default();
                let codex = Codex {
                    label: get_text(c, "label")?.unwrap_or_else(|| "Codex (ChatGPT)".into()),
                    docker: get_text(c, "docker")?.unwrap_or_else(|| "docker".into()),
                    image: need("image")?,
                    network: need("network")?,
                    listen: need("listen")?,
                    home: need("home")?.into(),
                    auth_file: need("auth_file")?.into(),
                    allow_hosts: get_list(c, "allow_hosts")?.unwrap_or_else(|| {
                        ["chatgpt.com", "openai.com"].map(String::from).to_vec()
                    }),
                    default_model: get_text(c, "default_model")?
                        .or_else(|| models.first().cloned())
                        .unwrap_or_default(),
                    models,
                    efforts: get_list(c, "efforts")?.unwrap_or_else(|| {
                        ["low", "medium", "high", "xhigh"]
                            .map(String::from)
                            .to_vec()
                    }),
                    default_effort: get_text(c, "default_effort")?.unwrap_or_else(|| "low".into()),
                    memory: get_text(c, "memory")?.unwrap_or_else(|| "1g".into()),
                    cpus: get_text(c, "cpus")?.unwrap_or_else(|| "1".into()),
                    pids: get_number(c, "pids")?.unwrap_or(256) as u32,
                    max_running: get_number(c, "max_running")?.unwrap_or(2) as usize,
                    turn_time: Duration::from_secs(
                        60 * get_number(c, "turn_minutes")?.unwrap_or(15),
                    ),
                };
                if !codex.listen.contains(':') {
                    return Err("[codex] `listen` is host:port".into());
                }
                for n in codex.models.iter().chain([&codex.default_model]) {
                    if !n.is_empty() && !safe_name(n) {
                        return Err(format!("[codex] model name {n:?} is not a plain name"));
                    }
                }
                s.codex = Some(codex);
            }
        }
        if s.default_provider != "local" && s.default_provider != "codex" {
            return Err("`default_provider` is \"local\" or \"codex\"".into());
        }
        if s.default_provider == "codex" && s.codex.is_none() {
            s.default_provider = "local".into();
        }
        Ok(s)
    }
}

/// A model's or an effort's name as it may go into Codex's settings: letters, digits, `.`,
/// `-` and `_`, at most 64.
pub fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read() {
        let s = Settings::from_text(
            r#"
# which the panel picks first
default_provider = "codex"
[local]
efforts = ["low", "high"]   # a comment
[codex]
image = "newlang-codex:1"
network = "nl"
listen = "172.31.240.1:8795"
home = "/srv/h"
auth_file = '/home/me/.codex/auth.json'
models = ["gpt-a", "gpt-b"]
pids = 64
"#,
        )
        .unwrap();
        assert_eq!(s.default_provider, "codex");
        assert_eq!(s.local.efforts, vec!["low", "high"]);
        let c = s.codex.unwrap();
        assert_eq!(c.default_model, "gpt-a");
        assert_eq!(c.pids, 64);
        assert_eq!(c.host(), "172.31.240.1");
        assert_eq!(c.auth_file, PathBuf::from("/home/me/.codex/auth.json"));
        assert!(Settings::from_text("[codex]\nimage = \"x\"").is_err());
        assert!(Settings::from_text("default_provider = \"codex\"")
            .is_ok_and(|s| s.default_provider == "local"));
        assert!(!safe_name("gpt\"; rm"));
    }
}
