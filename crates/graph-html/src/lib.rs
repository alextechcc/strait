//! The Rust side of the HTML library of the graph language (`html.graph`, book section 15).
//!
//! In the language a page is a struct, shaped like the HTML it is: `p & { class: "lead",
//! body: h1 & { body: f"Hello {name}" } }`. What crosses to Rust is as plain: `(render & {
//! of: page }).nodes` is the page as a flat list of nodes in document order (an opening
//! node, what is inside, a closing node), with every node the compiler knows a constant, and
//! `(render & { of: page }).html` is the page written out.
//!
//! - [`patch`]: reads such node lists. [`patch::Rendered`] writes one straight into a
//!   formatter, and [`patch::diff`] finds what changed between two of them, as a short list
//!   of [`patch::Op`]s (set this text, set this attribute, move, insert or remove this
//!   child), so a page in a browser is changed where it changed, and an element known by its
//!   `key` or `id` is moved, not rewritten.
//! - [`assets`]: the files a page needs, vendored (no CDN): daisyUI's styles, Tailwind's
//!   browser build, htmx, idiomorph, and `graph-patch.js`, which applies the ops in a
//!   browser.
//! - [`app`]: the runtime that keeps state. [`App`] mounts a page whose components narrow
//!   with `html.graph`'s contracts (`Fields`, `Reducer`, `EventLog`), keeps each one's state
//!   by its key, and answers an event with the ops that change the page.
//! - The types at the top of this file ([`Node`], [`render`]) are an owned copy of the node
//!   shapes without keys, kept for the web notebook.

pub mod app;
pub mod assets;
pub mod patch;

pub use app::{App, AppError, AppThread, Event as AppEvent, Render, State};

use graph_runtime::Vector;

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
}
