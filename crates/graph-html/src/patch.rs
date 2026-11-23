//! The tree of elements: writing it out, and finding what changed between two of them.
//!
//! In the language a page is a tree of elements (`html.graph`): each element a struct, what
//! is inside it its `body`. That tree is what this module compares. [`App`](crate::App)
//! keeps the tree it walked from the program's values as [`Node`]s; any other Rust type can
//! show its tree ([`AsNode`]). A program run as Rust code `graph!` generates gives an `Html`
//! as its finished text (its `html`); [`parse`] reads such a text back as the same tree, an
//! element known there by its `id`.
//!
//! # What changed
//!
//! [`diff`] compares the page as it was with the page as it is and gives the [`Op`]s that turn
//! the first into the second. Two elements are the same element when they are of the same kind
//! and known by the same thing: their `key` (in the language: the field `key`, else `id`),
//! and with no key, their position among their neighbours. So:
//!
//! - a text that changed is one [`Op::Text`], an attribute one [`Op::SetAttr`];
//! - a keyed child that changed places is one [`Op::Move`]: the element in the browser is
//!   moved, with what was typed into it, its focus and its scrolling;
//! - a child that is new is one [`Op::Insert`], one that is gone one [`Op::Remove`];
//! - what did not change gives nothing.
//!
//! A path is the positions to follow from the root element, through each element's child
//! nodes. The ops are applied in order, and each path is read against the page as the ops
//! before it left it. Texts side by side are one text node, and an empty text is none, as a
//! browser reads them.
//!
//! An element with finished HTML inside it (a text of HTML, `Html & t"…"`: a [`Look::Raw`]
//! node) is compared as the text it writes: what is inside finished HTML is not known here,
//! so when it changed, all that is inside the element is written again ([`Op::Html`]).

use std::borrow::Cow;
use std::fmt::{self, Write as _};

/// What a node of the tree is, borrowed from the type that holds it.
pub enum Look<'a, N, A> {
    /// An element: its kind (`"p"`), what it is known by among its neighbours (`""` when
    /// nothing), its attributes and what is inside it.
    El { kind: &'a str, key: &'a str, attrs: &'a [A], children: &'a [N] },
    /// Words, not yet escaped.
    Text(&'a str),
    /// Finished HTML, written as it is.
    Raw(&'a str),
}

/// A type that is a node of a tree of elements.
pub trait AsNode: Sized {
    type Attr: AsAttr;
    fn look(&self) -> Look<'_, Self, Self::Attr>;
}

/// A type that is an attribute: a name and a value, or no value for one written alone (an
/// attribute that is `true`, `disabled`).
pub trait AsAttr {
    fn name(&self) -> &str;
    fn value(&self) -> Option<&str>;
}

/// An attribute of a [`Node`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attr {
    pub name: Cow<'static, str>,
    /// `None`: written alone.
    pub value: Option<Cow<'static, str>>,
}

impl Attr {
    pub fn new(name: impl Into<Cow<'static, str>>, value: impl Into<Cow<'static, str>>) -> Attr {
        Attr { name: name.into(), value: Some(value.into()) }
    }
    /// An attribute written alone (`disabled`).
    pub fn alone(name: impl Into<Cow<'static, str>>) -> Attr {
        Attr { name: name.into(), value: None }
    }
}

/// A node of the tree, owned: what [`App`](crate::App) keeps of the page it drew, what
/// [`parse`] reads, and what a Rust program that builds a page itself writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    El { kind: Cow<'static, str>, key: Cow<'static, str>, attrs: Vec<Attr>, children: Vec<Node> },
    Text(Cow<'static, str>),
    Raw(Cow<'static, str>),
}

impl AsAttr for Attr {
    fn name(&self) -> &str {
        &self.name
    }
    fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
}

impl AsNode for Node {
    type Attr = Attr;
    fn look(&self) -> Look<'_, Node, Self::Attr> {
        match self {
            Node::El { kind, key, attrs, children } => Look::El { kind, key, attrs, children },
            Node::Text(t) => Look::Text(t),
            Node::Raw(r) => Look::Raw(r),
        }
    }
}

/// The elements with nothing inside and no closing tag (`html.graph`'s `Void`).
pub const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

fn is_void(kind: &str) -> bool {
    VOID.contains(&kind)
}

// ---------------------------------------------------------------- writing out

/// A text with `&`, `<`, `>` and `"` written as HTML writes them (the library's `esc`), in
/// one pass, straight into the formatter.
pub struct Escaped<'a>(pub &'a str);

impl fmt::Display for Escaped<'_> {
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

/// Nodes as HTML, as each element's `html` writes it: `format!("{}", Rendered(nodes))`, or
/// `write!(out, "{}", Rendered(nodes))` into a response. No text is made on the way.
pub struct Rendered<'a, N>(pub &'a [N]);

impl<N: AsNode> fmt::Display for Rendered<'_, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for n in self.0 {
            write_node(f, n)?;
        }
        Ok(())
    }
}

fn write_node<N: AsNode>(f: &mut impl fmt::Write, n: &N) -> fmt::Result {
    match n.look() {
        Look::El { kind, attrs, children, .. } => {
            write!(f, "<{kind}")?;
            for a in attrs {
                match a.value() {
                    None => write!(f, " {}", a.name())?,
                    Some(v) => write!(f, " {}=\"{}\"", a.name(), Escaped(v))?,
                }
            }
            f.write_char('>')?;
            if !is_void(kind) {
                for c in children {
                    write_node(f, c)?;
                }
                write!(f, "</{kind}>")?;
            }
            Ok(())
        }
        Look::Text(t) => write!(f, "{}", Escaped(t)),
        Look::Raw(r) => f.write_str(r),
    }
}

// ---------------------------------------------------------------- reading HTML back

/// The tree of HTML as the library writes it (tags, quoted attributes, an attribute that is
/// `true` alone, escaped texts): what a program run as generated Rust gives for an `Html`.
/// An element is known by its `id` (its `key` is not written out). A `<!doctype …>` is
/// left out.
pub fn parse(html: &str) -> Vec<Node> {
    fn unescape(s: &str) -> Cow<'static, str> {
        if s.contains('&') {
            Cow::Owned(s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&"))
        } else {
            Cow::Owned(s.to_string())
        }
    }
    type Open = (Cow<'static, str>, Cow<'static, str>, Vec<Attr>, Vec<Node>);
    let mut stack: Vec<Open> = vec![(Cow::Borrowed(""), Cow::Borrowed(""), Vec::new(), Vec::new())];
    let mut rest = html;
    let close = |stack: &mut Vec<Open>| {
        let (kind, key, attrs, children) = stack.pop().expect("an open element");
        stack.last_mut().expect("a parent").3.push(Node::El { kind, key, attrs, children });
    };
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("</") {
            let end = after.find('>').unwrap_or(after.len());
            let kind = &after[..end];
            // close up to the element of this kind (one left open is closed with it)
            if stack[1..].iter().any(|o| o.0 == kind) {
                while stack.last().is_some_and(|o| o.0 != kind) {
                    close(&mut stack);
                }
                close(&mut stack);
            }
            rest = after.get(end + 1..).unwrap_or("");
        } else if let Some(after) = rest.strip_prefix("<!") {
            let end = after.find('>').unwrap_or(after.len());
            rest = after.get(end + 1..).unwrap_or("");
        } else if let Some(after) = rest.strip_prefix('<') {
            let end = after.find('>').unwrap_or(after.len());
            let tag = &after[..end];
            let (kind, mut attr_text) = tag.split_once(' ').unwrap_or((tag, ""));
            let mut attrs = Vec::new();
            loop {
                attr_text = attr_text.trim_start();
                if attr_text.is_empty() {
                    break;
                }
                let name_end = attr_text.find([' ', '=']).unwrap_or(attr_text.len());
                let name = attr_text[..name_end].to_string();
                attr_text = &attr_text[name_end..];
                match attr_text.strip_prefix("=\"") {
                    Some(more) => {
                        let (value, more) = more.split_once('"').unwrap_or((more, ""));
                        attrs.push(Attr { name: Cow::Owned(name), value: Some(unescape(value)) });
                        attr_text = more;
                    }
                    None => attrs.push(Attr::alone(name)),
                }
            }
            let key = attrs.iter().find(|a| a.name == "id").and_then(|a| a.value.clone()).unwrap_or(Cow::Borrowed(""));
            if is_void(kind) {
                stack.last_mut().expect("a parent").3.push(Node::El { kind: Cow::Owned(kind.into()), key, attrs, children: Vec::new() });
            } else {
                stack.push((Cow::Owned(kind.into()), key, attrs, Vec::new()));
            }
            rest = after.get(end + 1..).unwrap_or("");
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            stack.last_mut().expect("a parent").3.push(Node::Text(unescape(&rest[..end])));
            rest = &rest[end..];
        }
    }
    while stack.len() > 1 {
        close(&mut stack);
    }
    stack.pop().expect("the root").3
}

// ---------------------------------------------------------------- what changed

/// One change to a page. `path` is the positions to follow from the root element through
/// child nodes, read against the page as the ops before this one left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// The text node at `path` now says `text`.
    Text { path: Vec<u32>, text: String },
    /// The element at `path` has this attribute with this value.
    SetAttr { path: Vec<u32>, name: String, value: String },
    /// The element at `path` no longer has this attribute.
    RemoveAttr { path: Vec<u32>, name: String },
    /// The child at `from` of the element at `path` is taken out and put in at `to`.
    Move { path: Vec<u32>, from: u32, to: u32 },
    /// `html` (one node) is put in as child `at` of the element at `path`.
    Insert { path: Vec<u32>, at: u32, html: String },
    /// Child `at` of the element at `path` is taken out.
    Remove { path: Vec<u32>, at: u32 },
    /// The node at `path` is replaced by `html` (one node).
    Replace { path: Vec<u32>, html: String },
    /// All that is inside the element at `path` is replaced by `html`.
    Html { path: Vec<u32>, html: String },
}

/// One thing inside an element: an element, a run of texts, or finished HTML.
enum Child<'a, N> {
    El(&'a N),
    Text(Cow<'a, str>),
    Raw(&'a str),
    /// Put in by an [`Op::Insert`] already: never looked at again.
    Placed,
}

/// The things inside, as a browser reads them: texts side by side are one, an empty one is
/// none.
fn children<N: AsNode>(nodes: &[N]) -> Vec<Child<'_, N>> {
    let mut out: Vec<Child<'_, N>> = Vec::new();
    for n in nodes {
        match n.look() {
            Look::El { .. } => out.push(Child::El(n)),
            Look::Text("") => {}
            Look::Text(t) => match out.last_mut() {
                Some(Child::Text(before)) => before.to_mut().push_str(t),
                _ => out.push(Child::Text(Cow::Borrowed(t))),
            },
            Look::Raw(r) => out.push(Child::Raw(r)),
        }
    }
    out
}

fn kind_key<N: AsNode>(el: &N) -> (&str, &str) {
    match el.look() {
        Look::El { kind, key, .. } => (kind, key),
        _ => ("", ""),
    }
}

fn child_html<N: AsNode>(c: &Child<'_, N>) -> String {
    match c {
        Child::El(n) => Rendered(std::slice::from_ref(*n)).to_string(),
        Child::Text(t) => Escaped(t).to_string(),
        Child::Raw(r) => (*r).to_string(),
        Child::Placed => String::new(),
    }
}

/// What turns the page `old` into the page `new`: each is one element (what is in a list of
/// roots past the first is not looked at); when the two are not the same element, the one op
/// is to replace it.
///
/// Call it for the outputs whose `…_changed()` is true: the struct already knows which parts
/// of the page nothing reached, and those are not looked at.
pub fn diff<N: AsNode, M: AsNode>(old: &[N], new: &[M]) -> Vec<Op> {
    let mut ops = Vec::new();
    let (o, n) = (children(old), children(new));
    match (&o[..], &n[..]) {
        ([Child::El(a)], [Child::El(b)]) if kind_key(*a) == kind_key(*b) => element(*a, *b, &mut Vec::new(), &mut ops),
        _ => ops.push(Op::Replace { path: Vec::new(), html: Rendered(new).to_string() }),
    }
    ops
}

/// The ops for one element that is in both pages: its attributes, then what is inside it.
fn element<N: AsNode, M: AsNode>(old: &N, new: &M, path: &mut Vec<u32>, ops: &mut Vec<Op>) {
    let (Look::El { attrs: before, children: old_in, .. }, Look::El { attrs: after, children: new_in, .. }) = (old.look(), new.look()) else {
        return;
    };
    for a in after {
        if !before.iter().any(|b| b.name() == a.name() && b.value() == a.value()) {
            ops.push(Op::SetAttr { path: path.clone(), name: a.name().into(), value: a.value().unwrap_or("").into() });
        }
    }
    for b in before {
        if !after.iter().any(|a| a.name() == b.name()) {
            ops.push(Op::RemoveAttr { path: path.clone(), name: b.name().into() });
        }
    }
    let (mut cur, want) = (children(old_in), children(new_in));
    // finished HTML on either side: what is inside is compared as the text it writes
    if cur.iter().any(|c| matches!(c, Child::Raw(_))) || want.iter().any(|c| matches!(c, Child::Raw(_))) {
        let (was, is) = (Rendered(old_in).to_string(), Rendered(new_in).to_string());
        if was != is {
            ops.push(Op::Html { path: path.clone(), html: is });
        }
        return;
    }
    for (i, w) in want.iter().enumerate() {
        let at = i as u32;
        // a keyed child here that is not wanted any more is taken out first, so that the
        // ones after it are found at their places
        while let Some(Child::El(a)) = cur.get(i) {
            let (kind, key) = kind_key(*a);
            if key.is_empty() || want[i..].iter().any(|w| matches!(w, Child::El(b) if kind_key(*b) == (kind, key))) {
                break;
            }
            ops.push(Op::Remove { path: path.clone(), at });
            cur.remove(i);
        }
        match w {
            Child::El(b) => {
                let (kind, key) = kind_key(*b);
                // the element that is the same one: by its key anywhere after here, or with
                // no key the one at this position
                let found = if key.is_empty() {
                    matches!(cur.get(i), Some(Child::El(a)) if kind_key(*a) == (kind, "")).then_some(i)
                } else {
                    (i..cur.len()).find(|&j| matches!(&cur[j], Child::El(a) if kind_key(*a) == (kind, key)))
                };
                match found {
                    Some(j) => {
                        if j != i {
                            ops.push(Op::Move { path: path.clone(), from: j as u32, to: at });
                            let moved = cur.remove(j);
                            cur.insert(i, moved);
                        }
                        let Child::El(a) = &cur[i] else { unreachable!() };
                        path.push(at);
                        element(*a, *b, path, ops);
                        path.pop();
                    }
                    None => place(&mut cur, &want, i, path, ops),
                }
            }
            Child::Text(t) => match cur.get(i) {
                Some(Child::Text(was)) => {
                    if was != t {
                        let mut p = path.clone();
                        p.push(at);
                        ops.push(Op::Text { path: p, text: t.to_string() });
                    }
                }
                _ => place(&mut cur, &want, i, path, ops),
            },
            Child::Raw(_) | Child::Placed => {}
        }
    }
    for j in (want.len()..cur.len()).rev() {
        ops.push(Op::Remove { path: path.clone(), at: j as u32 });
    }
}

/// `want[i]` is not in the page: put it in. Where the page has at least as many children as
/// are wanted, the child at this position is one too many (unless its key is wanted later),
/// and is replaced; otherwise the new one is put in before it.
fn place<N: AsNode, M: AsNode>(cur: &mut Vec<Child<'_, N>>, want: &[Child<'_, M>], i: usize, path: &[u32], ops: &mut Vec<Op>) {
    let html = child_html(&want[i]);
    let wanted_later = |c: &Child<'_, N>| match c {
        Child::El(a) => {
            let (kind, key) = kind_key(*a);
            !key.is_empty() && want[i + 1..].iter().any(|w| matches!(w, Child::El(b) if kind_key(*b) == (kind, key)))
        }
        _ => false,
    };
    if i < cur.len() && cur.len() >= want.len() && !wanted_later(&cur[i]) {
        let mut p = path.to_vec();
        p.push(i as u32);
        ops.push(Op::Replace { path: p, html });
        cur[i] = Child::Placed;
    } else {
        ops.push(Op::Insert { path: path.to_vec(), at: i as u32, html });
        cur.insert(i, Child::Placed);
    }
}

// ---------------------------------------------------------------- ops as JSON

/// A text as a JSON text.
pub struct Json<'a>(pub &'a str);

impl fmt::Display for Json<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for c in self.0.chars() {
            match c {
                '"' => f.write_str("\\\"")?,
                '\\' => f.write_str("\\\\")?,
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                // `<` so that the JSON can stand inside a `<script>`
                c if (c as u32) < 0x20 || c == '<' => write!(f, "\\u{:04x}", c as u32)?,
                c => f.write_char(c)?,
            }
        }
        f.write_char('"')
    }
}

fn path_json(f: &mut fmt::Formatter<'_>, path: &[u32]) -> fmt::Result {
    f.write_str("\"path\":[")?;
    for (i, p) in path.iter().enumerate() {
        if i > 0 {
            f.write_char(',')?;
        }
        write!(f, "{p}")?;
    }
    f.write_char(']')
}

impl fmt::Display for Op {
    /// The op as JSON, as `graph-patch.js` reads it: `{"op":"text","path":[0,1],"text":"Bob"}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let start = |f: &mut fmt::Formatter<'_>, op: &str, path: &[u32]| {
            write!(f, "{{\"op\":\"{op}\",")?;
            path_json(f, path)
        };
        match self {
            Op::Text { path, text } => {
                start(f, "text", path)?;
                write!(f, ",\"text\":{}}}", Json(text))
            }
            Op::SetAttr { path, name, value } => {
                start(f, "set_attr", path)?;
                write!(f, ",\"name\":{},\"value\":{}}}", Json(name), Json(value))
            }
            Op::RemoveAttr { path, name } => {
                start(f, "remove_attr", path)?;
                write!(f, ",\"name\":{}}}", Json(name))
            }
            Op::Move { path, from, to } => {
                start(f, "move", path)?;
                write!(f, ",\"from\":{from},\"to\":{to}}}")
            }
            Op::Insert { path, at, html } => {
                start(f, "insert", path)?;
                write!(f, ",\"at\":{at},\"html\":{}}}", Json(html))
            }
            Op::Remove { path, at } => {
                start(f, "remove", path)?;
                write!(f, ",\"at\":{at}}}")
            }
            Op::Replace { path, html } => {
                start(f, "replace", path)?;
                write!(f, ",\"html\":{}}}", Json(html))
            }
            Op::Html { path, html } => {
                start(f, "html", path)?;
                write!(f, ",\"html\":{}}}", Json(html))
            }
        }
    }
}

/// Ops as one JSON list: `format!("{}", OpsJson(&ops))`.
pub struct OpsJson<'a>(pub &'a [Op]);

impl fmt::Display for OpsJson<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('[')?;
        for (i, op) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_char(',')?;
            }
            op.fmt(f)?;
        }
        f.write_char(']')
    }
}

/// What a browser is sent for one part of the page: the element `target` names (a CSS
/// selector, usually `#id`), and how it changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub target: String,
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// What changed, exactly: `graph-patch.js` does each op.
    Ops(Vec<Op>),
    /// Only the new HTML is known: `graph-patch.js` morphs the element into it (idiomorph),
    /// keeping the elements whose `id`s are in both.
    Html(String),
}

impl Message {
    /// The ops that turn the element `old` into `new` (see [`diff`]).
    pub fn ops<N: AsNode, M: AsNode>(target: impl Into<String>, old: &[N], new: &[M]) -> Message {
        Message { target: target.into(), change: Change::Ops(diff(old, new)) }
    }
    /// The element as it is now, as HTML.
    pub fn html(target: impl Into<String>, html: impl Into<String>) -> Message {
        Message { target: target.into(), change: Change::Html(html.into()) }
    }
}

impl fmt::Display for Message {
    /// As JSON: `{"target":"#summary","ops":[…]}` or `{"target":"#items","html":"…"}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{\"target\":{},", Json(&self.target))?;
        match &self.change {
            Change::Ops(ops) => write!(f, "\"ops\":{}}}", OpsJson(ops)),
            Change::Html(html) => write!(f, "\"html\":{}}}", Json(html)),
        }
    }
}

/// Messages as one JSON list, as `graph-patch.js` reads a `graph-patch` event.
pub struct MessagesJson<'a>(pub &'a [Message]);

impl fmt::Display for MessagesJson<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('[')?;
        for (i, m) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_char(',')?;
            }
            m.fmt(f)?;
        }
        f.write_char(']')
    }
}

// ---------------------------------------------------------------- a page to try ops on

/// A page as a tree, as a browser holds it: what [`Op`]s are applied to here, so that a test
/// can check that the ops of [`diff`] turn one page into the other. It does what
/// `graph-patch.js` does to the page in a browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dom {
    El { kind: String, attrs: Vec<(String, String)>, children: Vec<Dom> },
    Text(String),
}

impl Dom {
    /// The tree of one element.
    pub fn of<N: AsNode>(nodes: &[N]) -> Dom {
        let mut all = Dom::parse(&Rendered(nodes).to_string());
        assert_eq!(all.len(), 1, "one element");
        all.remove(0)
    }

    /// The trees of HTML as this crate writes it ([`parse`]).
    pub fn parse(html: &str) -> Vec<Dom> {
        fn dom(n: Node) -> Dom {
            match n {
                Node::El { kind, attrs, children, .. } => Dom::El {
                    kind: kind.into_owned(),
                    attrs: attrs.into_iter().map(|a| (a.name.into_owned(), a.value.map(Cow::into_owned).unwrap_or_default())).collect(),
                    children: children.into_iter().map(dom).collect(),
                },
                Node::Text(t) | Node::Raw(t) => Dom::Text(t.into_owned()),
            }
        }
        parse(html).into_iter().map(dom).collect()
    }

    fn at(&mut self, path: &[u32]) -> &mut Dom {
        match path.split_first() {
            None => self,
            Some((&i, rest)) => match self {
                Dom::El { children, .. } => children[i as usize].at(rest),
                Dom::Text(_) => panic!("a path through a text"),
            },
        }
    }

    fn children(&mut self) -> &mut Vec<Dom> {
        match self {
            Dom::El { children, .. } => children,
            Dom::Text(_) => panic!("a text has nothing inside"),
        }
    }

    fn one(html: &str) -> Dom {
        let mut all = Dom::parse(html);
        assert_eq!(all.len(), 1, "one node: {html}");
        all.remove(0)
    }

    /// Does what the ops say, in order.
    pub fn apply(&mut self, ops: &[Op]) {
        for op in ops {
            match op {
                Op::Text { path, text } => *self.at(path) = Dom::Text(text.clone()),
                Op::SetAttr { path, name, value } => {
                    let Dom::El { attrs, .. } = self.at(path) else { panic!("an attribute of a text") };
                    match attrs.iter_mut().find(|a| a.0 == *name) {
                        Some(a) => a.1.clone_from(value),
                        None => attrs.push((name.clone(), value.clone())),
                    }
                }
                Op::RemoveAttr { path, name } => {
                    let Dom::El { attrs, .. } = self.at(path) else { panic!("an attribute of a text") };
                    attrs.retain(|a| a.0 != *name);
                }
                Op::Move { path, from, to } => {
                    let children = self.at(path).children();
                    let moved = children.remove(*from as usize);
                    children.insert(*to as usize, moved);
                }
                Op::Insert { path, at, html } => self.at(path).children().insert(*at as usize, Dom::one(html)),
                Op::Remove { path, at } => {
                    self.at(path).children().remove(*at as usize);
                }
                Op::Replace { path, html } => *self.at(path) = Dom::one(html),
                Op::Html { path, html } => *self.at(path).children() = Dom::parse(html),
            }
        }
    }

    /// The same tree whatever order its attributes were set in.
    pub fn sorted(mut self) -> Dom {
        if let Dom::El { attrs, children, .. } = &mut self {
            attrs.sort();
            *children = std::mem::take(children).into_iter().map(Dom::sorted).collect();
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree written for a test, flattened to nodes.
    enum T {
        El(&'static str, &'static str, Vec<(&'static str, String)>, Vec<T>),
        Text(String),
        Raw(&'static str),
    }

    fn el(kind: &'static str, children: Vec<T>) -> T {
        T::El(kind, "", Vec::new(), children)
    }
    fn keyed(kind: &'static str, key: &'static str, children: Vec<T>) -> T {
        T::El(kind, key, Vec::new(), children)
    }
    fn with(kind: &'static str, attrs: &[(&'static str, &str)], children: Vec<T>) -> T {
        T::El(kind, "", attrs.iter().map(|(n, v)| (*n, v.to_string())).collect(), children)
    }
    fn text(t: &str) -> T {
        T::Text(t.to_string())
    }

    fn node(t: &T) -> Node {
        match t {
            T::El(kind, key, attrs, children) => Node::El {
                kind: Cow::Borrowed(kind),
                key: Cow::Borrowed(key),
                attrs: attrs.iter().map(|(n, v)| if v.is_empty() { Attr::alone(*n) } else { Attr::new(*n, v.clone()) }).collect(),
                children: if is_void(kind) { Vec::new() } else { children.iter().map(node).collect() },
            },
            T::Text(t) => Node::Text(Cow::Owned(t.clone())),
            T::Raw(r) => Node::Raw(Cow::Borrowed(r)),
        }
    }

    fn nodes(t: &T) -> Vec<Node> {
        vec![node(t)]
    }

    /// The ops from `old` to `new`, checked: done to `old`'s page, they give `new`'s.
    fn ops(old: &T, new: &T) -> Vec<Op> {
        let (a, b) = (nodes(old), nodes(new));
        let ops = diff(&a, &b);
        let mut page = Dom::of(&a);
        page.apply(&ops);
        assert_eq!(page.sorted(), Dom::of(&b).sorted(), "{ops:?}");
        ops
    }

    fn list(keys: &[&'static str]) -> T {
        el("ul", keys.iter().map(|k| keyed("li", k, vec![text(k)])).collect())
    }

    #[test]
    fn writes_html_straight_into_a_formatter() {
        let page = with("p", &[("class", "a\"b"), ("id", "x")], vec![text("1 < 2 & 3"), el("br", vec![]), T::Raw("<b>raw</b>")]);
        assert_eq!(
            Rendered(&nodes(&page)).to_string(),
            "<p class=\"a&quot;b\" id=\"x\">1 &lt; 2 &amp; 3<br><b>raw</b></p>"
        );
    }

    #[test]
    fn html_reads_back_as_the_same_tree() {
        let page = el("main", vec![with("p", &[("class", "a\"b"), ("id", "x")], vec![text("1 < 2 & 3"), el("br", vec![])]), with("input", &[("disabled", "")], vec![])]);
        let html = Rendered(&nodes(&page)).to_string();
        assert_eq!(html, "<main><p class=\"a&quot;b\" id=\"x\">1 &lt; 2 &amp; 3<br></p><input disabled></main>");
        let back = parse(&html);
        assert_eq!(Rendered(&back).to_string(), html);
        // an element is known there by its `id`
        let Node::El { children, .. } = &back[0] else { panic!() };
        assert!(matches!(&children[0], Node::El { key, .. } if key == "x"));
        assert_eq!(Rendered(&parse("<!doctype html><p>a</p>")).to_string(), "<p>a</p>");
    }

    #[test]
    fn nothing_changed_is_no_ops() {
        let page = el("main", vec![el("h1", vec![text("Hi")]), list(&["a", "b", "c"])]);
        assert_eq!(ops(&page, &page), []);
    }

    #[test]
    fn one_text_changed_is_one_op() {
        let page = |name: &str| el("main", vec![el("header", vec![text("Signed in as "), with("span", &[("class", "user")], vec![text(name)])]), list(&["a", "b"])]);
        assert_eq!(ops(&page("Ann"), &page("Bob")), [Op::Text { path: vec![0, 1, 0], text: "Bob".into() }]);
    }

    #[test]
    fn an_attribute_changed_set_or_gone() {
        let page = |attrs: &[(&'static str, &str)]| el("div", vec![with("input", attrs, vec![])]);
        assert_eq!(
            ops(&page(&[("class", "user"), ("disabled", "")]), &page(&[("class", "user missing")])),
            [
                Op::SetAttr { path: vec![0], name: "class".into(), value: "user missing".into() },
                Op::RemoveAttr { path: vec![0], name: "disabled".into() },
            ]
        );
    }

    #[test]
    fn keyed_children_that_change_places_are_moved() {
        // the last one comes first: one move, and nothing is written again
        assert_eq!(ops(&list(&["a", "b", "c"]), &list(&["c", "a", "b"])), [Op::Move { path: vec![], from: 2, to: 0 }]);
        // any other order: moves only
        let moved = ops(&list(&["a", "b", "c", "d"]), &list(&["d", "c", "b", "a"]));
        assert!(!moved.is_empty() && moved.iter().all(|op| matches!(op, Op::Move { .. })), "{moved:?}");
    }

    #[test]
    fn a_keyed_child_keeps_what_is_inside_it_when_it_moves() {
        let item = |k: &'static str, words: &str| keyed("li", k, vec![text(words)]);
        let old = el("ul", vec![item("a", "one"), item("b", "two")]);
        let new = el("ul", vec![item("b", "two!"), item("a", "one")]);
        assert_eq!(
            ops(&old, &new),
            [Op::Move { path: vec![], from: 1, to: 0 }, Op::Text { path: vec![0, 0], text: "two!".into() }]
        );
    }

    #[test]
    fn a_new_child_is_put_in_and_one_that_is_gone_taken_out() {
        assert_eq!(
            ops(&list(&["a", "c"]), &list(&["a", "b", "c"])),
            [Op::Insert { path: vec![], at: 1, html: "<li>b</li>".into() }]
        );
        assert_eq!(ops(&list(&["a", "b", "c"]), &list(&["a", "c"])), [Op::Remove { path: vec![], at: 1 }]);
        // with no keys the children are known by their places: the texts move up, the last goes
        let plain = |ws: &[&str]| el("ul", ws.iter().map(|w| el("li", vec![text(w)])).collect());
        assert_eq!(
            ops(&plain(&["a", "b", "c"]), &plain(&["a", "c"])),
            [Op::Text { path: vec![1, 0], text: "c".into() }, Op::Remove { path: vec![], at: 2 }]
        );
    }

    #[test]
    fn another_kind_of_element_replaces_the_one_at_its_place() {
        let old = el("div", vec![el("p", vec![text("x")]), el("b", vec![text("y")])]);
        let new = el("div", vec![el("h1", vec![text("x")]), el("b", vec![text("y")])]);
        assert_eq!(ops(&old, &new), [Op::Replace { path: vec![0], html: "<h1>x</h1>".into() }]);
        // one more than before, of another kind, at the front: put in, the rest left alone
        let longer = el("div", vec![el("h1", vec![text("t")]), el("p", vec![text("x")]), el("b", vec![text("y")])]);
        assert_eq!(ops(&old, &longer), [Op::Insert { path: vec![], at: 0, html: "<h1>t</h1>".into() }]);
    }

    #[test]
    fn finished_html_is_compared_as_its_text() {
        let page = |raw: &'static str| el("ul", vec![T::Raw(raw)]);
        assert_eq!(ops(&page("<li>a</li>"), &page("<li>a</li>")), []);
        assert_eq!(
            ops(&page("<li>a</li>"), &page("<li>a</li><li>b</li>")),
            [Op::Html { path: vec![], html: "<li>a</li><li>b</li>".into() }]
        );
    }

    #[test]
    fn another_root_is_one_replace() {
        assert_eq!(
            ops(&el("p", vec![text("x")]), &el("div", vec![text("x")])),
            [Op::Replace { path: vec![], html: "<div>x</div>".into() }]
        );
    }

    #[test]
    fn texts_side_by_side_are_one_text_and_an_empty_one_is_none() {
        let old = el("p", vec![text("Hello "), text("Ann"), text(""), el("br", vec![])]);
        let new = el("p", vec![text("Hello "), text("Bob"), el("br", vec![])]);
        assert_eq!(ops(&old, &new), [Op::Text { path: vec![0], text: "Hello Bob".into() }]);
    }

    #[test]
    fn ops_are_json() {
        let ops = [
            Op::Text { path: vec![0, 1], text: "a \"b\" <c>\n".into() },
            Op::Move { path: vec![], from: 2, to: 0 },
            Op::SetAttr { path: vec![3], name: "class".into(), value: "x".into() },
        ];
        assert_eq!(
            OpsJson(&ops).to_string(),
            "[{\"op\":\"text\",\"path\":[0,1],\"text\":\"a \\\"b\\\" \\u003cc>\\n\"},\
             {\"op\":\"move\",\"path\":[],\"from\":2,\"to\":0},\
             {\"op\":\"set_attr\",\"path\":[3],\"name\":\"class\",\"value\":\"x\"}]"
        );
    }

    #[test]
    fn messages_are_json() {
        let before = nodes(&el("p", vec![text("a")]));
        let after = nodes(&el("p", vec![text("b")]));
        let ms = [Message::ops("#one", &before, &after), Message::html("#two", "<ul id=\"two\"></ul>")];
        assert_eq!(
            MessagesJson(&ms).to_string(),
            "[{\"target\":\"#one\",\"ops\":[{\"op\":\"text\",\"path\":[0],\"text\":\"b\"}]},\
             {\"target\":\"#two\",\"html\":\"\\u003cul id=\\\"two\\\">\\u003c/ul>\"}]"
        );
    }

    /// Many pairs of pages made from a seed: the ops of each pair, done to the first page,
    /// give the second (`ops` checks it).
    #[test]
    fn the_ops_of_any_two_pages_turn_one_into_the_other() {
        struct Rng(u64);
        impl Rng {
            fn next(&mut self, n: u64) -> u64 {
                self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (self.0 >> 33) % n
            }
        }
        const KINDS: [&str; 4] = ["div", "p", "li", "br"];
        const KEYS: [&str; 6] = ["", "", "k1", "k2", "k3", "k4"];
        const WORDS: [&str; 5] = ["", "a", "b & c", "<d>", "e \"f\""];
        fn tree(rng: &mut Rng, depth: u32) -> T {
            let kind = KINDS[rng.next(4) as usize];
            let mut attrs = Vec::new();
            for name in ["class", "title"] {
                if rng.next(2) == 0 {
                    attrs.push((name, WORDS[rng.next(5) as usize].to_string()));
                }
            }
            let mut children = Vec::new();
            let mut used = Vec::new();
            for _ in 0..rng.next(5) {
                if depth == 0 || rng.next(3) == 0 {
                    children.push(text(WORDS[rng.next(5) as usize]));
                } else {
                    let mut child = tree(rng, depth - 1);
                    // a key names one child among its neighbours
                    if let T::El(_, key, ..) = &mut child {
                        let k = KEYS[rng.next(6) as usize];
                        if !used.contains(&k) {
                            *key = k;
                            if !k.is_empty() {
                                used.push(k);
                            }
                        }
                    }
                    children.push(child);
                }
            }
            T::El(kind, "", attrs, children)
        }
        let mut rng = Rng(7);
        for _ in 0..2000 {
            let (mut a, mut b) = (tree(&mut rng, 3), tree(&mut rng, 3));
            // the same root, so that what is inside is compared
            for t in [&mut a, &mut b] {
                if let T::El(kind, ..) = t {
                    *kind = "div";
                }
            }
            ops(&a, &b);
        }
    }
}
