//! Target for the reactive page (book section 15,
//! `crates/graph/examples/reactive_page/page.graph`).
//!
//! Everything about the HTML is known: the tags, the attributes, the classes, the order.
//! What is left is the database (a `HashMap`, since the ids arrive at run time), the
//! lookups, and the escaping. Each output is written with one `write!` into one `String`,
//! escaping as it goes; the node lists are `const` nodes around the one text that is not
//! known. The outputs fall into three groups, each worked out again only when what it reads
//! changed:
//!
//! - *who*: `top`, `side`, `top_nodes`, `side_nodes`: the selected user's class and name;
//! - *talk*: the comments, each with its author's class and name;
//! - `html`: `top`, `side` and `talk` put together.

use crate::{graph_runtime, graph_std}; // see targets.rs
use graph_runtime::Graph;
use graph_std::VecList;
use std::borrow::Cow;
use std::collections::hash_map::{Entry, HashMap};
use std::fmt::{self, Write as _};

// ---------------------------------------------------------------- HTML as values

#[derive(Clone, Debug, PartialEq)]
pub struct Attr {
    pub name: Cow<'static, str>,
    pub value: Cow<'static, str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub kind: Cow<'static, str>,
    pub attrs: VecList<Attr>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub words: Cow<'static, str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Close {
    pub kind: Cow<'static, str>,
}

/// `Node: Open | Text | Close`, told apart by `node`, which is not stored.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Open(Open),
    Text(Text),
    Close(Close),
}

const fn open(kind: &'static str, attrs: &'static [Attr]) -> Node {
    Node::Open(Open { kind: Cow::Borrowed(kind), attrs: VecList::from_static(attrs) })
}
const fn text(words: &'static str) -> Node {
    Node::Text(Text { words: Cow::Borrowed(words) })
}
const fn close(kind: &'static str) -> Node {
    Node::Close(Close { kind: Cow::Borrowed(kind) })
}
const fn class(value: &'static str) -> Attr {
    Attr { name: Cow::Borrowed("class"), value: Cow::Borrowed(value) }
}

const CLASS_USER: &[Attr] = &[class("user")];
const CLASS_MISSING: &[Attr] = &[class("user missing")];
const CLASS_PROFILE: &[Attr] = &[class("profile")];

// ---------------------------------------------------------------- the component

/// `UserProfile & { db, user_id }`: whether the user is known, and what is shown.
#[derive(Clone, Copy)]
struct Who<'a> {
    missing: bool,
    shown: &'a str,
}

impl<'a> Who<'a> {
    fn of(db: &'a HashMap<String, String>, id: &'a str) -> Who<'a> {
        match db.get(id) {
            Some(name) => Who { missing: false, shown: name },
            None => Who { missing: true, shown: id },
        }
    }
    fn class(self) -> &'static str {
        if self.missing { "user missing" } else { "user" }
    }
    /// `view`: the name in a `span`. The class is one of two known attributes, so it is a
    /// `const` list; only the name is copied.
    fn view(self) -> [Node; 3] {
        let attrs = if self.missing { CLASS_MISSING } else { CLASS_USER };
        [
            open("span", attrs),
            Node::Text(Text { words: Cow::Owned(self.shown.to_owned()) }),
            close("span"),
        ]
    }
}

/// `esc`: the four `replace`s, in one pass and with no `String` of its own.
struct Esc<'a>(&'a str);

impl fmt::Display for Esc<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rest = self.0;
        while let Some(i) = rest.find(['&', '<', '>', '"']) {
            f.write_str(&rest[..i])?;
            f.write_str(match rest.as_bytes()[i] {
                b'&' => "&amp;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                _ => "&quot;",
            })?;
            rest = &rest[i + 1..];
        }
        f.write_str(rest)
    }
}

/// The users as a map from id to name; `{}` when an id is given two names (`NotUnique`).
fn index(users: VecList<(String, String)>) -> HashMap<String, String> {
    let mut db = HashMap::with_capacity(users.len());
    for (id, name) in users.into_vec() {
        match db.entry(id) {
            Entry::Vacant(e) => {
                e.insert(name);
            }
            Entry::Occupied(e) if *e.get() != name => return HashMap::new(),
            Entry::Occupied(_) => {}
        }
    }
    db
}

// ---------------------------------------------------------------- the page

pub struct PageInputs {
    pub users: VecList<(String, String)>,
    pub selected: String,
    pub comments: VecList<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct PageOutputs {
    pub html: String,
    pub side: String,
    pub side_nodes: VecList<Node>,
    pub talk: String,
    pub top: String,
    pub top_nodes: VecList<Node>,
}

pub struct Page {
    /// All the page reads of `users`: they are not kept themselves.
    db: HashMap<String, String>,
    comments: VecList<(String, String)>,
    selected: String,
    top: String,
    side: String,
    talk: String,
    html: String,
    top_nodes: VecList<Node>,
    side_nodes: VecList<Node>,
    who_stale: bool,
    talk_stale: bool,
    who_changed: bool,
    talk_changed: bool,
    html_changed: bool,
}

pub struct PageSettled<'a> {
    g: &'a Page,
}

fn top(w: Who) -> String {
    format!("<header>Signed in as <span class=\"{}\">{}</span></header>", w.class(), Esc(w.shown))
}

fn side(w: Who) -> String {
    format!(
        "<aside class=\"profile\">Profile: <span class=\"{}\">{}</span></aside>",
        w.class(),
        Esc(w.shown)
    )
}

fn nodes(start: Node, words: &'static str, end: &'static str, w: Who) -> VecList<Node> {
    let [a, b, c] = w.view();
    VecList::from_vec(vec![start, text(words), a, b, c, close(end)])
}

fn talk(db: &HashMap<String, String>, comments: &VecList<(String, String)>) -> String {
    let mut s = String::from("<ul class=\"comments\">");
    for (author, words) in comments.iter() {
        let w = Who::of(db, author);
        let _ = write!(
            s,
            "<li><span class=\"{}\">{}</span>{}</li>",
            w.class(),
            Esc(w.shown),
            Esc(words)
        );
    }
    s.push_str("</ul>");
    s
}

/// `html`, written into `s` (a settle reuses the old page's buffer).
fn html_into(s: &mut String, top: &str, side: &str, talk: &str) {
    const OPEN: &str = "<main>";
    const BODY: &str = "<div class=\"body\">";
    const CLOSE: &str = "</div></main>";
    s.clear();
    s.reserve(OPEN.len() + BODY.len() + CLOSE.len() + top.len() + side.len() + talk.len());
    for part in [OPEN, top, BODY, side, talk, CLOSE] {
        s.push_str(part);
    }
}

impl Page {
    pub fn new(inputs: PageInputs) -> Page {
        let PageInputs { users, selected, comments } = inputs;
        let db = index(users);
        let w = Who::of(&db, &selected);
        let (top, side) = (top(w), side(w));
        let top_nodes = nodes(open("header", &[]), "Signed in as ", "header", w);
        let side_nodes = nodes(open("aside", CLASS_PROFILE), "Profile: ", "aside", w);
        let talk = talk(&db, &comments);
        let mut html = String::new();
        html_into(&mut html, &top, &side, &talk);
        Page {
            db,
            comments,
            selected,
            top,
            side,
            talk,
            html,
            top_nodes,
            side_nodes,
            who_stale: false,
            talk_stale: false,
            who_changed: false,
            talk_changed: false,
            html_changed: false,
        }
    }

    /// A new database reaches the selected user if their entry changed, and the comments if
    /// any author's did: one lookup each, not a rendering.
    pub fn set_users(&mut self, v: impl Into<VecList<(String, String)>>) {
        let db = index(v.into());
        let differs = |id: &str| self.db.get(id) != db.get(id);
        self.who_stale |= differs(&self.selected);
        self.talk_stale |= self.comments.iter().any(|(author, _)| differs(author));
        self.db = db;
    }

    pub fn set_selected(&mut self, v: impl Into<String>) {
        let v = v.into();
        if self.selected != v {
            self.selected = v;
            self.who_stale = true;
        }
    }

    pub fn set_comments(&mut self, v: impl Into<VecList<(String, String)>>) {
        let v = v.into();
        if self.comments != v {
            self.comments = v;
            self.talk_stale = true;
        }
    }

    pub const fn is_stale(&self) -> bool {
        self.who_stale || self.talk_stale
    }

    pub fn settle(&mut self) -> PageSettled<'_> {
        self.who_changed = false;
        self.talk_changed = false;
        self.html_changed = false;
        if self.who_stale {
            let w = Who::of(&self.db, &self.selected);
            let top = top(w);
            // `top` shows the class and the escaped name, and escaping keeps texts apart,
            // so the other three change exactly when it does
            if top != self.top {
                self.top = top;
                self.side = side(w);
                self.top_nodes = nodes(open("header", &[]), "Signed in as ", "header", w);
                self.side_nodes = nodes(open("aside", CLASS_PROFILE), "Profile: ", "aside", w);
                self.who_changed = true;
            }
            self.who_stale = false;
        }
        if self.talk_stale {
            let talk = talk(&self.db, &self.comments);
            if talk != self.talk {
                self.talk = talk;
                self.talk_changed = true;
            }
            self.talk_stale = false;
        }
        // `top` ends at its first `</header>` and `side` at its first `</aside>` (escaping
        // keeps `<` out of the texts), so `html` changes exactly when one of its parts does:
        // no comparison, and the old buffer is written over
        if self.who_changed || self.talk_changed {
            html_into(&mut self.html, &self.top, &self.side, &self.talk);
            self.html_changed = true;
        }
        PageSettled { g: self }
    }

    pub const fn settled(&self) -> Option<PageSettled<'_>> {
        Some(PageSettled { g: self })
    }
}

impl PageSettled<'_> {
    pub const fn html(&self) -> &String {
        &self.g.html
    }
    pub const fn html_changed(&self) -> bool {
        self.g.html_changed
    }
    pub const fn side(&self) -> &String {
        &self.g.side
    }
    pub const fn side_changed(&self) -> bool {
        self.g.who_changed
    }
    pub const fn side_nodes(&self) -> &VecList<Node> {
        &self.g.side_nodes
    }
    pub const fn side_nodes_changed(&self) -> bool {
        self.g.who_changed
    }
    pub const fn talk(&self) -> &String {
        &self.g.talk
    }
    pub const fn talk_changed(&self) -> bool {
        self.g.talk_changed
    }
    pub const fn top(&self) -> &String {
        &self.g.top
    }
    pub const fn top_changed(&self) -> bool {
        self.g.who_changed
    }
    pub const fn top_nodes(&self) -> &VecList<Node> {
        &self.g.top_nodes
    }
    pub const fn top_nodes_changed(&self) -> bool {
        self.g.who_changed
    }
    pub fn to_outputs(&self) -> PageOutputs {
        let g = self.g;
        PageOutputs {
            html: g.html.clone(),
            side: g.side.clone(),
            side_nodes: g.side_nodes.clone(),
            talk: g.talk.clone(),
            top: g.top.clone(),
            top_nodes: g.top_nodes.clone(),
        }
    }
}

impl Graph for Page {
    type Inputs = PageInputs;
    type Outputs = PageOutputs;
    type Settled<'a> = PageSettled<'a>;
    type InputError = core::convert::Infallible;
    type Trap = core::convert::Infallible;
    fn try_new(inputs: PageInputs) -> Result<Self, Self::InputError> {
        Ok(Page::new(inputs))
    }
    fn try_settle(&mut self) -> Result<PageSettled<'_>, Self::Trap> {
        Ok(self.settle())
    }
    fn last_settled(&self) -> Option<PageSettled<'_>> {
        self.settled()
    }
    fn needs_settle(&self) -> bool {
        self.is_stale()
    }
    fn outputs(&mut self) -> Result<PageOutputs, Self::Trap> {
        Ok(self.settle().to_outputs())
    }
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/reactive_page.rs`

/// The nodes written out as HTML, as graph-html's `render` does (with the language's
/// escaping), to check the node lists against the texts.
fn html_of(ns: &VecList<Node>) -> String {
    let mut out = String::new();
    for n in ns.iter() {
        match n {
            Node::Open(o) => {
                let _ = write!(out, "<{}", o.kind);
                for a in o.attrs.iter() {
                    let _ = write!(out, " {}=\"{}\"", a.name, Esc(&a.value));
                }
                out.push('>');
            }
            Node::Text(t) => {
                let _ = write!(out, "{}", Esc(&t.words));
            }
            Node::Close(c) => {
                let _ = write!(out, "</{}>", c.kind);
            }
        }
    }
    out
}

fn pairs(xs: &[(&str, &str)]) -> VecList<(String, String)> {
    VecList::from(xs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>())
}

fn page() -> Page {
    Page::new(PageInputs {
        users: pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
        comments: pairs(&[("u2", "Nice <b>page</b>!"), ("u1", "Thanks."), ("u9", "Who am I?")]),
        selected: "u1".into(),
    })
}

#[test]
fn the_page_shows_each_user_by_name() {
    let mut p = page();
    let s = p.settle();
    assert_eq!(s.top().as_str(), "<header>Signed in as <span class=\"user\">Ann</span></header>");
    assert_eq!(
        s.side().as_str(),
        "<aside class=\"profile\">Profile: <span class=\"user\">Ann</span></aside>"
    );
    assert_eq!(
        s.talk().as_str(),
        "<ul class=\"comments\">\
         <li><span class=\"user\">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>\
         <li><span class=\"user\">Ann</span>Thanks.</li>\
         <li><span class=\"user missing\">u9</span>Who am I?</li></ul>"
    );
    assert!(s.html().starts_with("<main><header>"));
    assert_eq!(
        s.html().as_str(),
        format!("<main>{}<div class=\"body\">{}{}</div></main>", s.top(), s.side(), s.talk())
    );
    assert_eq!(html_of(s.top_nodes()), *s.top());
    assert_eq!(html_of(s.side_nodes()), *s.side());
}

#[test]
fn settle_recomputes_only_what_reads_what_changed() {
    let mut p = page();
    p.settle();
    // a user with no comment and not selected: nothing shown changes, nothing is redone
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    assert!(!p.is_stale());
    {
        let s = p.settle();
        assert!(!s.top_changed() && !s.side_changed() && !s.talk_changed() && !s.html_changed());
    }
    // the author of a comment: the comments change, the header does not
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    {
        let s = p.settle();
        assert!(s.talk_changed() && s.html_changed());
        assert!(!s.top_changed() && !s.side_changed());
        assert!(s.talk().contains("Bob"));
    }
    // another user selected: the header and the sidebar change, the comments do not
    p.set_selected("u2");
    let s = p.settle();
    assert!(s.top_changed() && s.side_changed() && s.html_changed());
    assert!(s.top_nodes_changed() && s.side_nodes_changed());
    assert!(!s.talk_changed());
    assert!(s.top().contains("Bob"));
}

#[test]
fn an_id_given_twice_with_two_names_leaves_nobody_known() {
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Annie")]));
    let s = p.settle();
    assert!(s.top().contains("user missing"));
    // the same name twice is one entry
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Ann")]));
    assert!(p.settle().top().contains("\"user\">Ann<"));
}

#[test]
fn the_known_nodes_are_not_copied() {
    let mut p = page();
    let s = p.settle();
    let ns: Vec<&Node> = s.top_nodes().iter().collect();
    assert_eq!(ns.len(), 6);
    assert!(matches!(ns[0], Node::Open(o) if matches!(o.kind, Cow::Borrowed("header")) && o.attrs.is_static()));
    assert!(matches!(ns[2], Node::Open(o) if o.attrs.is_static()));
    assert!(matches!(ns[3], Node::Text(t) if matches!(t.words, Cow::Owned(_))));
    let out = Page::eval(PageInputs {
        users: VecList::EMPTY,
        comments: VecList::EMPTY,
        selected: "a\"b".into(),
    })
    .unwrap();
    assert_eq!(out.top, "<header>Signed in as <span class=\"user missing\">a&quot;b</span></header>");
}
