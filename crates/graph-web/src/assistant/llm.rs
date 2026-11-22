//! A small HTTP/1.1 client for the model server (llama.cpp's `llama-server`, OpenAI-style),
//! on the standard library: plain `http://` to one host, the key sent as a Bearer token,
//! bodies with a length, chunked or ended by closing, and a streamed chat completion read
//! as server-sent events.
//!
//! Every wait is short (a quarter of a second) and between waits a `tick` is called: it
//! returns `false` to give up (Stop pressed, the turn's time up), and the deadlines are
//! checked, so nothing here blocks longer than that.

use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Where the model server is.
#[derive(Clone, Debug)]
pub struct Server {
    pub host: String,
    pub port: u16,
}

impl Server {
    /// `http://host:port` (a path after it is ignored).
    pub fn parse(url: &str) -> Result<Server, String> {
        let rest = url
            .trim()
            .strip_prefix("http://")
            .ok_or_else(|| "the model server's address must start with http://".to_string())?;
        let hostport = rest.split('/').next().unwrap_or("");
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) => (
                h,
                p.parse::<u16>().map_err(|_| format!("bad port in {url}"))?,
            ),
            None => (hostport, 80),
        };
        if host.is_empty() {
            return Err(format!("no host in {url}"));
        }
        Ok(Server {
            host: host.to_string(),
            port,
        })
    }
}

/// How long each part of a request may take.
#[derive(Clone, Copy, Debug)]
pub struct Timeouts {
    /// To connect.
    pub connect: Duration,
    /// From sending the request to the first token (or the head of the answer). Long: the
    /// server may be waking from sleep and loading the model, then reading a long prompt.
    pub first_token: Duration,
    /// The longest gap between two pieces of a streamed answer.
    pub idle: Duration,
    /// The longest one completion may take in all.
    pub total: Duration,
}

/// Why a request failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// Nothing listens there (the container is not running, or is starting).
    Refused,
    /// Another failure to connect.
    Connect(String),
    /// A deadline passed; which one.
    Timeout(&'static str),
    /// The server answered with this status and message.
    Status(u16, String),
    /// The connection broke, or the answer could not be read.
    Broken(String),
    /// `tick` said to give up.
    Cancelled,
}

impl Failure {
    /// Said plainly, for the page.
    pub fn plain(&self) -> String {
        match self {
            Failure::Refused => {
                "the model server is not running (nothing answers on its port)".into()
            }
            Failure::Connect(e) => format!("cannot reach the model server: {e}"),
            Failure::Timeout(w) => format!("the model server took too long ({w})"),
            Failure::Status(401, _) => {
                "the model server refused the key (check NEWLANG_LLM_KEY_FILE)".into()
            }
            Failure::Status(s, m) => format!("the model server answered {s}: {m}"),
            Failure::Broken(e) => format!("the connection to the model server broke: {e}"),
            Failure::Cancelled => "stopped".into(),
        }
    }
}

enum Mode {
    Length(usize),
    Chunked(Chunk),
    Close,
}

#[derive(Clone, Copy)]
enum Chunk {
    Size,
    Data(usize),
    End,
}

/// An answer being read: its status, and its body as it arrives.
pub struct Answer {
    pub status: u16,
    pub content_type: String,
    stream: TcpStream,
    raw: Vec<u8>,
    body: Vec<u8>,
    mode: Mode,
    done: bool,
}

const WAIT: Duration = Duration::from_millis(250);

/// Sends one request and reads the head of the answer by `head_deadline`.
pub fn send(
    server: &Server,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: Option<&str>,
    connect: Duration,
    head_deadline: Instant,
    tick: &mut dyn FnMut() -> bool,
) -> Result<Answer, Failure> {
    let addrs: Vec<_> = (server.host.as_str(), server.port)
        .to_socket_addrs()
        .map_err(|e| Failure::Connect(e.to_string()))?
        .collect();
    let mut stream = None;
    let mut last = Failure::Refused;
    for a in addrs {
        match TcpStream::connect_timeout(&a, connect) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => last = Failure::Refused,
            Err(e) if e.kind() == io::ErrorKind::TimedOut => last = Failure::Timeout("connecting"),
            Err(e) => last = Failure::Connect(e.to_string()),
        }
    }
    let mut stream = stream.ok_or(last)?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {}:{}\r\nAccept: text/event-stream, application/json\r\nConnection: close\r\n",
        server.host, server.port
    );
    if let Some(k) = key {
        head.push_str(&format!("Authorization: Bearer {k}\r\n"));
    }
    if let Some(b) = body {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            b.len()
        ));
    }
    head.push_str("\r\n");
    let mut bytes = head.into_bytes();
    if let Some(b) = body {
        bytes.extend_from_slice(b.as_bytes());
    }
    stream
        .write_all(&bytes)
        .map_err(|e| Failure::Broken(e.to_string()))?;
    let _ = stream.set_read_timeout(Some(WAIT));
    let mut raw = Vec::new();
    let mut buf = [0u8; 16384];
    let end = loop {
        if let Some(p) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break p;
        }
        if raw.len() > 64 << 10 {
            return Err(Failure::Broken("the answer's head is too long".into()));
        }
        if !tick() {
            return Err(Failure::Cancelled);
        }
        if Instant::now() >= head_deadline {
            return Err(Failure::Timeout("waiting for the first token"));
        }
        match stream.read(&mut buf) {
            Ok(0) => return Err(Failure::Broken("closed before answering".into())),
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(e) if waiting(&e) => {}
            Err(e) => return Err(Failure::Broken(e.to_string())),
        }
    };
    let head = String::from_utf8_lossy(&raw[..end]).into_owned();
    let raw = raw[end + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let status: u16 = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| Failure::Broken("not an HTTP answer".into()))?;
    let mut mode = Mode::Close;
    let mut content_type = String::new();
    for l in lines {
        let Some((k, v)) = l.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k == "content-length" {
            if let Ok(n) = v.parse() {
                if !matches!(mode, Mode::Chunked(_)) {
                    mode = Mode::Length(n);
                }
            }
        } else if k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked") {
            mode = Mode::Chunked(Chunk::Size);
        } else if k == "content-type" {
            content_type = v.to_ascii_lowercase();
        }
    }
    let mut a = Answer {
        status,
        content_type,
        stream,
        raw,
        body: Vec::new(),
        mode,
        done: false,
    };
    a.decode()?;
    Ok(a)
}

fn waiting(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

impl Answer {
    /// Moves what has arrived from `raw` into `body`, undoing chunking.
    fn decode(&mut self) -> Result<(), Failure> {
        match &mut self.mode {
            Mode::Close => self.body.append(&mut self.raw),
            Mode::Length(left) => {
                let n = (*left).min(self.raw.len());
                self.body.extend(self.raw.drain(..n));
                *left -= n;
                if *left == 0 {
                    self.done = true;
                }
            }
            Mode::Chunked(state) => loop {
                match *state {
                    Chunk::Size => {
                        let Some(p) = self.raw.windows(2).position(|w| w == b"\r\n") else {
                            break;
                        };
                        let line = String::from_utf8_lossy(&self.raw[..p]).into_owned();
                        self.raw.drain(..p + 2);
                        let hex = line.split(';').next().unwrap_or("").trim();
                        let n = usize::from_str_radix(hex, 16)
                            .map_err(|_| Failure::Broken("bad chunk".into()))?;
                        if n == 0 {
                            self.done = true;
                            break;
                        }
                        *state = Chunk::Data(n);
                    }
                    Chunk::Data(left) => {
                        if self.raw.is_empty() {
                            break;
                        }
                        let n = left.min(self.raw.len());
                        self.body.extend(self.raw.drain(..n));
                        *state = if n == left {
                            Chunk::End
                        } else {
                            Chunk::Data(left - n)
                        };
                    }
                    Chunk::End => {
                        if self.raw.len() < 2 {
                            break;
                        }
                        self.raw.drain(..2);
                        *state = Chunk::Size;
                    }
                }
            },
        }
        Ok(())
    }

    /// Reads more. `Ok(false)` when the body has ended.
    fn more(
        &mut self,
        idle_deadline: Instant,
        total_deadline: Instant,
        tick: &mut dyn FnMut() -> bool,
    ) -> Result<bool, Failure> {
        let mut buf = [0u8; 16384];
        loop {
            if self.done {
                return Ok(false);
            }
            if !tick() {
                return Err(Failure::Cancelled);
            }
            let now = Instant::now();
            if now >= total_deadline {
                return Err(Failure::Timeout("the answer as a whole"));
            }
            if now >= idle_deadline {
                return Err(Failure::Timeout("between two tokens"));
            }
            match self.stream.read(&mut buf) {
                Ok(0) => {
                    if matches!(self.mode, Mode::Close) {
                        self.done = true;
                        return Ok(false);
                    }
                    return Err(Failure::Broken("closed in the middle of the answer".into()));
                }
                Ok(n) => {
                    self.raw.extend_from_slice(&buf[..n]);
                    self.decode()?;
                    return Ok(true);
                }
                Err(e) if waiting(&e) => {}
                Err(e) => return Err(Failure::Broken(e.to_string())),
            }
        }
    }

    /// The whole body as text (at most 8 MiB), by the deadline.
    pub fn text(
        mut self,
        deadline: Instant,
        tick: &mut dyn FnMut() -> bool,
    ) -> Result<String, Failure> {
        while self.more(deadline, deadline, tick)? {
            if self.body.len() > 8 << 20 {
                return Err(Failure::Broken("the answer is too long".into()));
            }
        }
        Ok(String::from_utf8_lossy(&self.body).into_owned())
    }

    /// The next line of the body (without its line end); `None` at the end.
    fn line(
        &mut self,
        idle: Duration,
        total_deadline: Instant,
        tick: &mut dyn FnMut() -> bool,
    ) -> Result<Option<String>, Failure> {
        loop {
            if let Some(p) = self.body.iter().position(|b| *b == b'\n') {
                let mut l: Vec<u8> = self.body.drain(..=p).collect();
                l.pop();
                if l.last() == Some(&b'\r') {
                    l.pop();
                }
                return Ok(Some(String::from_utf8_lossy(&l).into_owned()));
            }
            if self.body.len() > 4 << 20 {
                return Err(Failure::Broken("one event is too long".into()));
            }
            if !self.more(Instant::now() + idle, total_deadline, tick)? {
                if self.body.is_empty() {
                    return Ok(None);
                }
                let l = std::mem::take(&mut self.body);
                return Ok(Some(String::from_utf8_lossy(&l).into_owned()));
            }
        }
    }
}

/// The message in an error body (`{"error":{"message":…}}` or text), short.
pub fn error_message(body: &str) -> String {
    let m = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v["error"]["message"]
                .as_str()
                .or_else(|| v["error"].as_str())
                .or_else(|| v["message"].as_str())
                .map(String::from)
        })
        .unwrap_or_else(|| body.trim().to_string());
    m.chars().take(400).collect()
}

/// A call the model asked for, as it came (arguments not yet read).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

/// One whole completion.
#[derive(Clone, Debug, Default)]
pub struct Completion {
    pub content: String,
    pub reasoning: String,
    pub calls: Vec<RawCall>,
    pub finish: String,
    /// The prompt's size in tokens, when the server says.
    pub prompt_tokens: Option<u64>,
}

/// A piece of a completion as it streams.
pub enum Piece<'a> {
    Thinking(&'a str),
    Text(&'a str),
    /// A call has started (its name is known).
    Call(&'a str),
}

/// Streams one chat completion (`request` is the body, `stream` is set here), giving each
/// piece to `on` as it comes; `tick` is called between waits.
pub fn chat(
    server: &Server,
    key: Option<&str>,
    request: &Value,
    t: Timeouts,
    tick: &mut dyn FnMut() -> bool,
    on: &mut dyn FnMut(Piece),
) -> Result<Completion, Failure> {
    let mut request = request.clone();
    request["stream"] = json!(true);
    request["stream_options"] = json!({ "include_usage": true });
    let body = request.to_string();
    let start = Instant::now();
    let total = start + t.total;
    let mut a = send(
        server,
        "POST",
        "/v1/chat/completions",
        key,
        Some(&body),
        t.connect,
        start + t.first_token,
        tick,
    )?;
    if a.status != 200 {
        let status = a.status;
        let text = a
            .text(Instant::now() + Duration::from_secs(10), tick)
            .unwrap_or_default();
        return Err(Failure::Status(status, error_message(&text)));
    }
    if !a.content_type.contains("event-stream") {
        // an answer not streamed: one JSON completion (or an error)
        let text = a.text(total, tick)?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| Failure::Broken("the answer is not JSON".into()))?;
        if v.get("error").is_some() {
            return Err(Failure::Status(500, error_message(&text)));
        }
        let mut c = Completion::default();
        let m = &v["choices"][0]["message"];
        c.content = m["content"].as_str().unwrap_or("").to_string();
        c.reasoning = m["reasoning_content"].as_str().unwrap_or("").to_string();
        for (k, tc) in m["tool_calls"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            c.calls.push(RawCall {
                id: tc["id"]
                    .as_str()
                    .map_or_else(|| format!("call_{k}"), String::from),
                name: tc["function"]["name"].as_str().unwrap_or("").to_string(),
                arguments: match &tc["function"]["arguments"] {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    v => v.to_string(),
                },
            });
        }
        c.finish = v["choices"][0]["finish_reason"]
            .as_str()
            .unwrap_or("")
            .to_string();
        c.prompt_tokens = v["usage"]["prompt_tokens"].as_u64();
        if !c.reasoning.is_empty() {
            on(Piece::Thinking(&c.reasoning));
        }
        if !c.content.is_empty() {
            on(Piece::Text(&c.content));
        }
        return Ok(c);
    }
    let mut c = Completion::default();
    let mut first = true;
    loop {
        let idle = if first {
            t.first_token.saturating_sub(start.elapsed()).max(WAIT)
        } else {
            t.idle
        };
        let Some(line) = a.line(idle, total, tick)? else {
            break;
        };
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if v.get("error").is_some() {
            return Err(Failure::Status(500, error_message(data)));
        }
        if let Some(n) = v["usage"]["prompt_tokens"].as_u64() {
            c.prompt_tokens = Some(n);
        }
        let ch = &v["choices"][0];
        if ch.is_null() {
            continue;
        }
        first = false;
        let d = &ch["delta"];
        if let Some(s) = d["reasoning_content"].as_str() {
            if !s.is_empty() {
                c.reasoning.push_str(s);
                on(Piece::Thinking(s));
            }
        }
        if let Some(s) = d["content"].as_str() {
            if !s.is_empty() {
                c.content.push_str(s);
                on(Piece::Text(s));
            }
        }
        for tc in d["tool_calls"].as_array().cloned().unwrap_or_default() {
            let k = tc["index"]
                .as_u64()
                .unwrap_or(c.calls.len().saturating_sub(1) as u64) as usize;
            if k > 32 {
                continue;
            }
            while c.calls.len() <= k {
                c.calls.push(RawCall::default());
            }
            let call = &mut c.calls[k];
            if let Some(id) = tc["id"].as_str() {
                call.id = id.to_string();
            }
            if let Some(n) = tc["function"]["name"].as_str() {
                let fresh = call.name.is_empty();
                call.name.push_str(n);
                if fresh {
                    on(Piece::Call(&call.name.clone()));
                }
            }
            match &tc["function"]["arguments"] {
                Value::String(s) => call.arguments.push_str(s),
                Value::Null => {}
                v => call.arguments.push_str(&v.to_string()),
            }
        }
        if let Some(f) = ch["finish_reason"].as_str() {
            c.finish = f.to_string();
        }
    }
    for (k, call) in c.calls.iter_mut().enumerate() {
        if call.id.is_empty() {
            call.id = format!("call_{k}");
        }
    }
    c.calls
        .retain(|x| !x.name.is_empty() || !x.arguments.is_empty());
    Ok(c)
}

/// A plain GET (for `/health`, `/props`, `/v1/models`): status and body.
pub fn get(
    server: &Server,
    path: &str,
    key: Option<&str>,
    timeout: Duration,
) -> Result<(u16, String), Failure> {
    let deadline = Instant::now() + timeout;
    let mut tick = || true;
    let a = send(server, "GET", path, key, None, timeout, deadline, &mut tick)?;
    let status = a.status;
    Ok((status, a.text(deadline, &mut tick)?))
}
