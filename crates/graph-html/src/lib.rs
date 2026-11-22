//! A UI library for the graph language.
//!
//! The UI and its state live in a graph. What crosses to Rust is as plain as HTML itself:
//! a view is a list of [`Node`]s in document order, and what comes back from the page is
//! an [`Event`]. This crate holds those types (the graph side, `html.graph`, defines the
//! same shapes in the book's notation, and writes them out as HTML with `render`; binding
//! them to these types with `export … =` waits for stores of lists of structs), turns a view
//! into HTML, and serves it with
//! [htmx](https://htmx.org): an element posts its event, the program settles, and the
//! element named as the target is replaced by its new self.

use graph_runtime::Vector;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attr {
    pub name: String,
    pub value: String,
}

/// The start of an element. Its children follow, up to the matching [`Close`].
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub kind: String,
    pub attrs: Vector<Attr>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Text(pub String);

/// The end of an element. (`html.graph`'s closing node also names its element; here the
/// renderer knows it from the elements still open.)
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Close;

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Open(Open),
    Text(Text),
    Close(Close),
}

/// What the page sends: the name an element gave its event, and the element's value.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Event {
    pub name: String,
    pub value: String,
}

/// Elements that have no content and no closing tag.
const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

/// Attributes that are present or absent: written when their value is `true`, left out otherwise.
const BOOLEAN: &[&str] = &["selected", "checked", "disabled", "hidden", "readonly", "required", "autofocus", "multiple", "open"];

/// Writes `s` escaped for HTML: `&`, `<`, `>` and `"` as `html.graph`'s `esc` writes them
/// (`tests/html_graph.rs` checks that the two agree), and `'` as `&#39;`.
pub fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}

fn open_tag(o: &Open, out: &mut String) {
    out.push('<');
    out.push_str(&o.kind);
    for a in o.attrs.iter() {
        if BOOLEAN.contains(&a.name.as_str()) {
            if a.value == "true" {
                out.push(' ');
                out.push_str(&a.name);
            }
            continue;
        }
        out.push(' ');
        out.push_str(&a.name);
        out.push_str("=\"");
        escape(&a.value, out);
        out.push('"');
    }
    out.push('>');
}

/// The view as HTML.
pub fn render(nodes: &[Node]) -> String {
    let mut out = String::new();
    let mut open: Vec<&str> = Vec::new();
    for n in nodes {
        match n {
            Node::Open(o) => {
                open_tag(o, &mut out);
                open.push(&o.kind);
            }
            Node::Text(t) => escape(&t.0, &mut out),
            Node::Close(_) => {
                if let Some(tag) = open.pop() {
                    if !VOID.contains(&tag) {
                        out.push_str("</");
                        out.push_str(tag);
                        out.push('>');
                    }
                }
            }
        }
    }
    out
}

/// The nodes of the element with this id: from its opening node to its closing one.
pub fn element<'a>(nodes: &'a [Node], id: &str) -> Option<&'a [Node]> {
    let start = nodes.iter().position(|n| matches!(n, Node::Open(o) if o.attrs.iter().any(|a| a.name == "id" && a.value == id)))?;
    let mut depth = 0usize;
    for (i, n) in nodes[start..].iter().enumerate() {
        match n {
            Node::Open(_) => depth += 1,
            Node::Close(_) => {
                depth -= 1;
                if depth == 0 {
                    return Some(&nodes[start..=start + i]);
                }
            }
            Node::Text(_) => {}
        }
    }
    None
}

/// The page around a view: the document, and htmx.
pub fn page(title: &str, body: &str) -> String {
    let mut t = String::new();
    escape(title, &mut t);
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{t}</title><script src=\"https://unpkg.com/htmx.org@2.0.4\"></script><style>{STYLE}</style></head><body>{body}</body></html>\n"
    )
}

const STYLE: &str = "body{font:16px/1.5 system-ui,sans-serif;max-width:34rem;margin:3rem auto;padding:0 1rem}\
input,select,button{font:inherit;padding:.4rem .5rem;margin:.2rem 0}.row{display:flex;gap:.5rem;align-items:center;flex-wrap:wrap}\
.result{font-size:1.4rem;margin-top:1rem}.error{color:#b00020}.muted{color:#666;font-size:.9rem}\
pre{background:#f4f4f6;padding:.6rem .8rem;border-radius:6px;overflow-x:auto;font-size:.85rem}\
.graph{width:100%;max-height:22rem;margin-top:.5rem}.graph line{stroke:#9aa;stroke-width:1.5}\
.graph rect{fill:#eef1fb;stroke:#5b6aa8}.graph .input rect{fill:#e8f5e9;stroke:#3c8d53}\
.graph .constant rect{fill:#fff7e0;stroke:#b8902a}.graph .record rect{fill:#fde9ec;stroke:#b8475a}\
.graph text{font-size:13px;text-anchor:middle;font-family:ui-monospace,monospace}";

// ------------------------------------------------------------------------------ the server

pub struct Request {
    pub method: String,
    pub path: String,
    /// The id htmx will replace (`HX-Target`), if the request came from htmx.
    pub target: Option<String>,
    pub body: String,
}

pub struct Response {
    pub status: u16,
    pub body: String,
}

fn decode(s: &str) -> String {
    let (mut out, b) = (Vec::new(), s.as_bytes());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) => {
                match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A form body (`a=1&b=two+words`) as its fields.
pub fn form(body: &str) -> Vec<(String, String)> {
    body.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(k, v)| (decode(k), decode(v))).collect()
}

/// Answer one request. `app` is the whole application: given the event of this request,
/// if it has one, it returns the view.
pub fn respond(title: &str, req: &Request, app: &mut dyn FnMut(Option<Event>) -> Vec<Node>) -> Response {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => Response { status: 200, body: page(title, &render(&app(None))) },
        ("POST", "/event") => {
            let fields = form(&req.body);
            let get = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
            let view = app(Some(Event { name: get("event"), value: get("value") }));
            // htmx replaces one element: send that element, or the whole view
            let part = req.target.as_deref().and_then(|id| element(&view, id));
            Response { status: 200, body: render(part.unwrap_or(&view)) }
        }
        _ => Response { status: 404, body: "not found".into() },
    }
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut r = BufReader::new(stream);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next()?.to_string(), parts.next()?.to_string());
    let (mut length, mut target) = (0usize, None);
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => length = v.trim().parse().unwrap_or(0),
                "hx-target" => target = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }
    let mut body = vec![0; length.min(1 << 20)];
    r.read_exact(&mut body).ok()?;
    Some(Request { method, path, target, body: String::from_utf8_lossy(&body).into_owned() })
}

/// Serve the application on a listener, one request at a time, until the process ends.
pub fn serve_on(listener: TcpListener, title: &str, mut app: impl FnMut(Option<Event>) -> Vec<Node>) -> std::io::Result<()> {
    for stream in listener.incoming() {
        let mut stream = stream?;
        let Some(req) = read_request(&stream) else { continue };
        let res = respond(title, &req, &mut app);
        let reason = if res.status == 200 { "OK" } else { "Not Found" };
        let _ = write!(
            stream,
            "HTTP/1.1 {} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            res.status,
            res.body.len(),
            res.body
        );
    }
    Ok(())
}

/// Serve on `addr`. If that port is taken by another program, say so and use a free one.
pub fn serve(addr: &str, title: &str, app: impl FnMut(Option<Event>) -> Vec<Node>) -> std::io::Result<()> {
    let listener = match TcpListener::bind(addr) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            let host = addr.rsplit_once(':').map_or(addr, |p| p.0);
            eprintln!("{addr} is in use by another program; using a free port instead");
            TcpListener::bind((host, 0))?
        }
        Err(e) => return Err(e),
    };
    println!("{title}: http://{}", listener.local_addr()?);
    serve_on(listener, title, app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(tag: &str, attrs: &[(&str, &str)]) -> Node {
        Node::Open(Open { kind: tag.into(), attrs: attrs.iter().map(|(n, v)| Attr { name: n.to_string(), value: v.to_string() }).collect() })
    }

    #[test]
    fn renders_like_html() {
        let view = vec![
            open("div", &[("id", "app")]),
            open("input", &[("value", "a\"b"), ("disabled", "false"), ("required", "true")]),
            Node::Close(Close),
            open("p", &[("id", "msg")]),
            Node::Text(Text("1 < 2 & 3".into())),
            Node::Close(Close),
            Node::Close(Close),
        ];
        assert_eq!(render(&view), "<div id=\"app\"><input value=\"a&quot;b\" required><p id=\"msg\">1 &lt; 2 &amp; 3</p></div>");
        assert_eq!(render(element(&view, "msg").unwrap()), "<p id=\"msg\">1 &lt; 2 &amp; 3</p>");
        assert!(element(&view, "nope").is_none());
    }

    #[test]
    fn reads_forms() {
        assert_eq!(form("event=amount&value=1%2C5+km%21"), [("event".to_string(), "amount".to_string()), ("value".to_string(), "1,5 km!".to_string())]);
    }
}
