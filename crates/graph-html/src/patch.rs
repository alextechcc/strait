//! The tree of elements: writing it out, and finding what changed between two of them.
//!
//! In the language a page is a tree of elements (`html.graph`): each element a struct, what
//! is inside it its `body`. That tree is what this module compares.
//! [`commands::nodes`](crate::commands::nodes) reads it from the program's values as
//! [`Node`]s; any other Rust type can
//! show its tree ([`AsNode`]). A program run as Rust code `graph!` generates gives an `Html`
//! as its finished text (its `html`); [`parse`] reads such a text back as the same tree, an
//! element known there by its `id` (or by the key it was sent with, `data-key`).
//!
//! # What changed
//!
//! [`diff`] compares the page as it was with the page as it is and gives the [`Command`]s
//! that turn the first into the second: `html.graph`'s `Diff`, written again in Rust (a test,
//! `tests/commands.rs`, checks that the two give the same commands). Two elements are the
//! same element when they are of the same kind and known by the same thing: their `key` (in
//! the language: the field `key`, else `id`), and with no key, their place among their
//! neighbours. So:
//!
//! - a text that changed is one [`Command::TextChange`], an attribute one
//!   [`Command::AttributeChange`];
//! - a keyed child that changed places is one [`Command::Move`]: the element in the browser
//!   is moved, with what was typed into it, its focus and its scrolling;
//! - a child that is new is one [`Command::Insertion`], one that is gone one
//!   [`Command::Removal`];
//! - what did not change gives nothing.
//!
//! A command's `at` is a path from the place the page is shown in, each [`Step`] naming a
//! node among its neighbours: an element by its key, any node by its place. The commands are
//! carried out in order, each read against the page as those before it left it. Texts side
//! by side are one text node, and an empty text is none, as a browser reads them. What is
//! sent to a browser is written with its keys ([`ForBrowser`]), so that a path finds them.
//!
//! An element with finished HTML inside it (a text of HTML, `Html: t"…"`: a [`Look::Raw`]
//! node) is compared as the text it writes: what is inside finished HTML is not known here,
//! so when it changed, the element is put in again.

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

/// A node of the tree, owned: what [`commands::nodes`](crate::commands::nodes) reads, what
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

/// Nodes as HTML for a browser that is sent [`Command`]s: as [`Rendered`], and an element
/// known by a key that is not its `id` (nor its address, `data-at`) is written with it,
/// `data-key="…"`, so that a command's path can find it ([`parse`] reads it back as the
/// element's key).
pub struct ForBrowser<'a, N>(pub &'a [N]);

impl<N: AsNode> fmt::Display for ForBrowser<'_, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for n in self.0 {
            write_keyed(f, n, true)?;
        }
        Ok(())
    }
}

fn write_node<N: AsNode>(f: &mut impl fmt::Write, n: &N) -> fmt::Result {
    write_keyed(f, n, false)
}

fn write_keyed<N: AsNode>(f: &mut impl fmt::Write, n: &N, keyed: bool) -> fmt::Result {
    match n.look() {
        Look::El { kind, key, attrs, children } => {
            write!(f, "<{kind}")?;
            // (an element written with its id or its address, `data-at`, is known by it already)
            if keyed && !key.is_empty() && !attrs.iter().any(|a| (a.name() == "id" || a.name() == "data-at") && a.value() == Some(key)) {
                write!(f, " data-key=\"{}\"", Escaped(key))?;
            }
            for a in attrs {
                match a.value() {
                    None => write!(f, " {}", a.name())?,
                    Some(v) => write!(f, " {}=\"{}\"", a.name(), Escaped(v))?,
                }
            }
            f.write_char('>')?;
            if !is_void(kind) {
                for c in children {
                    write_keyed(f, c, keyed)?;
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
            // the key a browser was sent (`data-key`, [`ForBrowser`]), else its address
            // (`data-at`: an element that hears), else the `id`
            let key = match attrs.iter().position(|a| a.name == "data-key") {
                Some(i) => attrs.remove(i).value.unwrap_or(Cow::Borrowed("")),
                None => attrs.iter().find(|a| a.name == "data-at").or_else(|| attrs.iter().find(|a| a.name == "id")).and_then(|a| a.value.clone()).unwrap_or(Cow::Borrowed("")),
            };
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

/// One step of a [`Command`]'s path: the node it names among its neighbours.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// The element known by this key (its `key`, else its `id`).
    Key(String),
    /// The node at this place (0 the first), counting only nodes that have not left.
    Place(u32),
}

/// What a [`Command::AttributeChange`] sets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// `name="text"`.
    Text(String),
    /// Written alone (`disabled`): the attribute is `true`.
    On,
    /// Not there: the attribute is `false`.
    Off,
}

/// One command to a page in a browser: `html.graph`'s commands (`Insertion`, `Removal`, …), as
/// the host sends them. `at` is the path from the place the page is shown in down to one
/// node, read against the page as the commands before it left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// `html` (one node, written with its keys, [`ForBrowser`]) is put in: `at` is the path
    /// of the element it goes in, then the place it takes there.
    Insertion { at: Vec<Step>, html: String },
    /// The node at `at` is taken out.
    Removal { at: Vec<Step> },
    /// The element at `at` is taken out and put back at `place` among its neighbours.
    Move { at: Vec<Step>, place: u32 },
    /// The text at `at` now says `text`.
    TextChange { at: Vec<Step>, text: String },
    /// The element at `at` has the attribute `name` with this value.
    AttributeChange { at: Vec<Step>, name: String, value: Value },
    /// The element fades out over `ms` milliseconds, then is taken out; it has left now.
    FadeOut { at: Vec<Step>, ms: u64 },
    /// The element is given the class `name`.
    ClassAddition { at: Vec<Step>, name: String },
    /// The element is taken out after `ms` milliseconds; it has left now.
    DelayedRemoval { at: Vec<Step>, ms: u64 },
}

/// One thing inside an element: an element, a run of texts, or finished HTML.
enum Child<'a, N> {
    El(&'a N),
    Text(Cow<'a, str>),
    Raw(&'a str),
}

/// The things inside, as a browser reads them: texts side by side are one, an empty one is
/// none (`html.graph`'s `nodes_of`).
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

/// The node as the browser is sent it: an element with its keys ([`ForBrowser`]).
fn child_html<N: AsNode>(c: &Child<'_, N>) -> String {
    match c {
        Child::El(n) => ForBrowser(std::slice::from_ref(*n)).to_string(),
        Child::Text(t) => Escaped(t).to_string(),
        Child::Raw(r) => (*r).to_string(),
    }
}

/// The HTML a node writes, as its `html` does (`html.graph`'s `same_html`, `html_among`).
fn written<N: AsNode>(c: &Child<'_, N>) -> String {
    match c {
        Child::El(n) => Rendered(std::slice::from_ref(*n)).to_string(),
        Child::Text(t) => Escaped(t).to_string(),
        Child::Raw(r) => (*r).to_string(),
    }
}

/// `html.graph`'s `step_to`: an element by what it is known by, else the node by its place.
fn step_to<N: AsNode>(c: &Child<'_, N>, place: u32) -> Step {
    match c {
        Child::El(n) if !kind_key(*n).1.is_empty() => Step::Key(kind_key(*n).1.to_string()),
        _ => Step::Place(place),
    }
}

/// `html.graph`'s `same_element`.
fn same_element<N: AsNode, M: AsNode>(a: &Child<'_, N>, b: &M) -> bool {
    matches!(a, Child::El(n) if kind_key(*n) == kind_key(b))
}

fn with(at: &[Step], step: Step) -> Vec<Step> {
    let mut p = at.to_vec();
    p.push(step);
    p
}

/// What turns the page `old` into the page `new`: `html.graph`'s `Diff`, step for step (a
/// test checks that the two give the same commands). Each is the nodes shown in one place:
/// a page is one element, and `[]` is no page, so the commands from `[]` are one `Insertion`
/// of the whole page. An element's `on_removed` is not read here: an element that leaves
/// is taken out (`Removal`).
///
/// Call it with the part a reader kept and the part read again: a part nothing changed is
/// the same value, and need not be asked.
pub fn diff<N: AsNode, M: AsNode>(old: &[N], new: &[M]) -> Vec<Command> {
    let mut out = Vec::new();
    children_changes(&[], children(old), &children(new), 0, &mut out);
    out
}

/// `html.graph`'s `children_changes`: each element known by a key that nothing wanted is,
/// is taken out first; then its `walk_children`, with `next_child` and `put_in`, a walk from
/// the front.
fn children_changes<N: AsNode, M: AsNode>(at: &[Step], cur: Vec<Child<'_, N>>, want: &[Child<'_, M>], mut place: u32, out: &mut Vec<Command>) {
    let wanted_nowhere = |c: &Child<'_, N>| match c {
        Child::El(here) => {
            let (kind, key) = kind_key(*here);
            !key.is_empty() && !want.iter().any(|w| matches!(w, Child::El(b) if kind_key(*b) == (kind, key)))
        }
        _ => false,
    };
    let (gone, mut cur): (Vec<_>, Vec<_>) = cur.into_iter().partition(|c| wanted_nowhere(c));
    for g in &gone {
        out.push(Command::Removal { at: with(at, step_to(g, 0)) });
    }
    let mut w = 0;
    while w < want.len() {
        let later = want.len() - w - 1;
        // between nodes known by no key that write other HTML (`next_child`, `unmatched`): a
        // member added before the one here, or the one here gone
        if step_to(&want[w], place) == Step::Place(place) && !cur.is_empty() && step_to(&cur[0], place) == Step::Place(place) && written(&cur[0]) != written(&want[w]) {
            let there: Vec<String> = cur.iter().map(written).collect();
            let wants: Vec<String> = want[w..].iter().map(written).collect();
            let put_before = wants.len() > there.len() && wants[wants.len() - there.len()..] == there[..];
            let take_out = there.len() > wants.len() && there[there.len() - wants.len()..] == wants[..];
            let here_later = wants[1..].contains(&there[0]);
            let wanted_after = there[1..].contains(&wants[0]);
            // the node after the one here writes what is wanted after it: the one here changed
            let next_alike = there.len() > 1 && wants.len() > 1 && there[1] == wants[1];
            let (put, take) = (
                put_before || (!take_out && here_later && !wanted_after && !next_alike),
                !put_before && (take_out || (!here_later && wanted_after && !next_alike)),
            );
            if put {
                out.push(Command::Insertion { at: with(at, Step::Place(place)), html: child_html(&want[w]) });
                place += 1;
                w += 1;
                continue;
            }
            if take {
                out.push(Command::Removal { at: with(at, Step::Place(place)) });
                cur.remove(0);
                continue;
            }
        }
        let found = match &want[w] {
            Child::Text(t) => match cur.first() {
                Some(Child::Text(was)) => {
                    if was != t {
                        out.push(Command::TextChange { at: with(at, Step::Place(place)), text: t.to_string() });
                    }
                    cur.remove(0);
                    true
                }
                _ => false,
            },
            Child::El(b) => {
                let spot = if kind_key(*b).1.is_empty() {
                    cur.first().filter(|c| same_element(c, *b)).map(|_| 0)
                } else {
                    cur.iter().position(|c| same_element(c, *b))
                };
                match spot {
                    Some(j) => {
                        let step = step_to(&want[w], place);
                        if j != 0 {
                            out.push(Command::Move { at: with(at, step.clone()), place });
                        }
                        let Child::El(a) = cur.remove(j) else { unreachable!() };
                        element_changes(a, *b, &with(at, step), at, place, out);
                        true
                    }
                    None => false,
                }
            }
            Child::Raw(_) => false,
        };
        if !found {
            // put in, in place of the node here when there are no fewer than are wanted and
            // it is not known by a key
            let put = Command::Insertion { at: with(at, Step::Place(place)), html: child_html(&want[w]) };
            if !cur.is_empty() && cur.len() > later && matches!(step_to(&cur[0], place), Step::Place(_)) {
                out.push(Command::Removal { at: with(at, Step::Place(place)) });
                cur.remove(0);
            }
            out.push(put);
        }
        place += 1;
        w += 1;
    }
    let n = cur.len() as u32;
    for (back, gone) in cur.iter().rev().enumerate() {
        out.push(Command::Removal { at: with(at, step_to(gone, place + n - 1 - back as u32)) });
    }
}

/// `html.graph`'s `element_changes`: the attributes, then what is inside; with finished
/// HTML inside either and what is inside changed, the element is put in again.
fn element_changes<N: AsNode, M: AsNode>(old: &N, new: &M, at: &[Step], parent: &[Step], place: u32, out: &mut Vec<Command>) {
    let (Look::El { attrs: before, children: old_in, .. }, Look::El { attrs: after, children: new_in, .. }) = (old.look(), new.look()) else {
        return;
    };
    let (was, now) = (children(old_in), children(new_in));
    let finished = was.iter().any(|c| matches!(c, Child::Raw(_))) || now.iter().any(|c| matches!(c, Child::Raw(_)));
    if finished && Rendered(old_in).to_string() != Rendered(new_in).to_string() {
        out.push(Command::Removal { at: at.to_vec() });
        out.push(Command::Insertion { at: with(parent, Step::Place(place)), html: ForBrowser(std::slice::from_ref(new)).to_string() });
        return;
    }
    for a in after {
        if !before.iter().any(|b| b.name() == a.name() && b.value() == a.value()) {
            let value = match a.value() {
                None => Value::On,
                Some(v) => Value::Text(v.into()),
            };
            out.push(Command::AttributeChange { at: at.to_vec(), name: a.name().into(), value });
        }
    }
    for b in before {
        if !after.iter().any(|a| a.name() == b.name()) {
            out.push(Command::AttributeChange { at: at.to_vec(), name: b.name().into(), value: Value::Off });
        }
    }
    if !finished {
        children_changes(at, was, &now, 0, out);
    }
}

// ---------------------------------------------------------------- commands as JSON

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

impl fmt::Display for Step {
    /// `{"key":"3"}` or `{"place":0}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Key(k) => write!(f, "{{\"key\":{}}}", Json(k)),
            Step::Place(n) => write!(f, "{{\"place\":{n}}}"),
        }
    }
}

impl fmt::Display for Command {
    /// The command as JSON, as `graph-patch.js` reads it:
    /// `{"command":"TextChange","at":[{"place":0},{"place":1}],"text":"Bob"}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, at) = match self {
            Command::Insertion { at, .. } => ("Insertion", at),
            Command::Removal { at } => ("Removal", at),
            Command::Move { at, .. } => ("Move", at),
            Command::TextChange { at, .. } => ("TextChange", at),
            Command::AttributeChange { at, .. } => ("AttributeChange", at),
            Command::FadeOut { at, .. } => ("FadeOut", at),
            Command::ClassAddition { at, .. } => ("ClassAddition", at),
            Command::DelayedRemoval { at, .. } => ("DelayedRemoval", at),
        };
        write!(f, "{{\"command\":\"{name}\",\"at\":[")?;
        for (i, s) in at.iter().enumerate() {
            if i > 0 {
                f.write_char(',')?;
            }
            s.fmt(f)?;
        }
        f.write_char(']')?;
        match self {
            Command::Insertion { html, .. } => write!(f, ",\"html\":{}", Json(html))?,
            Command::Removal { .. } => {}
            Command::Move { place, .. } => write!(f, ",\"place\":{place}")?,
            Command::TextChange { text, .. } => write!(f, ",\"text\":{}", Json(text))?,
            Command::AttributeChange { name, value, .. } => {
                write!(f, ",\"name\":{},\"value\":", Json(name))?;
                match value {
                    Value::Text(t) => write!(f, "{}", Json(t))?,
                    Value::On => f.write_str("true")?,
                    Value::Off => f.write_str("false")?,
                }
            }
            Command::FadeOut { ms, .. } | Command::DelayedRemoval { ms, .. } => write!(f, ",\"ms\":{ms}")?,
            Command::ClassAddition { name, .. } => write!(f, ",\"name\":{}", Json(name))?,
        }
        f.write_char('}')
    }
}

/// Commands as one JSON list: `format!("{}", CommandsJson(&commands))`.
pub struct CommandsJson<'a>(pub &'a [Command]);

impl fmt::Display for CommandsJson<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('[')?;
        for (i, c) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_char(',')?;
            }
            c.fmt(f)?;
        }
        f.write_char(']')
    }
}

/// What a browser is sent for one part of the page: the element `target` names (a CSS
/// selector, usually `#id`: the place the part is shown in), and how it changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub target: String,
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// What changed, exactly: `graph-patch.js` carries out each command.
    Commands(Vec<Command>),
    /// Only the new HTML is known: `graph-patch.js` morphs the element into it (idiomorph),
    /// keeping the elements whose `id`s are in both.
    Html(String),
}

impl Message {
    /// The commands that turn what is shown in `target` from `old` into `new` (see [`diff`]).
    pub fn commands<N: AsNode, M: AsNode>(target: impl Into<String>, old: &[N], new: &[M]) -> Message {
        Message { target: target.into(), change: Change::Commands(diff(old, new)) }
    }
    /// The element as it is now, as HTML.
    pub fn html(target: impl Into<String>, html: impl Into<String>) -> Message {
        Message { target: target.into(), change: Change::Html(html.into()) }
    }
}

impl fmt::Display for Message {
    /// As JSON: `{"target":"#summary","changes":[…]}` or `{"target":"#items","html":"…"}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{\"target\":{},", Json(&self.target))?;
        match &self.change {
            Change::Commands(cs) => write!(f, "\"changes\":{}}}", CommandsJson(cs)),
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

// ---------------------------------------------------------------- a page to try commands on

/// A page as a browser holds it: what [`Command`]s are carried out on here, so that a test
/// can check that commands turn one page into another. It does what `graph-patch.js` does
/// in a browser: an element that has left (`FadeOut`, `DelayedRemoval`) is still there until
/// it goes, and no command finds it or counts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dom {
    El { kind: String, key: String, attrs: Vec<(String, String)>, children: Vec<Dom>, leaving: bool },
    Text(String),
}

impl Dom {
    /// The place a page is shown in, holding the page `nodes` (`[]`: no page).
    pub fn page<N: AsNode>(nodes: &[N]) -> Dom {
        Dom::El { kind: String::new(), key: String::new(), attrs: Vec::new(), children: Dom::parse(&ForBrowser(nodes).to_string()), leaving: false }
    }

    /// The trees of HTML as this crate writes it for a browser ([`parse`]).
    pub fn parse(html: &str) -> Vec<Dom> {
        fn dom(n: Node) -> Dom {
            match n {
                Node::El { kind, key, attrs, children } => Dom::El {
                    kind: kind.into_owned(),
                    key: key.into_owned(),
                    attrs: attrs.into_iter().map(|a| (a.name.into_owned(), a.value.map(Cow::into_owned).unwrap_or_default())).collect(),
                    children: children.into_iter().map(dom).collect(),
                    leaving: false,
                },
                Node::Text(t) | Node::Raw(t) => Dom::Text(t.into_owned()),
            }
        }
        parse(html).into_iter().map(dom).collect()
    }

    fn children(&mut self) -> &mut Vec<Dom> {
        match self {
            Dom::El { children, .. } => children,
            Dom::Text(_) => panic!("a text has nothing inside"),
        }
    }

    fn here(d: &Dom) -> bool {
        !matches!(d, Dom::El { leaving: true, .. })
    }

    /// The index in `children` of the node `step` names.
    fn find(children: &[Dom], step: &Step) -> usize {
        match step {
            Step::Key(k) => children
                .iter()
                .position(|c| matches!(c, Dom::El { key, leaving: false, .. } if key == k))
                .unwrap_or_else(|| panic!("no element known by `{k}`")),
            Step::Place(n) => Dom::index(children, *n).unwrap_or_else(|| panic!("no node at place {n}")),
        }
    }

    /// The index of the node at `place`, counting only the nodes that have not left.
    fn index(children: &[Dom], place: u32) -> Option<usize> {
        children.iter().enumerate().filter(|(_, c)| Dom::here(c)).nth(place as usize).map(|(i, _)| i)
    }

    /// Where a node put in at `place` goes: before the node at that place, else at the end.
    fn slot(children: &[Dom], place: u32) -> usize {
        Dom::index(children, place).unwrap_or(children.len())
    }

    fn at(&mut self, path: &[Step]) -> &mut Dom {
        match path.split_first() {
            None => self,
            Some((step, rest)) => {
                let children = self.children();
                let i = Dom::find(children, step);
                children[i].at(rest)
            }
        }
    }

    /// The element that holds the node at `path`, and the node's index in it.
    fn parent(&mut self, path: &[Step]) -> (&mut Vec<Dom>, usize) {
        let (last, up) = path.split_last().expect("a path to a node");
        let children = self.at(up).children();
        let i = Dom::find(children, last);
        (children, i)
    }

    fn leave(&mut self, path: &[Step]) {
        let (children, i) = self.parent(path);
        if let Dom::El { leaving, .. } = &mut children[i] {
            *leaving = true;
        }
    }

    /// Carries out the commands, in order.
    pub fn apply(&mut self, commands: &[Command]) {
        for c in commands {
            match c {
                Command::Insertion { at, html } => {
                    let (last, up) = at.split_last().expect("a path");
                    let Step::Place(place) = last else { panic!("an `Insertion` ends with a place") };
                    let children = self.at(up).children();
                    let i = Dom::slot(children, *place);
                    for (n, node) in Dom::parse(html).into_iter().enumerate() {
                        children.insert(i + n, node);
                    }
                }
                Command::Removal { at } => {
                    let (children, i) = self.parent(at);
                    children.remove(i);
                }
                Command::Move { at, place } => {
                    let (children, i) = self.parent(at);
                    let moved = children.remove(i);
                    let j = Dom::slot(children, *place);
                    children.insert(j, moved);
                }
                Command::TextChange { at, text } => *self.at(at) = Dom::Text(text.clone()),
                Command::AttributeChange { at, name, value } => {
                    let Dom::El { attrs, .. } = self.at(at) else { panic!("an attribute of a text") };
                    attrs.retain(|a| a.0 != *name);
                    match value {
                        Value::Text(t) => attrs.push((name.clone(), t.clone())),
                        Value::On => attrs.push((name.clone(), String::new())),
                        Value::Off => {}
                    }
                }
                Command::ClassAddition { at, name } => {
                    let Dom::El { attrs, .. } = self.at(at) else { panic!("a class of a text") };
                    match attrs.iter_mut().find(|a| a.0 == "class") {
                        Some(a) if a.1.split(' ').any(|c| c == name) => {}
                        Some(a) if a.1.is_empty() => a.1.clone_from(name),
                        Some(a) => {
                            a.1.push(' ');
                            a.1.push_str(name);
                        }
                        None => attrs.push(("class".into(), name.clone())),
                    }
                }
                Command::FadeOut { at, .. } | Command::DelayedRemoval { at, .. } => self.leave(at),
            }
        }
    }

    /// The page once every element that left has gone, texts side by side made one and
    /// empty texts dropped (as a browser reads them), and attributes in one order.
    pub fn settled(self) -> Dom {
        match self {
            Dom::El { kind, key, mut attrs, children, .. } => {
                attrs.sort();
                let mut out: Vec<Dom> = Vec::new();
                for c in children {
                    if !Dom::here(&c) {
                        continue;
                    }
                    match (c.settled(), out.last_mut()) {
                        (Dom::Text(t), _) if t.is_empty() => {}
                        (Dom::Text(t), Some(Dom::Text(before))) => before.push_str(&t),
                        (c, _) => out.push(c),
                    }
                }
                Dom::El { kind, key, attrs, children: out, leaving: false }
            }
            text => text,
        }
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

    /// The commands from `old` to `new`, checked: carried out on `old`'s page, they give
    /// `new`'s.
    fn commands(old: &T, new: &T) -> Vec<Command> {
        let (a, b) = (nodes(old), nodes(new));
        let commands = diff(&a, &b);
        let mut page = Dom::page(&a);
        page.apply(&commands);
        assert_eq!(page.settled(), Dom::page(&b).settled(), "{commands:?}");
        commands
    }

    fn list(keys: &[&'static str]) -> T {
        el("ul", keys.iter().map(|k| keyed("li", k, vec![text(k)])).collect())
    }

    use Step::{Key, Place};
    fn key(k: &str) -> Step {
        Key(k.into())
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
    fn for_a_browser_an_element_is_written_with_its_key() {
        let page = el("ul", vec![keyed("li", "k7", vec![text("x")]), with("li", &[("id", "y")], vec![]), el("li", vec![])]);
        let mut n = nodes(&page);
        // (the key of the element with an `id` and no `key` is its `id`)
        if let Node::El { children, .. } = &mut n[0] {
            if let Node::El { key, .. } = &mut children[1] {
                *key = Cow::Borrowed("y");
            }
        }
        let html = ForBrowser(&n).to_string();
        assert_eq!(html, "<ul><li data-key=\"k7\">x</li><li id=\"y\"></li><li></li></ul>");
        // read back, the key is the element's key again and not an attribute
        assert_eq!(parse(&html), n);
        assert_eq!(Rendered(&n).to_string(), "<ul><li>x</li><li id=\"y\"></li><li></li></ul>");
    }

    #[test]
    fn nothing_changed_is_no_commands() {
        let page = el("main", vec![el("h1", vec![text("Hi")]), list(&["a", "b", "c"])]);
        assert_eq!(commands(&page, &page), []);
    }

    #[test]
    fn the_first_page_is_one_insert() {
        let page = el("main", vec![el("h1", vec![text("Hi")]), list(&["a"])]);
        let first = diff(&[] as &[Node], &nodes(&page));
        assert_eq!(first, [Command::Insertion { at: vec![Place(0)], html: "<main><h1>Hi</h1><ul><li data-key=\"a\">a</li></ul></main>".into() }]);
        let mut shown = Dom::page(&[] as &[Node]);
        shown.apply(&first);
        assert_eq!(shown.settled(), Dom::page(&nodes(&page)).settled());
    }

    #[test]
    fn one_text_changed_is_one_command() {
        let page = |name: &str| el("main", vec![el("header", vec![text("Signed in as "), with("span", &[("class", "user")], vec![text(name)])]), list(&["a", "b"])]);
        assert_eq!(
            commands(&page("Ann"), &page("Bob")),
            [Command::TextChange { at: vec![Place(0), Place(0), Place(1), Place(0)], text: "Bob".into() }]
        );
    }

    #[test]
    fn an_attribute_changed_set_or_gone() {
        let page = |attrs: &[(&'static str, &str)]| el("div", vec![with("input", attrs, vec![])]);
        assert_eq!(
            commands(&page(&[("class", "user"), ("disabled", "")]), &page(&[("class", "user missing")])),
            [
                Command::AttributeChange { at: vec![Place(0), Place(0)], name: "class".into(), value: Value::Text("user missing".into()) },
                Command::AttributeChange { at: vec![Place(0), Place(0)], name: "disabled".into(), value: Value::Off },
            ]
        );
    }

    #[test]
    fn keyed_children_that_change_places_are_moved() {
        // the last one comes first: one move, and nothing is written again
        assert_eq!(commands(&list(&["a", "b", "c"]), &list(&["c", "a", "b"])), [Command::Move { at: vec![Place(0), key("c")], place: 0 }]);
        // any other order: moves only
        let moved = commands(&list(&["a", "b", "c", "d"]), &list(&["d", "c", "b", "a"]));
        assert!(!moved.is_empty() && moved.iter().all(|c| matches!(c, Command::Move { .. })), "{moved:?}");
    }

    #[test]
    fn a_keyed_child_keeps_what_is_inside_it_when_it_moves() {
        let item = |k: &'static str, words: &str| keyed("li", k, vec![text(words)]);
        let old = el("ul", vec![item("a", "one"), item("b", "two")]);
        let new = el("ul", vec![item("b", "two!"), item("a", "one")]);
        assert_eq!(
            commands(&old, &new),
            [
                Command::Move { at: vec![Place(0), key("b")], place: 0 },
                Command::TextChange { at: vec![Place(0), key("b"), Place(0)], text: "two!".into() },
            ]
        );
    }

    #[test]
    fn a_new_child_is_put_in_and_one_that_is_gone_taken_out() {
        assert_eq!(
            commands(&list(&["a", "c"]), &list(&["a", "b", "c"])),
            [Command::Insertion { at: vec![Place(0), Place(1)], html: "<li data-key=\"b\">b</li>".into() }]
        );
        assert_eq!(commands(&list(&["a", "b", "c"]), &list(&["a", "c"])), [Command::Removal { at: vec![Place(0), key("b")] }]);
        // with no keys the children are known by their places, and a member gone is found as a
        // list's is: the one there that the rest of the wanted ones follow is taken out
        let plain = |ws: &[&str]| el("ul", ws.iter().map(|w| el("li", vec![text(w)])).collect());
        assert_eq!(commands(&plain(&["a", "b", "c"]), &plain(&["a", "c"])), [Command::Removal { at: vec![Place(0), Place(1)] }]);
        assert_eq!(
            commands(&plain(&["b", "c"]), &plain(&["a", "b", "c"])),
            [Command::Insertion { at: vec![Place(0), Place(0)], html: "<li>a</li>".into() }]
        );
        // a line added at the top of a log that keeps three: one put in, the last taken out
        assert_eq!(
            commands(&plain(&["a", "b", "c"]), &plain(&["x", "a", "b"])),
            [Command::Insertion { at: vec![Place(0), Place(0)], html: "<li>x</li>".into() }, Command::Removal { at: vec![Place(0), Place(3)] }]
        );
    }

    #[test]
    fn a_member_whose_next_one_stays_as_it_is_is_changed_in_place() {
        // two buttons that showed the same count, the first one's changed: its text changes
        // (not a button put in and one taken out), and so the other way round
        let buttons = |ws: &[&str]| el("div", ws.iter().map(|w| el("button", vec![text(w)])).collect());
        let first_is = |t: &str| Command::TextChange { at: vec![Place(0), Place(0), Place(0)], text: t.into() };
        assert_eq!(commands(&buttons(&["0", "0"]), &buttons(&["1", "0"])), [first_is("1")]);
        assert_eq!(commands(&buttons(&["0", "1"]), &buttons(&["1", "1"])), [first_is("1")]);
        assert_eq!(
            commands(&buttons(&["0", "0", "5"]), &buttons(&["1", "0", "6"])),
            [first_is("1"), Command::TextChange { at: vec![Place(0), Place(2), Place(0)], text: "6".into() }]
        );
    }

    #[test]
    fn another_kind_of_element_takes_the_place_of_the_one_there() {
        let old = el("div", vec![el("p", vec![text("x")]), el("b", vec![text("y")])]);
        let new = el("div", vec![el("h1", vec![text("x")]), el("b", vec![text("y")])]);
        assert_eq!(
            commands(&old, &new),
            [Command::Removal { at: vec![Place(0), Place(0)] }, Command::Insertion { at: vec![Place(0), Place(0)], html: "<h1>x</h1>".into() }]
        );
        // one more than before, of another kind, at the front: put in, the rest left alone
        let longer = el("div", vec![el("h1", vec![text("t")]), el("p", vec![text("x")]), el("b", vec![text("y")])]);
        assert_eq!(commands(&old, &longer), [Command::Insertion { at: vec![Place(0), Place(0)], html: "<h1>t</h1>".into() }]);
    }

    #[test]
    fn finished_html_is_compared_as_its_text() {
        let page = |raw: &'static str| el("ul", vec![T::Raw(raw)]);
        assert_eq!(commands(&page("<li>a</li>"), &page("<li>a</li>")), []);
        assert_eq!(
            commands(&page("<li>a</li>"), &page("<li>a</li><li>b</li>")),
            [Command::Removal { at: vec![Place(0)] }, Command::Insertion { at: vec![Place(0)], html: "<ul><li>a</li><li>b</li></ul>".into() }]
        );
    }

    #[test]
    fn another_root_takes_the_place_of_the_first() {
        assert_eq!(
            commands(&el("p", vec![text("x")]), &el("div", vec![text("x")])),
            [Command::Removal { at: vec![Place(0)] }, Command::Insertion { at: vec![Place(0)], html: "<div>x</div>".into() }]
        );
    }

    #[test]
    fn texts_side_by_side_are_one_text_and_an_empty_one_is_none() {
        let old = el("p", vec![text("Hello "), text("Ann"), text(""), el("br", vec![])]);
        let new = el("p", vec![text("Hello "), text("Bob"), el("br", vec![])]);
        assert_eq!(commands(&old, &new), [Command::TextChange { at: vec![Place(0), Place(0)], text: "Hello Bob".into() }]);
    }

    #[test]
    fn an_element_that_has_left_is_found_by_nothing_and_holds_no_place() {
        let mut page = Dom::page(&nodes(&list(&["a", "b"])));
        page.apply(&[
            Command::ClassAddition { at: vec![Place(0), key("a")], name: "fading".into() },
            Command::FadeOut { at: vec![Place(0), key("a")], ms: 200 },
            // `b` is at place 0 now, and a new `a` does not meet the one leaving
            Command::TextChange { at: vec![Place(0), Place(0), Place(0)], text: "B".into() },
            Command::Insertion { at: vec![Place(0), Place(1)], html: "<li data-key=\"a\">again</li>".into() },
            Command::TextChange { at: vec![Place(0), key("a"), Place(0)], text: "a again".into() },
        ]);
        let Dom::El { children, .. } = &page else { panic!() };
        let Dom::El { children: rows, .. } = &children[0] else { panic!() };
        assert!(matches!(&rows[0], Dom::El { leaving: true, attrs, .. } if attrs == &[("class".to_string(), "fading".to_string())]));
        let want = el("ul", vec![keyed("li", "b", vec![text("B")]), keyed("li", "a", vec![text("a again")])]);
        assert_eq!(page.settled(), Dom::page(&nodes(&want)).settled());
    }

    #[test]
    fn commands_are_json() {
        let commands = [
            Command::TextChange { at: vec![Place(0), Place(1)], text: "a \"b\" <c>\n".into() },
            Command::Move { at: vec![Place(0), key("k")], place: 0 },
            Command::AttributeChange { at: vec![Place(3)], name: "class".into(), value: Value::Text("x".into()) },
            Command::AttributeChange { at: vec![Place(3)], name: "checked".into(), value: Value::On },
            Command::FadeOut { at: vec![key("r")], ms: 200 },
        ];
        assert_eq!(
            CommandsJson(&commands).to_string(),
            "[{\"command\":\"TextChange\",\"at\":[{\"place\":0},{\"place\":1}],\"text\":\"a \\\"b\\\" \\u003cc>\\n\"},\
             {\"command\":\"Move\",\"at\":[{\"place\":0},{\"key\":\"k\"}],\"place\":0},\
             {\"command\":\"AttributeChange\",\"at\":[{\"place\":3}],\"name\":\"class\",\"value\":\"x\"},\
             {\"command\":\"AttributeChange\",\"at\":[{\"place\":3}],\"name\":\"checked\",\"value\":true},\
             {\"command\":\"FadeOut\",\"at\":[{\"key\":\"r\"}],\"ms\":200}]"
        );
    }

    #[test]
    fn messages_are_json() {
        let before = nodes(&el("p", vec![text("a")]));
        let after = nodes(&el("p", vec![text("b")]));
        let ms = [Message::commands("#one", &before, &after), Message::html("#two", "<ul id=\"two\"></ul>")];
        assert_eq!(
            MessagesJson(&ms).to_string(),
            "[{\"target\":\"#one\",\"changes\":[{\"command\":\"TextChange\",\"at\":[{\"place\":0},{\"place\":0}],\"text\":\"b\"}]},\
             {\"target\":\"#two\",\"html\":\"\\u003cul id=\\\"two\\\">\\u003c/ul>\"}]"
        );
    }

    /// Many pairs of pages made from a seed: the commands of each pair, carried out on the
    /// first page, give the second (`commands` checks it).
    #[test]
    fn the_commands_of_any_two_pages_turn_one_into_the_other() {
        let mut rng = Rng(7);
        for _ in 0..2000 {
            let (a, b) = (random_page(&mut rng), random_page(&mut rng));
            commands(&a, &b);
        }
    }

    pub(super) struct Rng(pub u64);
    impl Rng {
        pub fn next(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) % n
        }
    }

    /// A page made from a seed, its root a `div`.
    fn random_page(rng: &mut Rng) -> T {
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
        let mut t = tree(rng, 3);
        if let T::El(kind, ..) = &mut t {
            *kind = "div";
        }
        t
    }
}
