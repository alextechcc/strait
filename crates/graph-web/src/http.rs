//! HTTP as the page uses it: a request read from bytes (`parse_request`), a form's fields
//! (`form`), and a response written as bytes.

use super::*;

/// One HTTP request, as much as the page uses.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub body: String,
    /// The `sid` cookie, when the browser sent one.
    pub session: Option<String>,
    /// The address the request came from.
    pub client: Option<IpAddr>,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: String,
    /// A new session id to set as the `sid` cookie.
    pub set_session: Option<String>,
    /// A file name: the answer is a file to save (`Content-Disposition: attachment`).
    pub download: Option<String>,
    /// The browser may keep the answer for a day (the vendored libraries, which change only
    /// with a new build); everything else is `no-store`.
    pub cache: bool,
}

impl Response {
    pub(crate) fn json(v: Value) -> Response {
        Response {
            status: 200,
            content_type: "application/json; charset=utf-8",
            body: v.to_string(),
            set_session: None,
            download: None,
            cache: false,
        }
    }
    pub(crate) fn not_found() -> Response {
        Response::plain(404, "not found")
    }
    /// A plain-text answer.
    pub fn plain(status: u16, body: &str) -> Response {
        Response {
            status,
            content_type: "text/plain; charset=utf-8",
            body: body.into(),
            set_session: None,
            download: None,
            cache: false,
        }
    }
    /// The response as HTTP/1.1 bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let reason = match self.status {
            200 => "OK",
            400 => "Bad Request",
            403 => "Forbidden",
            404 => "Not Found",
            408 => "Request Timeout",
            409 => "Conflict",
            413 => "Payload Too Large",
            500 => "Internal Server Error",
            503 => "Service Unavailable",
            _ => "Error",
        };
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: {}\r\nConnection: close\r\n",
            self.status,
            reason,
            self.content_type,
            self.body.len(),
            if self.cache { "public, max-age=86400" } else { "no-store" }
        );
        if let Some(s) = &self.set_session {
            head.push_str(&format!(
                "Set-Cookie: sid={s}; Path=/; SameSite=Strict; HttpOnly\r\n"
            ));
        }
        if let Some(f) = &self.download {
            let f: String = f
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
                .collect();
            head.push_str(&format!(
                "Content-Disposition: attachment; filename=\"{f}\"\r\n"
            ));
        }
        head.push_str("\r\n");
        let mut out = head.into_bytes();
        out.extend_from_slice(self.body.as_bytes());
        out
    }
}

/// Reads one request from the bytes of a connection: the request line, the headers, and a
/// body of `Content-Length` bytes. `None` when the bytes are not a whole request yet, or
/// are not a request (`main.rs` stops reading at its size and time limits). The body is
/// decoded as text only once it is all there.
pub fn parse_request(bytes: &[u8]) -> Option<Request> {
    let end = bytes.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&bytes[..end]);
    let rest = &bytes[end + 4..];
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?.to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target, String::new()),
    };
    let mut len = 0usize;
    let mut session = None;
    for l in lines {
        let Some((k, v)) = l.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k == "content-length" {
            len = v.parse().ok()?;
        } else if k == "cookie" {
            for c in v.split(';') {
                if let Some(id) = c.trim().strip_prefix("sid=") {
                    session = Some(id.to_string());
                }
            }
        }
    }
    let body = rest.get(..len)?;
    Some(Request {
        method,
        path,
        query,
        body: String::from_utf8_lossy(body).into_owned(),
        session,
        client: None,
    })
}

/// `a=1&b=x%20y` as pairs, decoded (bytes first, then text: a bad escape is kept as it is).
pub fn form(s: &str) -> Vec<(String, String)> {
    pub(crate) fn hex(c: u8) -> Option<u8> {
        (c as char).to_digit(16).map(|d| d as u8)
    }
    pub(crate) fn dec(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'+' => out.push(b' '),
                b'%' => match (
                    b.get(i + 1).copied().and_then(hex),
                    b.get(i + 2).copied().and_then(hex),
                ) {
                    (Some(h), Some(l)) => {
                        out.push(h * 16 + l);
                        i += 2;
                    }
                    _ => out.push(b'%'),
                },
                c => out.push(c),
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (dec(k), dec(v)),
            None => (dec(p), String::new()),
        })
        .collect()
}

pub(crate) fn get<'a>(pairs: &'a [(String, String)], k: &str) -> Option<&'a str> {
    pairs.iter().find(|p| p.0 == k).map(|p| p.1.as_str())
}

pub(crate) fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}
