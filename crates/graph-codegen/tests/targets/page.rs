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
//!
//! The HTML types are the program's data, at the top; what belongs to `page` (its known
//! nodes, the lookup, the escaping table, the writers) is in a private module of that name,
//! re-exported (README, "Where the items go").

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use graph_std::VecList;
use std::borrow::Cow;

// ---------------------------------------------------------------- HTML as values

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Attr {
    pub name: Cow<'static, str>,
    pub value: Cow<'static, str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Open {
    pub attrs: VecList<Attr>,
    /// What the element is known by among its neighbours (its `key`, else its `id`), or "".
    pub key: Cow<'static, str>,
    pub kind: Cow<'static, str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Text {
    pub words: Cow<'static, str>,
}

/// Finished HTML, written as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Raw {
    pub html: Cow<'static, str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Close {
    pub kind: Cow<'static, str>,
}

/// `Node: Open | Text | Raw | Close`, told apart by `node`, which is not stored.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    Open(Open),
    Text(Text),
    Raw(Raw),
    Close(Close),
}

pub use page::{Page, PageInputs, PageOutputs, PageSettled};

mod page {
    use super::{Attr, Close, Node, Open, Text, VecList};
    use core::convert::Infallible;
    use std::borrow::Cow;
    use graph_std::text::CharMap;
    use std::collections::hash_map::{Entry, HashMap};
    use std::fmt::Write as _;

    const fn open(kind: &'static str, attrs: &'static [Attr]) -> Node {
        Node::Open(Open { attrs: VecList::from_static(attrs), key: Cow::Borrowed(""), kind: Cow::Borrowed(kind) })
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

    // The known nodes, built when compiling: a node list copies them, it never builds them.
    const CLASS_USER: &[Attr] = &[class("user")];
    const CLASS_MISSING: &[Attr] = &[class("user missing")];
    const CLASS_PROFILE: &[Attr] = &[class("profile")];
    const SPAN_USER: Node = open("span", CLASS_USER);
    const SPAN_MISSING: Node = open("span", CLASS_MISSING);
    const SPAN_CLOSE: Node = close("span");
    /// `header`'s and `sidebar`'s trees around the user's view: the opening node, the label,
    /// the closing node.
    const HEADER: [Node; 3] = [open("header", &[]), text("Signed in as "), close("header")];
    const SIDEBAR: [Node; 3] = [open("aside", CLASS_PROFILE), text("Profile: "), close("aside")];

    // ---------------------------------------------------------------- the component

    /// `UserProfile & { db, user_id }`: `user` is the lookup (`Missing` is `None`).
    #[derive(Clone, Copy)]
    struct Who<'a> {
        user_id: &'a str,
        user: Option<&'a str>,
    }

    impl<'a> Who<'a> {
        fn of(db: &'a HashMap<String, String>, user_id: &'a str) -> Self {
            Self { user_id, user: db.get(user_id).map(String::as_str) }
        }
        const fn shown(self) -> &'a str {
            match self.user {
                Some(name) => name,
                None => self.user_id,
            }
        }
        const fn class(self) -> &'static str {
            match self.user {
                Some(_) => "user",
                None => "user missing",
            }
        }
        /// `view`: the name in a `span`; the `span` nodes are constants, only the name is copied.
        fn view(self) -> [Node; 3] {
            let open = if self.user.is_some() { SPAN_USER } else { SPAN_MISSING };
            [open, Node::Text(Text { words: Cow::Owned(self.shown().to_owned()) }), SPAN_CLOSE]
        }
    }

    /// `esc`: the four `replace`s, in order, as one table: graph-std's `CharMap` writes the
    /// text straight into the formatter in one pass, with no `String` of its own.
    const HTML_ESCAPES: &[(char, &str)] = &[('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;"), ('"', "&quot;")];

    const fn esc(s: &str) -> CharMap<'_> {
        CharMap(s, HTML_ESCAPES)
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

    #[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
    pub struct PageInputs {
        pub users: VecList<(String, String)>,
        pub selected: String,
        pub comments: VecList<(String, String)>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct PageOutputs {
        pub html: String,
        pub side: String,
        pub side_nodes: VecList<Node>,
        pub talk: String,
        pub top: String,
        pub top_nodes: VecList<Node>,
    }

    #[derive(Clone, Debug)]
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

    #[derive(Clone, Copy)]
    pub struct PageSettled<'a> {
        g: &'a Page,
    }

    fn top(w: Who<'_>) -> String {
        format!("<header>Signed in as <span class=\"{}\">{}</span></header>", w.class(), esc(w.shown()))
    }

    fn side(w: Who<'_>) -> String {
        format!(
            "<aside class=\"profile\">Profile: <span class=\"{}\">{}</span></aside>",
            w.class(),
            esc(w.shown())
        )
    }

    /// A layer's `tree`: its known nodes around the user's `view`.
    fn tree([start, label, end]: [Node; 3], w: Who<'_>) -> VecList<Node> {
        let [a, b, c] = w.view();
        VecList::from_vec(vec![start, label, a, b, c, end])
    }

    /// `talk`, in a `String` of `capacity` bytes (a settle gives the old list's length: a new list
    /// is usually about as long, so it is written with no regrowth).
    fn talk(db: &HashMap<String, String>, comments: &VecList<(String, String)>, capacity: usize) -> String {
        let mut s = String::with_capacity(capacity);
        s.push_str("<ul class=\"comments\">");
        for (author, words) in comments.iter() {
            let w = Who::of(db, author);
            let _ = write!(
                s,
                "<li><span class=\"{}\">{}</span>{}</li>",
                w.class(),
                esc(w.shown()),
                esc(words)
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
        const KNOWN_LEN: usize = OPEN.len() + BODY.len() + CLOSE.len();
        s.clear();
        s.reserve(KNOWN_LEN + top.len() + side.len() + talk.len());
        for part in [OPEN, top, BODY, side, talk, CLOSE] {
            s.push_str(part);
        }
    }

    impl Page {
        #[must_use]
        pub fn new(inputs: PageInputs) -> Self {
            let PageInputs { users, selected, comments } = inputs;
            let db = index(users);
            let w = Who::of(&db, &selected);
            let (top, side) = (top(w), side(w));
            let (top_nodes, side_nodes) = (tree(HEADER, w), tree(SIDEBAR, w));
            let talk = talk(&db, &comments, 0);
            let mut html = String::new();
            html_into(&mut html, &top, &side, &talk);
            Self {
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
            // (the comments are not asked once they are to be written again anyway)
            if !self.talk_stale {
                self.talk_stale = self.comments.iter().any(|(author, _)| differs(author));
            }
            self.db = db;
        }

        /// Sets `selected`; the next `settle` reports what it reaches.
        pub fn set_selected(&mut self, v: impl Into<String>) {
            let v = v.into();
            if self.selected != v {
                self.selected = v;
                self.who_stale = true;
            }
        }

        /// Sets `comments`; the next `settle` reports what it reaches.
        pub fn set_comments(&mut self, v: impl Into<VecList<(String, String)>>) {
            let v = v.into();
            if self.comments != v {
                self.comments = v;
                self.talk_stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.who_stale || self.talk_stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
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
                    self.top_nodes = tree(HEADER, w);
                    self.side_nodes = tree(SIDEBAR, w);
                    self.who_changed = true;
                }
                self.who_stale = false;
            }
            if self.talk_stale {
                let talk = talk(&self.db, &self.comments, self.talk.len());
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

        /// The outputs of the last settle.
        pub const fn settled(&self) -> PageSettled<'_> {
            PageSettled { g: self }
        }
    }

    impl<'a> PageSettled<'a> {
        pub const fn html(self) -> &'a str {
            self.g.html.as_str()
        }
        /// Whether `html` changed in the last settle.
        pub const fn html_changed(self) -> bool {
            self.g.html_changed
        }
        pub const fn side(self) -> &'a str {
            self.g.side.as_str()
        }
        /// Whether `side` changed in the last settle.
        pub const fn side_changed(self) -> bool {
            self.g.who_changed
        }
        pub const fn side_nodes(self) -> &'a VecList<Node> {
            &self.g.side_nodes
        }
        /// Whether `side_nodes` changed in the last settle.
        pub const fn side_nodes_changed(self) -> bool {
            self.g.who_changed
        }
        pub const fn talk(self) -> &'a str {
            self.g.talk.as_str()
        }
        /// Whether `talk` changed in the last settle.
        pub const fn talk_changed(self) -> bool {
            self.g.talk_changed
        }
        pub const fn top(self) -> &'a str {
            self.g.top.as_str()
        }
        /// Whether `top` changed in the last settle.
        pub const fn top_changed(self) -> bool {
            self.g.who_changed
        }
        pub const fn top_nodes(self) -> &'a VecList<Node> {
            &self.g.top_nodes
        }
        /// Whether `top_nodes` changed in the last settle.
        pub const fn top_nodes_changed(self) -> bool {
            self.g.who_changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> PageOutputs {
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

    graph_runtime::impl_graph!(Page, PageInputs, PageOutputs, PageSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/reactive_page.rs`

use std::fmt::Write as _;

/// The language's `esc`, written the plain way: four `replace`s in order.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The nodes written out as HTML, as graph-html's `render` does (with the language's
/// escaping), to check the node lists against the texts.
fn html_of(ns: &VecList<Node>) -> String {
    let mut out = String::new();
    for n in ns.iter() {
        match n {
            Node::Open(o) => {
                let _ = write!(out, "<{}", o.kind);
                for a in o.attrs.iter() {
                    let _ = write!(out, " {}=\"{}\"", a.name, esc(&a.value));
                }
                out.push('>');
            }
            Node::Text(t) => {
                out.push_str(&esc(&t.words));
            }
            Node::Raw(r) => out.push_str(&r.html),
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
    assert_eq!(s.top(), "<header>Signed in as <span class=\"user\">Ann</span></header>");
    assert_eq!(
        s.side(),
        "<aside class=\"profile\">Profile: <span class=\"user\">Ann</span></aside>"
    );
    assert_eq!(
        s.talk(),
        "<ul class=\"comments\">\
         <li><span class=\"user\">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>\
         <li><span class=\"user\">Ann</span>Thanks.</li>\
         <li><span class=\"user missing\">u9</span>Who am I?</li></ul>"
    );
    assert!(s.html().starts_with("<main><header>"));
    assert_eq!(
        s.html(),
        format!("<main>{}<div class=\"body\">{}{}</div></main>", s.top(), s.side(), s.talk())
    );
    assert_eq!(html_of(s.top_nodes()), s.top());
    assert_eq!(html_of(s.side_nodes()), s.side());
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
    use graph_runtime::Graph;
    let out = Page::eval(PageInputs {
        users: VecList::EMPTY,
        comments: VecList::EMPTY,
        selected: "a\"b".into(),
    })
    .unwrap();
    assert_eq!(out.top, "<header>Signed in as <span class=\"user missing\">a&quot;b</span></header>");
}

/// The view is `Copy` and its getters take it by value, so a text borrows from the page, not
/// from the view: it outlives the view `settle` returned.
#[test]
fn an_output_outlives_the_view() {
    let mut p = page();
    let top: &str = p.settle().top();
    assert!(top.starts_with("<header>"));
}
