//! The browser as a host (`html.graph`'s `browser: Host: { rust: "graph_html::BrowserApp",
//! things: Element, events: BrowserEvent, commands: ElementCommand }`): the Rust side of a
//! page app.
//!
//! Three layers, each written once (book, "Events In, Events Out", the Rust side):
//!
//! - **The generator** writes, for a program that includes `html.graph`, `impl BrowserApp for
//!   App`: [`BrowserApp::LISTEN`] (only the elements, kinds and fields the program reads) and
//!   the routing `match (at, event)` from an element's path to the thing that hears it.
//! - **This crate** writes the loop: [`serve`] serves the page, listens where `LISTEN` says
//!   (the page script, [`LISTEN_JS`]), hands each event the browser reports to the app and
//!   sends the commands it answers back to the browsers. A page app's whole `main` is
//!   `graph_html::serve(App::new(), "0.0.0.0:8080")`.
//! - **The user** writes only `Outputs` for the outside things the program declared (a pager,
//!   a database), and passes it to [`serve_with`].
//!
//! An element is known by its path through ids (`todos → rows → 4 → box`), written on it as
//! `data-at="todos.rows.4.box"`; the page script sends `{ "at": [...], "type": "Change",
//! "fields": { "target.value": "milk" } }`, with only the fields `LISTEN` names.

use crate::patch::{Command, CommandsJson, Json};
pub use graph_runtime::host::{read_path, Listen, Step};
use std::io::{self, BufRead, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};

/// `ElementCommand`: what the program sends an element (set this text, insert, remove, …).
pub type ElementCommand = Command;

/// `Target`: the element an event happened on, as the program reads it. Only the fields
/// the program reads cross; the others are their defaults.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Target {
    /// What the element holds (an input's text).
    pub value: String,
    /// Whether a checkbox is checked.
    pub checked: bool,
}

macro_rules! kinds {
    ($($(#[$doc:meta])* $kind:ident { $($(#[$fdoc:meta])* $field:ident: $ty:ty),* $(,)? })*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
            pub struct $kind { $($(#[$fdoc])* pub $field: $ty,)* }
        )*

        /// `BrowserEvent`: an event an element reports.
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub enum BrowserEvent { $($kind($kind),)* }

        impl BrowserEvent {
            /// The kind, as the library names it (`Change`).
            #[must_use]
            pub fn kind(&self) -> &'static str {
                match self { $(BrowserEvent::$kind(_) => stringify!($kind),)* }
            }

            /// The event of kind `kind`, its fields read from `field` (a path such as
            /// `target.value`; a field not given is its default).
            fn read(kind: &str, field: &mut dyn FnMut(&str) -> Option<Field>) -> Option<BrowserEvent> {
                match kind {
                    $(stringify!($kind) => {
                        #[allow(unused_mut)]
                        let mut e = $kind::default();
                        $(e.$field = FromField::from_field(stringify!($field), field);)*
                        Some(BrowserEvent::$kind(e))
                    })*
                    _ => None,
                }
            }
        }
    };
}

kinds! {
    /// `Click`.
    Click { target: Target, time_ms: i64 }
    /// `DblClick`.
    DblClick { target: Target, time_ms: i64 }
    /// `InputEvent`: the text changed, as it is typed (the browser's `input` event).
    InputEvent { target: Target, time_ms: i64 }
    /// `Change`: the value was changed and left (a checkbox ticked, a text field left).
    Change { target: Target, time_ms: i64 }
    /// `KeyDown`.
    KeyDown {
        /// The key, as the browser names it (`Enter`, `Escape`, `a`).
        key: String,
        target: Target,
        time_ms: i64,
    }
    /// `Submit`: a form was sent (the browser does not leave the page).
    Submit { target: Target, time_ms: i64 }
    /// `FocusOut`: the element lost the focus.
    FocusOut { target: Target, time_ms: i64 }
    /// `Connected`: a browser opened the page. The host hands it into `connected` (the
    /// library's list of browsers), and the commands the program answers go to that browser
    /// alone (the page as it is now).
    Connected {}
}

/// A value the page script sent for one field.
#[derive(Clone, Debug, PartialEq)]
enum Field {
    Text(String),
    Bool(bool),
    Number(f64),
}

trait FromField: Sized {
    fn from_field(name: &str, field: &mut dyn FnMut(&str) -> Option<Field>) -> Self;
}

impl FromField for String {
    fn from_field(name: &str, field: &mut dyn FnMut(&str) -> Option<Field>) -> Self {
        match field(name) {
            Some(Field::Text(t)) => t,
            Some(Field::Number(n)) => n.to_string(),
            Some(Field::Bool(b)) => b.to_string(),
            None => String::new(),
        }
    }
}

impl FromField for bool {
    fn from_field(name: &str, field: &mut dyn FnMut(&str) -> Option<Field>) -> Self {
        matches!(field(name), Some(Field::Bool(true)))
    }
}

impl FromField for i64 {
    fn from_field(name: &str, field: &mut dyn FnMut(&str) -> Option<Field>) -> Self {
        match field(name) {
            Some(Field::Number(n)) => n as i64,
            Some(Field::Text(t)) => t.parse().unwrap_or(0),
            _ => 0,
        }
    }
}

impl FromField for Target {
    fn from_field(name: &str, field: &mut dyn FnMut(&str) -> Option<Field>) -> Self {
        let mut inner = |f: &str| field(&format!("{name}.{f}"));
        Target { value: String::from_field("value", &mut inner), checked: bool::from_field("checked", &mut inner) }
    }
}

/// A program that runs in browsers: what the generator writes for a program that includes
/// `html.graph`. `O` is where the program's own outside events go (its generated `Outputs`;
/// `()` when it sends nothing outside but to the page).
pub trait BrowserApp<O: ?Sized = ()> {
    /// Where the page listens, and what crosses: only what the program reads.
    const LISTEN: &'static [Listen];

    /// What the program sends before any event (the first look at the values it watches);
    /// the host calls it once, before any browser connects.
    fn start(&mut self, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        let _ = (commands, out);
    }

    /// An event the element at `at` reported (or, at `[connected]`, a browser that opened the
    /// page). The commands the program sends the browser go to `commands`, with the path of
    /// the thing each is sent to (empty: the browser itself, as a `Patch` of the page is);
    /// what the program sends its own outside things goes to `out`. A path no element of the
    /// program has now hands in nothing.
    fn browser(&mut self, at: &[Step], event: BrowserEvent, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O);
}

/// Where a browser that opens the page is handed in: `html.graph`'s list `connected`.
pub const CONNECTED: Step = Step::Name("connected");

/// An event as the page script sends it (`{"at":["todos","rows","4","box"],"type":"Change",
/// "fields":{"target.checked":true}}`), read against `listen`: the element's path and the
/// event. `None` when it is not JSON of that shape, or no listen has that path and kind.
#[must_use]
pub fn reported(listen: &[Listen], json: &str) -> Option<(Vec<Step>, BrowserEvent)> {
    let v = json::parse(json)?;
    let kind = v.get("type")?.text()?;
    let parts: Vec<String> = v
        .get("at")?
        .list()?
        .iter()
        .map(|p| match p {
            json::V::Text(t) => Some(t.clone()),
            json::V::Num(n) => Some(format!("{}", *n as u64)),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let at = read_path(listen, kind, &parts)?;
    let l = listen.iter().find(|l| l.kind == kind && l.fits(&at))?;
    let fields = v.get("fields");
    let value = |name: &str| fields.and_then(|f| f.get(name));
    if !l.passes(|f| value(f).and_then(json::V::text)) {
        return None;
    }
    let event = BrowserEvent::read(kind, &mut |name| {
        // only what the program reads crosses, whatever was sent
        if !l.fields.contains(&name) {
            return None;
        }
        match value(name)? {
            json::V::Text(t) => Some(Field::Text(t.clone())),
            json::V::Bool(b) => Some(Field::Bool(*b)),
            json::V::Num(n) => Some(Field::Number(*n)),
            _ => None,
        }
    })?;
    Some((at, event))
}

/// `LISTEN` as the page script reads it: `[{"at":["todos","rows",null,"box"],"kind":"Change",
/// "only":[["key",["Enter"]]],"fields":["target.checked"]}]`.
#[must_use]
pub fn listen_json(listen: &[Listen]) -> String {
    let mut s = String::from("[");
    for (i, l) in listen.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str("{\"at\":[");
        for (j, step) in l.at.iter().enumerate() {
            if j > 0 {
                s.push(',');
            }
            match step {
                Some(Step::Name(n)) => s.push_str(&Json(n).to_string()),
                Some(Step::Key(k)) => s.push_str(&k.to_string()),
                None => s.push_str("null"),
            }
        }
        s.push_str(&format!("],\"kind\":{},\"only\":[", Json(l.kind)));
        for (j, (f, vs)) in l.only.iter().enumerate() {
            if j > 0 {
                s.push(',');
            }
            let vs: Vec<String> = vs.iter().map(|v| Json(v).to_string()).collect();
            s.push_str(&format!("[{},[{}]]", Json(f), vs.join(",")));
        }
        s.push_str("],\"fields\":[");
        let fs: Vec<String> = l.fields.iter().map(|f| Json(f).to_string()).collect();
        s.push_str(&fs.join(","));
        s.push_str("]}");
    }
    s.push(']');
    s
}

/// The page script: listens where `LISTEN` says, sends `{ at, type, fields }`, and carries out
/// the commands the server sends (with `graph-patch.js`).
pub const LISTEN_JS: &str = include_str!("listen.js");

/// The page a browser is first sent: the place the page is shown in (`#page`, empty: the
/// program sends it whole when the browser connects), `LISTEN`, and the scripts.
#[must_use]
pub fn shell(listen: &[Listen], title: &str) -> String {
    let mut t = String::new();
    crate::escape(title, &mut t);
    format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{t}</title>\
<script src=\"assets/graph-patch.js\"></script></head>\
<body><div id=\"page\"></div>\
<script type=\"application/json\" id=\"graph-listen\">{}</script>\
<script src=\"assets/graph-listen.js\"></script></body></html>\n",
        listen_json(listen)
    )
}

/// Serves `app` at `addr` (`"0.0.0.0:8080"`): the whole `main` of a page app that sends
/// nothing outside but to the page. Runs until the listener fails.
pub fn serve<A: BrowserApp>(app: A, addr: impl ToSocketAddrs) -> io::Result<()> {
    serve_with(app, addr, ())
}

/// Serves `app` at `addr`, what it sends its own outside things going to `out`.
pub fn serve_with<A: BrowserApp<O>, O>(mut app: A, addr: impl ToSocketAddrs, mut out: O) -> io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    // no browser has the page yet: it is sent whole to each as it connects
    app.start(&mut |_, _| {}, &mut out);
    let mut browsers: Vec<TcpStream> = Vec::new();
    for conn in listener.incoming() {
        let Ok(mut conn) = conn else { continue };
        let Some((method, path, body)) = request(&mut conn) else { continue };
        match (method.as_str(), path.as_str()) {
            ("GET", "/") => {
                let _ = answer(&mut conn, "200 OK", "text/html; charset=utf-8", shell(A::LISTEN, "page").as_bytes());
            }
            ("GET", "/assets/graph-patch.js") => {
                let a = crate::assets::GRAPH_PATCH_JS;
                let _ = answer(&mut conn, "200 OK", a.content_type, a.bytes);
            }
            ("GET", "/assets/graph-listen.js") => {
                let _ = answer(&mut conn, "200 OK", "text/javascript; charset=utf-8", LISTEN_JS.as_bytes());
            }
            ("GET", "/events") => {
                // a browser opened the page: the commands the program answers go to it alone
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\n\r\n";
                if conn.write_all(head.as_bytes()).is_err() {
                    continue;
                }
                let mut first = Vec::new();
                app.browser(&[CONNECTED], BrowserEvent::Connected(Connected {}), &mut |_, c| first.push(c), &mut out);
                if send(&mut conn, &first).is_ok() {
                    browsers.push(conn);
                }
            }
            ("POST", "/event") => {
                let _ = answer(&mut conn, "204 No Content", "text/plain", b"");
                let Some((at, event)) = reported(A::LISTEN, &body) else { continue };
                let mut commands = Vec::new();
                app.browser(&at, event, &mut |_, c| commands.push(c), &mut out);
                if !commands.is_empty() {
                    browsers.retain_mut(|b| send(b, &commands).is_ok());
                }
            }
            _ => {
                let _ = answer(&mut conn, "404 Not Found", "text/plain", b"not found");
            }
        }
    }
    Ok(())
}

/// One request: its method, its path and its body.
fn request(conn: &mut TcpStream) -> Option<(String, String, String)> {
    let mut r = BufReader::new(conn.try_clone().ok()?);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next()?.to_string(), parts.next()?.to_string());
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().ok()?;
            }
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).ok()?;
    Some((method, path, String::from_utf8(body).ok()?))
}

fn answer(conn: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) -> io::Result<()> {
    write!(conn, "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())?;
    conn.write_all(body)
}

/// Commands to one browser, as one server-sent event.
fn send(conn: &mut TcpStream, commands: &[Command]) -> io::Result<()> {
    if commands.is_empty() {
        return Ok(());
    }
    write!(conn, "data: {}\n\n", CommandsJson(commands))?;
    conn.flush()
}

/// Just enough JSON for what the page script sends.
mod json {
    #[derive(Clone, Debug, PartialEq)]
    pub enum V {
        Null,
        Bool(bool),
        Num(f64),
        Text(String),
        List(Vec<V>),
        Obj(Vec<(String, V)>),
    }

    impl V {
        pub fn get(&self, k: &str) -> Option<&V> {
            match self {
                V::Obj(fs) => fs.iter().find(|(n, _)| n == k).map(|(_, v)| v),
                _ => None,
            }
        }
        pub fn text(&self) -> Option<&str> {
            match self {
                V::Text(t) => Some(t),
                _ => None,
            }
        }
        pub fn list(&self) -> Option<&[V]> {
            match self {
                V::List(xs) => Some(xs),
                _ => None,
            }
        }
    }

    pub fn parse(s: &str) -> Option<V> {
        let mut p = P { s: s.as_bytes(), i: 0 };
        let v = p.value()?;
        p.ws();
        (p.i == p.s.len()).then_some(v)
    }

    struct P<'a> {
        s: &'a [u8],
        i: usize,
    }

    impl P<'_> {
        fn ws(&mut self) {
            while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
                self.i += 1;
            }
        }
        fn eat(&mut self, c: u8) -> Option<()> {
            self.ws();
            (self.s.get(self.i) == Some(&c)).then(|| self.i += 1)
        }
        fn word(&mut self, w: &str, v: V) -> Option<V> {
            self.s[self.i..].starts_with(w.as_bytes()).then(|| {
                self.i += w.len();
                v
            })
        }
        fn value(&mut self) -> Option<V> {
            self.ws();
            match *self.s.get(self.i)? {
                b'n' => self.word("null", V::Null),
                b't' => self.word("true", V::Bool(true)),
                b'f' => self.word("false", V::Bool(false)),
                b'"' => self.text().map(V::Text),
                b'[' => {
                    self.i += 1;
                    let mut xs = Vec::new();
                    if self.eat(b']').is_some() {
                        return Some(V::List(xs));
                    }
                    loop {
                        xs.push(self.value()?);
                        if self.eat(b']').is_some() {
                            return Some(V::List(xs));
                        }
                        self.eat(b',')?;
                    }
                }
                b'{' => {
                    self.i += 1;
                    let mut fs = Vec::new();
                    if self.eat(b'}').is_some() {
                        return Some(V::Obj(fs));
                    }
                    loop {
                        self.ws();
                        let k = self.text()?;
                        self.eat(b':')?;
                        fs.push((k, self.value()?));
                        if self.eat(b'}').is_some() {
                            return Some(V::Obj(fs));
                        }
                        self.eat(b',')?;
                    }
                }
                _ => {
                    let start = self.i;
                    while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c)) {
                        self.i += 1;
                    }
                    std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok().map(V::Num)
                }
            }
        }
        fn text(&mut self) -> Option<String> {
            if self.s.get(self.i) != Some(&b'"') {
                return None;
            }
            self.i += 1;
            let mut out = String::new();
            loop {
                let rest = std::str::from_utf8(&self.s[self.i..]).ok()?;
                let c = rest.chars().next()?;
                self.i += c.len_utf8();
                match c {
                    '"' => return Some(out),
                    '\\' => {
                        let e = *self.s.get(self.i)?;
                        self.i += 1;
                        match e {
                            b'n' => out.push('\n'),
                            b't' => out.push('\t'),
                            b'r' => out.push('\r'),
                            b'b' => out.push('\u{8}'),
                            b'f' => out.push('\u{c}'),
                            b'u' => {
                                let hex = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                                self.i += 4;
                                out.push(char::from_u32(u32::from_str_radix(hex, 16).ok()?)?);
                            }
                            c => out.push(c as char),
                        }
                    }
                    c => out.push(c),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TITLE_BOX: Step = Step::Name("title_box");
    const TODOS: Step = Step::Name("todos");
    const ROWS: Step = Step::Name("rows");
    const DONE: Step = Step::Name("done");
    const LISTEN: &[Listen] = &[
        Listen { at: &[Some(TITLE_BOX)], kind: "KeyDown", only: &[("key", &["Enter", "Escape"])], fields: &["key", "target.value"] },
        Listen { at: &[Some(TODOS), Some(ROWS), None, Some(DONE)], kind: "Change", only: &[], fields: &["target.checked"] },
    ];

    /// What the page script sends is read against `LISTEN`: the path as its constants, only
    /// the fields it names, nothing for a key it does not let through.
    #[test]
    fn an_event_is_read_against_listen() {
        let (at, e) = reported(LISTEN, r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"Enter","target.value":"milk","time_ms":5}}"#).unwrap();
        assert_eq!(at, [TITLE_BOX]);
        assert_eq!(e, BrowserEvent::KeyDown(KeyDown { key: "Enter".into(), target: Target { value: "milk".into(), checked: false }, time_ms: 0 }));
        assert_eq!(reported(LISTEN, r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"a"}}"#), None);
        let (at, e) = reported(LISTEN, r#"{"at":["todos","rows",4,"done"],"type":"Change","fields":{"target.checked":true,"target.value":"on"}}"#).unwrap();
        assert_eq!(at, [TODOS, ROWS, Step::Key(4), DONE]);
        assert_eq!(e, BrowserEvent::Change(Change { target: Target { value: String::new(), checked: true }, time_ms: 0 }));
        assert_eq!(reported(LISTEN, r#"{"at":["todos","rows","x","done"],"type":"Change","fields":{}}"#), None);
        assert_eq!(reported(LISTEN, "not json"), None);
    }

    /// `LISTEN` is written for the page script as JSON.
    #[test]
    fn listen_is_written_as_json() {
        assert_eq!(
            listen_json(LISTEN),
            r#"[{"at":["title_box"],"kind":"KeyDown","only":[["key",["Enter","Escape"]]],"fields":["key","target.value"]},{"at":["todos","rows",null,"done"],"kind":"Change","only":[],"fields":["target.checked"]}]"#
        );
        assert!(shell(LISTEN, "a <page>").contains("<title>a &lt;page&gt;</title>"));
    }
}
