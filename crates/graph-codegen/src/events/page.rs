//! The page (`html.graph`'s `BrowserPage`) as Rust: the README's rules P1–P8 (targets
//! `events/watching.rs`, `events/page.rs`).
//!
//! A `BrowserPage` is an `EventHandler` that watches each part of its view (`parts`: a
//! `Changed` with `of` narrowed for each text, attribute and keyed list) and sends the browser
//! the commands of each part that changed; it sends the whole page at its first look and to a
//! browser that connects (`joined`, stepping over `connected`). It is found as the runtime
//! finds it, by its literal in the library, and written as Rust from its view, worked out
//! while compiling:
//!
//! - the view is a tree of elements whose tags, attributes and places are known when
//!   compiling; what is worked out at run time is a text, an attribute's value, or a keyed
//!   list's rows. The page at the start is a `const` text (`FIRST_PAGE`); the page as it is
//!   now is `page_html`, one `format!` of the texts known and the values of now;
//! - each part that can change is at a path known when compiling (a `const` where it is only
//!   places), compared after the arm and the watches, as it was at the start of the run
//!   against now, and its command (`TextChange`, `Insertion`/`Removal` for a text that comes and goes,
//!   `AttributeChange`) sent to the host's sink in the page's order;
//! - an element is written as the browser's host writes it (`graph_html::commands`): its
//!   attributes are its fields that are no field of `Element` or `EventHandler` (`NotAttr`),
//!   an element that hears is written with its address (`data-at`, the path of its id), which
//!   is also what it is known by;
//! - a keyed list of things made while running (`keyed_rows`) is one part: each row the
//!   rows' view known by its key, written by `row_html`; a row made is put in after every
//!   row, a row dropped is taken out by its key, and a row's own parts are compared in its
//!   arms, at paths that hold its key (P6–P8).

use super::*;

/// A text of the page: pieces known when compiling and values worked out at run time.
#[derive(Clone)]
enum Piece {
    Lit(String),
    /// A value at run time: a text (escaped where it is written as HTML) or a number.
    Hole(TokenStream, Ty),
}

/// An attribute's value.
#[derive(Clone)]
enum Attr {
    /// Written alone (`checked`, a handler).
    On,
    Text(Vec<Piece>),
    /// `true` or `false` at run time: written alone, or left out.
    Flag(TokenStream),
}

/// What is inside an element.
#[derive(Clone)]
enum Body {
    /// A void element (`input`): nothing, and no closing tag.
    Void,
    /// Texts only, which are one text node, or none when it is empty.
    Text(Vec<Piece>),
    Nodes(Vec<Node>),
}

/// A node of the page as the browser holds it.
#[derive(Clone)]
enum Node {
    El {
        tag: String,
        /// What it is known by among its neighbours: its `key`, else its address (which holds
        /// a row's key, in a row).
        key: Option<Vec<Piece>>,
        /// The program's name for it (a const of a path to it is named for it).
        name: String,
        attrs: Vec<(String, Attr)>,
        body: Body,
    },
    Text(Vec<Piece>),
    /// A keyed list (`keyed_rows`) of things made while running (`rows`): each row's view,
    /// known by its key (`k`), none before any event.
    Rows { r: usize, row: Vec<Node>, empty: bool },
}

/// One step of a path, known when compiling but for a row's key.
#[derive(Clone)]
enum At {
    Place(u32),
    Key(Vec<Piece>),
}

/// A part of the page that can change, as it is now and as it was at the start of the run.
struct Part {
    at: Vec<At>,
    /// What the path's `const` is named for.
    name: String,
    what: PartKind,
}

enum PartKind {
    /// A text node among others: `TextChange` (and `Insertion`/`Removal` when it may be empty).
    Text { now: Vec<Piece>, was: Vec<Piece> },
    /// The one text inside an element, or none: as `Text`, at its first place.
    Inside { now: Vec<Piece>, was: Vec<Piece> },
    /// An attribute.
    Attribute { name: String, now: Attr, was: Attr },
    /// A keyed list of rows (`r`) inside the element at the part's path, after `before` other
    /// nodes: a row made is put in, a row dropped taken out, and each row's own parts are
    /// compared in its arms.
    Rows { r: usize, before: u32, now: Vec<Node>, was: Vec<Node> },
}

/// The page a program has: the thing, the host whose sink takes its commands, and the input
/// its browsers connect into.
pub(super) struct PageOf<'a> {
    obj: Rc<Obj<'a>>,
    pub(super) host: usize,
    /// `connected`'s input.
    pub(super) connected: Option<usize>,
}

fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// `html.graph`'s `attr_name`: `_` is `-`, and a `_` at the end is left out.
fn attr_name(field: &str) -> String {
    let dashed = field.replace('_', "-");
    match field.ends_with('_') {
        true => dashed[..dashed.len() - 1].to_string(),
        false => dashed,
    }
}

/// `html.graph`'s `Void`.
const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

fn known(pieces: &[Piece]) -> Option<String> {
    let mut s = String::new();
    for p in pieces {
        match p {
            Piece::Lit(t) => s.push_str(t),
            Piece::Hole(..) => return None,
        }
    }
    Some(s)
}

/// Pieces as one text to compare them by: the values' Rust in braces.
fn pieces_text(pieces: &[Piece]) -> String {
    pieces
        .iter()
        .map(|p| match p {
            Piece::Lit(t) => t.clone(),
            Piece::Hole(ts, _) => format!("{{{ts}}}"),
        })
        .collect()
}

/// Pieces that may give no text at run time (an empty text is no node).
fn may_be_empty(pieces: &[Piece]) -> bool {
    pieces.iter().all(|p| match p {
        Piece::Lit(t) => t.is_empty(),
        Piece::Hole(_, t) => *t == Ty::Str,
    })
}

/// What a path's `const` is named for: the first named step of a value's path.
fn name_of(o: &Obj<'_>) -> String {
    o.path.iter().zip(&o.named).find(|(_, n)| **n).map_or_else(|| "page".to_string(), |(p, _)| p.clone())
}

impl<'a> L<'a> {
    /// The program's page: a value of the program narrowed by `BrowserPage`.
    pub(super) fn find_page(&self) -> R<()> {
        if self.m.lit_page == 0 {
            return Ok(());
        }
        let mut pages = Vec::new();
        for (name, _) in self.roots.clone() {
            if let Ok(V::Obj(o)) = self.root(name) {
                if o.lits().any(|l| l == self.m.lit_page) {
                    pages.push(o);
                }
            }
        }
        let Some(obj) = pages.first().cloned() else { return Ok(()) };
        if pages.len() > 1 {
            return not_built("a program with two pages");
        }
        // the browser: the host whose things are elements
        let Some(host) = self.m.hosts.iter().position(|h| h.rust.ends_with("BrowserApp")).or_else(|| (!self.m.hosts.is_empty()).then_some(0)) else {
            return not_built("a page with no host to show it");
        };
        // the list its browsers connect into: what `joined` steps over
        let connected = obj.entry("joined").and_then(|(e, _, _)| first_literal(e)).and_then(|lit| match &lit.kind {
            ast::ExprKind::Struct { entries } => entries.iter().find_map(|en| match en {
                ast::Entry::Statement(s) if s.left.as_name().is_some_and(|n| n.name == "received") => match &s.right.kind {
                    ast::ExprKind::Name(n) => Some(n.name.clone()),
                    _ => None,
                },
                _ => None,
            }),
            _ => None,
        });
        let connected = connected.and_then(|n| self.inputs.borrow().iter().position(|i| i.owner.is_none() && i.name == n));
        if let Some(c) = connected {
            self.inputs.borrow_mut()[c].runtime = false;
        }
        *self.page.borrow_mut() = Some(PageOf { obj, host, connected });
        Ok(())
    }

    pub(super) fn is_page(&self, o: &Obj<'a>) -> bool {
        self.m.lit_page != 0 && o.lits().any(|l| l == self.m.lit_page)
    }

    /// The fields of an element that are no attributes (`html.graph`'s `NotAttr`): those of
    /// `Element` and of `EventHandler`, those a handler has only when written, `body`, `key`
    /// and `on_removed`.
    fn not_attr(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = ["send", "body", "key", "on_removed", "id"].iter().map(|s| s.to_string()).collect();
        // (the rates, read from `EventHandler`'s `rates`)
        out.extend(self.m.rates.iter().map(|r| r.field.to_string()));
        for def in ["Element", "EventHandler"] {
            if let Some((sts, is_lib)) = self.m.defs(def, true) {
                let env = if is_lib { Env::lib() } else { Env::default() };
                if let Ok(o) = self.make_obj(&sts[0].right, &env, vec![def.to_string()], vec![false]) {
                    out.extend(o.names().into_iter().map(str::to_string));
                }
            }
        }
        out
    }

    /// The view of the page at moment `m`, as nodes.
    fn page_view(&self, m: Moment<'a>) -> R<Vec<Node>> {
        let page = self.page.borrow().as_ref().map(|p| p.obj.clone()).unwrap();
        let not_attr = self.not_attr();
        self.at(m, || {
            let v = self.field(&page, "view")?;
            let mut out = Vec::new();
            self.nodes_of(&v, &not_attr, &mut out, 0)?;
            Ok(out)
        })
    }

    /// The nodes of a value a `body` holds (`html.graph`'s `nodes_of`): texts side by side
    /// are one, an empty text is none.
    fn nodes_of(&self, v: &V<'a>, not_attr: &BTreeSet<String>, out: &mut Vec<Node>, depth: usize) -> R<()> {
        if depth > 64 {
            return not_built("a page nested deeper than 64");
        }
        let text = |out: &mut Vec<Node>, mut ps: Vec<Piece>| {
            ps.retain(|p| !matches!(p, Piece::Lit(t) if t.is_empty()));
            if ps.is_empty() {
                return;
            }
            match out.last_mut() {
                Some(Node::Text(t)) => t.extend(ps),
                _ => out.push(Node::Text(ps)),
            }
        };
        match v {
            V::Text(t) => text(out, vec![Piece::Lit(t.to_string())]),
            V::Int(n, _) => text(out, vec![Piece::Lit(n.to_string())]),
            V::Rust(_) | V::Cases(_) => text(out, self.text_pieces(v)?),
            V::List(l) => {
                for x in l.iter() {
                    self.nodes_of(x, not_attr, out, depth + 1)?;
                }
            }
            // a keyed list (`keyed_rows`), as the host reads one: its rows
            V::Obj(o) if o.has("rows") && o.has("shown") => out.push(self.keyed_rows(o, not_attr, depth)?),
            V::Obj(o) if o.has("element") => out.push(self.element(o, not_attr, depth)?),
            V::Obj(o) if o.has("view") => {
                let view = self.field(o, "view")?;
                self.nodes_of(&view, not_attr, out, depth + 1)?;
            }
            other => return not_built(format!("{} in a page", other.describe())),
        }
        Ok(())
    }

    /// A keyed list of things made while running, shown by the page: the rows' view with the
    /// key of a row (`k`), and `row` for the row. Every row there is shown: the test that keeps
    /// some (`[pair for pair: [_, { deleted: false }] in rows.pairs]`) fits every row the map
    /// holds (a row whose flag is set is dropped, `find_drops`).
    fn keyed_rows(&self, o: &Rc<Obj<'a>>, not_attr: &BTreeSet<String>, depth: usize) -> R<Node> {
        let V::Obj(map) = self.field(o, "rows")? else { return not_built("a keyed list whose rows are no map") };
        let V::Rows(r, test) = self.field(&map, "pairs")? else { return not_built("a keyed list of rows that are not made while running") };
        let template = self.rows.borrow()[r].template.clone();
        match test {
            None => {
                self.rows_whole.borrow_mut().insert(r);
            }
            Some((p, env)) => {
                let kty = self.row_key_ty(r)?;
                let row = V::List(Rc::new(vec![V::rust(quote!(k), kty), V::Obj(template.clone())]));
                let was = self.row_filter.replace(true);
                let fit = self.fit(&row, p, &env);
                self.row_filter.set(was);
                // (before what is kept is settled the test may still read a flag as a count)
                if !matches!(fit, Ok(Fit::Yes(_))) && self.settled.get() {
                    return not_built("a keyed list of the rows a test made at run time keeps");
                }
            }
        }
        let empty = matches!(self.moment(), Moment::Init);
        let outer = self.page_row.replace(Some(r));
        let view = self.field(&template, "view");
        let mut row = Vec::new();
        let r2 = view.and_then(|v| self.nodes_of(&v, not_attr, &mut row, depth + 1));
        self.page_row.set(outer);
        r2?;
        // the row's view is known by the row's key
        match row.as_mut_slice() {
            [Node::El { key, .. }] => *key = Some(vec![Piece::Hole(quote!(k), Ty::Index)]),
            _ => return not_built("a row whose view is no one element"),
        }
        Ok(Node::Rows { r, row, empty })
    }

    /// A text worked out at run time, as pieces: a format's texts and values, else one value.
    fn text_pieces(&self, v: &V<'a>) -> R<Vec<Piece>> {
        match v {
            V::Text(t) => Ok(vec![Piece::Lit(t.to_string())]),
            V::Int(n, _) => Ok(vec![Piece::Lit(n.to_string())]),
            V::Rust(r) => {
                if let Some(f) = &r.fmt {
                    let mut out = Vec::new();
                    let mut rest = f.0.as_str();
                    let mut args = f.1.iter();
                    while let Some(at) = rest.find("{}") {
                        out.push(Piece::Lit(rest[..at].to_string()));
                        let (ts, ty) = args.next().ok_or(()).or_else(|_| not_built("a format with more holes than values"))?;
                        out.push(Piece::Hole(ts.clone(), ty.clone()));
                        rest = &rest[at + 2..];
                    }
                    out.push(Piece::Lit(rest.to_string()));
                    return Ok(out);
                }
                match &r.ty {
                    // (a text read in place is borrowed where it is written, cloned where it is sent)
                    Ty::Str if r.place => Ok(vec![Piece::Hole(r.ts.clone(), Ty::Str)]),
                    Ty::Str | Ty::I32 | Ty::I64 => Ok(vec![Piece::Hole(self.rust_value(r)?, r.ty.clone())]),
                    _ => not_built("a value in a page that is no text or whole number"),
                }
            }
            V::Cases(_) => {
                let ts = self.to_rust(v, &Ty::Str)?;
                Ok(vec![Piece::Hole(ts, Ty::Str)])
            }
            other => not_built(format!("{} as a text of a page", other.describe())),
        }
    }

    /// An element, as the browser's host writes it.
    fn element(&self, o: &Rc<Obj<'a>>, not_attr: &BTreeSet<String>, depth: usize) -> R<Node> {
        let V::Text(tag) = self.field(o, "element")? else { return not_built("an element whose kind is worked out at run time") };
        // (in a row, the path of its id holds the row's key: `todos.rows.11.done_box`)
        let address = match self.page_row.get() {
            Some(r) => {
                let at = self.rows.borrow()[r].template.path.len();
                if o.path.len() > at && o.path[..at] == self.rows.borrow()[r].template.path[..] {
                    vec![Piece::Lit(format!("{}.", o.path[..at].join("."))), Piece::Hole(quote!(k), Ty::Index), Piece::Lit(format!(".{}", o.path[at..].join(".")))]
                } else {
                    vec![Piece::Lit(o.path.join("."))]
                }
            }
            None => vec![Piece::Lit(o.path.join("."))],
        };
        let mut attrs = Vec::new();
        // (in the order of their names, as `html.graph`'s walk of the element's fields; an
        // element that hears is written with its address where `receive` is)
        let mut names = o.names();
        names.sort_unstable();
        for f in names {
            // an element that hears is written with its address
            if f == "receive" {
                if o.own_id {
                    attrs.push(("data-at".to_string(), Attr::Text(address.clone())));
                }
                continue;
            }
            if not_attr.contains(f) {
                continue;
            }
            let value = match self.field(o, f)? {
                V::Bool(true) | V::Kind(_) | V::Event(_) => Attr::On,
                V::Bool(false) => continue,
                V::Text(t) => Attr::Text(vec![Piece::Lit(t.to_string())]),
                V::Int(n, _) => Attr::Text(vec![Piece::Lit(n.to_string())]),
                v @ (V::Rust(_) | V::Cases(_)) => match self.ty_of(&v)? {
                    Ty::Bool => Attr::Flag(self.to_rust(&v, &Ty::Bool)?),
                    _ => Attr::Text(self.text_pieces(&v)?),
                },
                _ => continue,
            };
            attrs.push((attr_name(f), value));
        }
        let key = if o.has("key") {
            match self.field(o, "key")? {
                V::Text(t) => Some(vec![Piece::Lit(t.to_string())]),
                V::Int(n, _) => Some(vec![Piece::Lit(n.to_string())]),
                _ => return not_built("an element whose key is worked out at run time"),
            }
        } else if o.own_id {
            Some(address)
        } else {
            None
        };
        let body = if VOID.contains(&tag.as_ref()) {
            Body::Void
        } else if o.has("body") {
            let b = self.field(o, "body")?;
            let mut nodes = Vec::new();
            self.nodes_of(&b, not_attr, &mut nodes, depth + 1)?;
            match nodes.as_slice() {
                [] => Body::Text(Vec::new()),
                [Node::Text(t)] => Body::Text(t.clone()),
                _ => Body::Nodes(nodes),
            }
        } else {
            Body::Text(Vec::new())
        };
        Ok(Node::El { tag: tag.to_string(), key, name: name_of(o), attrs, body })
    }

    // ------------------------------------------------------------ the page as HTML

    /// The nodes as HTML, as the browser's host writes them: pieces of text known and values.
    fn html_of(&self, nodes: &[Node], out: &mut Vec<Seg>) {
        for n in nodes {
            match n {
                Node::Text(ps) => text_segs(ps, out),
                // the rows, each as `row_html` writes it (none at the start)
                Node::Rows { r, empty, .. } => {
                    if !empty {
                        out.push(Seg::Rows(*r));
                    }
                }
                Node::El { tag, key, attrs, body, .. } => {
                    out.push(Seg::Lit(format!("<{tag}")));
                    let named = |k: &[Piece]| attrs.iter().any(|(n, a)| (n == "id" || n == "data-at") && matches!(a, Attr::Text(ps) if pieces_text(ps) == pieces_text(k)));
                    if let Some(k) = key.as_deref().filter(|k| !pieces_text(k).is_empty() && !named(k)) {
                        out.push(Seg::Lit(" data-key=\"".into()));
                        text_segs(k, out);
                        out.push(Seg::Lit("\"".into()));
                    }
                    for (name, a) in attrs {
                        match a {
                            Attr::On => out.push(Seg::Lit(format!(" {name}"))),
                            Attr::Text(ps) => {
                                out.push(Seg::Lit(format!(" {name}=\"")));
                                text_segs(ps, out);
                                out.push(Seg::Lit("\"".into()));
                            }
                            Attr::Flag(c) => out.push(Seg::Flag(c.clone(), format!(" {name}"))),
                        }
                    }
                    out.push(Seg::Lit(">".into()));
                    match body {
                        Body::Void => continue,
                        Body::Text(ps) => text_segs(ps, out),
                        Body::Nodes(ns) => self.html_of(ns, out),
                    }
                    out.push(Seg::Lit(format!("</{tag}>")));
                }
            }
        }
    }

    // ------------------------------------------------------------ the parts

    /// The parts of `now` (and `was`, the same nodes at the start of the run) inside the
    /// element at `at`: those that can change, or (`all`) every one.
    fn parts_of(&self, now: &[Node], was: &[Node], at: &[At], holder: &str, all: bool, out: &mut Vec<Part>) -> R<()> {
        if now.len() != was.len() {
            return not_built("a page whose nodes come and go other than by a keyed list");
        }
        for (place, (n, w)) in now.iter().zip(was).enumerate() {
            // (a node after a keyed list is at a place the rows decide)
            if now[..place].iter().any(|x| matches!(x, Node::Rows { .. })) {
                return not_built("a node after a keyed list among its neighbours");
            }
            match (n, w) {
                (Node::Rows { r, row, .. }, Node::Rows { row: wrow, .. }) => {
                    out.push(Part { at: at.to_vec(), name: format!("{holder}_rows"), what: PartKind::Rows { r: *r, before: place as u32, now: row.clone(), was: wrow.clone() } });
                }
                (Node::Text(n), Node::Text(w)) => {
                    let mut here = at.to_vec();
                    here.push(At::Place(place as u32));
                    if all || known(n).is_none() || known(w).is_none() {
                        out.push(Part { at: here, name: format!("{holder}_text"), what: PartKind::Text { now: n.clone(), was: w.clone() } });
                    }
                }
                (Node::El { key, name, attrs, body, .. }, Node::El { attrs: wattrs, body: wbody, .. }) => {
                    let mut here = at.to_vec();
                    here.push(match key {
                        Some(k) => At::Key(k.clone()),
                        None => At::Place(place as u32),
                    });
                    for ((an, a), (_, wa)) in attrs.iter().zip(wattrs) {
                        if all || matches!(a, Attr::Flag(_)) || matches!(a, Attr::Text(ps) if known(ps).is_none()) {
                            out.push(Part { at: here.clone(), name: format!("{name}_{an}"), what: PartKind::Attribute { name: an.clone(), now: a.clone(), was: wa.clone() } });
                        }
                    }
                    match (body, wbody) {
                        (Body::Text(n), Body::Text(w)) => {
                            if all || known(n).is_none() || known(w).is_none() {
                                out.push(Part { at: here.clone(), name: format!("{name}_text"), what: PartKind::Inside { now: n.clone(), was: w.clone() } });
                            }
                        }
                        (Body::Nodes(n), Body::Nodes(w)) => self.parts_of(n, w, &here, name, all, out)?,
                        (Body::Void, Body::Void) => {}
                        _ => return not_built("an element whose body is a text at one time and elements at another"),
                    }
                }
                _ => return not_built("a page whose nodes are of other kinds at other times"),
            }
        }
        Ok(())
    }

    /// The commands of the page's parts that changed in a run: each compared, as it was at the
    /// start of the run against now, in the page's order. Only the parts that read a value
    /// `written` are looked at.
    pub(super) fn page_parts(&self, written: &BTreeSet<usize>) -> R<Vec<TokenStream>> {
        if self.page.borrow().is_none() {
            return Ok(Vec::new());
        }
        // (a row's value this arm changed is read as it was in the row's parts)
        *self.arm_written.borrow_mut() = written.clone();
        let r = self.page_parts_of(written);
        self.arm_written.borrow_mut().clear();
        r
    }

    fn page_parts_of(&self, written: &BTreeSet<usize>) -> R<Vec<TokenStream>> {
        self.assigned.borrow_mut().clear();
        self.prelude.borrow_mut().clear();
        let now = self.page_view(Moment::Now)?;
        let prev = self.snapshot_mode.replace(true);
        let was = self.page_view(Moment::Before);
        self.snapshot_mode.set(prev);
        let was = was?;
        let mut parts = Vec::new();
        self.parts_of(&now, &was, &[], "page", false, &mut parts)?;
        let names: Vec<(usize, String)> = written.iter().map(|&k| (k, self.kept.borrow()[k].name.clone())).collect();
        let reads = |ps: &[Piece]| ps.iter().any(|p| matches!(p, Piece::Hole(ts, _) if names.iter().any(|(_, n)| reads_self(ts, n))));
        let mut code = Vec::new();
        for p in parts {
            if let PartKind::Rows { r, before, now, was } = &p.what {
                code.extend(self.rows_part(*r, &p.at, &p.name, *before, now, was, &names)?);
                continue;
            }
            let changed = match &p.what {
                PartKind::Text { now, .. } | PartKind::Inside { now, .. } => reads(now),
                PartKind::Attribute { now, .. } => match now {
                    Attr::Flag(c) => names.iter().any(|(_, n)| reads_self(c, n)),
                    Attr::Text(ps) => reads(ps),
                    Attr::On => false,
                },
                PartKind::Rows { .. } => unreachable!(),
            };
            if changed {
                code.extend(self.part_code(&p)?);
            }
        }
        Ok(self.with_prelude(code))
    }

    /// The commands of a keyed list of rows in the arm being written: a row made there is put
    /// in after every row (its key is the greatest), and in a row's own arm its parts that the
    /// arm changed are compared (a row dropped there is taken out, `arm_of`).
    #[allow(clippy::too_many_arguments)]
    fn rows_part(&self, r: usize, at: &[At], name: &str, before: u32, now: &[Node], was: &[Node], names: &[(usize, String)]) -> R<Vec<TokenStream>> {
        let Some(i) = self.arm_input.get() else { return Ok(Vec::new()) };
        let (input, map) = {
            let rb = self.rows.borrow();
            (rb[r].input, ident(&rb[r].name))
        };
        let cmds = self.page_commands();
        let step = self.page_step();
        if i == input {
            let Some(key) = self.made_key.borrow().clone() else { return not_built("a row made with no key") };
            let path = self.path_rust(at, name);
            let place = match before {
                0 => quote!(self.#map.len() as u32 - 1),
                b => {
                    let b = Literal::u32_unsuffixed(b);
                    quote!(#b + self.#map.len() as u32 - 1)
                }
            };
            let f = self.row_fn(r)?;
            let send = self.page_send(quote!(#cmds::Insertion { at, html: #f(#key, &self.#map[&#key]) }));
            return Ok(vec![quote! {
                // the newest key is the greatest: the row goes in after every row there
                let mut at = #path;
                at.push(#step::Place(#place));
                #send
            }]);
        }
        if self.inputs.borrow()[i].rows != Some(r) {
            return Ok(Vec::new());
        }
        // the row's own parts, at its key
        let mut parts = Vec::new();
        self.parts_of(now, was, at, name, false, &mut parts)?;
        let reads = |ps: &[Piece]| ps.iter().any(|p| matches!(p, Piece::Hole(ts, _) if names.iter().any(|(_, n)| reads_self(ts, n))));
        let mut code = Vec::new();
        for p in parts {
            let changed = match &p.what {
                PartKind::Text { now, .. } | PartKind::Inside { now, .. } => reads(now),
                PartKind::Attribute { now, .. } => match now {
                    Attr::Flag(c) => names.iter().any(|(_, n)| reads_self(c, n)),
                    Attr::Text(ps) => reads(ps),
                    Attr::On => false,
                },
                PartKind::Rows { .. } => return not_built("a keyed list inside a row"),
            };
            if changed {
                code.extend(self.part_code(&p)?);
            }
        }
        Ok(code)
    }

    /// The command that takes the row keyed `k` of `r` out of the page, where the page shows
    /// those rows.
    pub(super) fn row_removal(&self, r: usize) -> R<Option<TokenStream>> {
        if self.page.borrow().is_none() {
            return Ok(None);
        }
        let now = self.page_view(Moment::Now)?;
        let mut parts = Vec::new();
        self.parts_of(&now, &now, &[], "page", true, &mut parts)?;
        let Some(p) = parts.iter().find(|p| matches!(p.what, PartKind::Rows { r: x, .. } if x == r)) else { return Ok(None) };
        let mut at = p.at.clone();
        at.push(At::Key(vec![Piece::Hole(quote!(k), Ty::Index)]));
        let path = self.path_rust(&at, &p.name);
        let cmds = self.page_commands();
        Ok(Some(self.page_send(quote!(#cmds::Removal { at: #path }))))
    }

    /// The function that writes a row of `r` as the browser is sent it (`row_html(k, row)`),
    /// made once.
    fn row_fn(&self, r: usize) -> R<Ident> {
        let ty_name = self.rows.borrow()[r].ty_name.clone();
        let f = format_ident!("{}_html", snake(&ty_name));
        if self.page_fns.borrow().iter().any(|(n, _)| *n == f) {
            return Ok(f);
        }
        let now = self.page_view(Moment::Now)?;
        let mut parts = Vec::new();
        self.parts_of(&now, &now, &[], "page", true, &mut parts)?;
        let Some(PartKind::Rows { now: row, .. }) = parts.into_iter().map(|p| p.what).find(|w| matches!(w, PartKind::Rows { r: x, .. } if *x == r)) else {
            return not_built("a row the page does not show");
        };
        let mut segs = Vec::new();
        self.html_of(&row, &mut segs);
        let krate = self.page_crate();
        let body = one_format(&segs, &krate);
        let kt = self.rust_ty(&self.row_key_ty(r)?);
        let st = format_ident!("{}", ty_name);
        let row_id = if mentions(&body, "row") { format_ident!("row") } else { format_ident!("_row") };
        let doc = format!("A row of `{}` as the browser is sent it: known by its key, its elements by their paths.", self.rows.borrow()[r].name.replace('_', "."));
        self.page_fns.borrow_mut().push((f.clone(), quote! {
            #[doc = #doc]
            fn #f(k: #kt, #row_id: &#st) -> String {
                #body
            }
        }));
        Ok(f)
    }

    /// The path of a part as Rust: a `const` where it is only places, named for the part.
    fn path_rust(&self, at: &[At], name: &str) -> TokenStream {
        let step = self.page_step();
        if at.iter().all(|s| matches!(s, At::Place(_))) {
            let id = self.page_const(name, at.len(), at);
            return quote!(#id.to_vec());
        }
        let steps = at.iter().map(|s| match s {
            At::Place(n) => {
                let l = Literal::u32_unsuffixed(*n);
                quote!(#step::Place(#l))
            }
            At::Key(k) => {
                let k = key_rust(k);
                quote!(#step::Key(#k))
            }
        });
        quote!(vec![#(#steps),*])
    }

    /// The type of a step of a command's path: the host crate's.
    fn page_step(&self) -> TokenStream {
        let krate = self.page_crate();
        quote!(#krate::patch::Step)
    }

    fn page_crate(&self) -> TokenStream {
        let h = self.page.borrow().as_ref().map(|p| p.host).unwrap_or(0);
        let rust = &self.m.hosts[h].rust;
        let krate = rust.rsplit_once("::").map_or(rust.as_str(), |(c, _)| c);
        syn::parse_str::<syn::Path>(krate).map(|p| quote!(#p)).unwrap_or_else(|_| quote!(graph_html))
    }

    fn page_commands(&self) -> TokenStream {
        let h = self.page.borrow().as_ref().map(|p| p.host).unwrap_or(0);
        syn::parse_str::<syn::Path>(&self.m.hosts[h].commands).map(|p| quote!(#p)).unwrap_or_else(|_| quote!(()))
    }

    /// The `const` of a path of places, one per path (named for what is there).
    fn page_const(&self, name: &str, len: usize, at: &[At]) -> Ident {
        let step = self.page_step();
        let steps: Vec<TokenStream> = at
            .iter()
            .map(|s| match s {
                At::Place(n) => {
                    let l = Literal::u32_unsuffixed(*n);
                    quote!(#step::Place(#l))
                }
                At::Key(_) => unreachable!(),
            })
            .collect();
        let value = quote!([#(#steps),*]);
        let text = value.to_string();
        if let Some((c, ..)) = self.consts.borrow().iter().find(|(_, _, v, _)| v.to_string() == text) {
            return c.clone();
        }
        let base = name.to_uppercase();
        let mut id = format_ident!("{}", base);
        let mut j = 2;
        while self.consts.borrow().iter().any(|(c, ..)| *c == id) {
            id = format_ident!("{}_{}", base, j as usize);
            j += 1;
        }
        let l = Literal::usize_unsuffixed(len);
        let doc = match name {
            "page" => "Where the page goes in the place it is shown in.".to_string(),
            n => format!("Where `{}` is on the page.", n.replace('_', ".")),
        };
        self.consts.borrow_mut().push((id.clone(), quote!([#step; #l]), value, doc));
        id
    }

    /// The sink of the page's host, and a command sent to it.
    fn page_send(&self, command: TokenStream) -> TokenStream {
        let h = self.page.borrow().as_ref().map(|p| p.host).unwrap_or(0);
        self.hosts_used.borrow_mut().insert(h);
        let sink = ident(self.m.hosts[h].name);
        quote!(#sink(&[], #command);)
    }

    /// The commands of one part, worked out at run time.
    fn part_code(&self, p: &Part) -> R<Vec<TokenStream>> {
        let cmds = self.page_commands();
        let krate = self.page_crate();
        let step = self.page_step();
        let mut code = Vec::new();
        match &p.what {
            PartKind::Text { now, was } | PartKind::Inside { now, was } => {
                let inside = matches!(p.what, PartKind::Inside { .. });
                let at = if inside {
                    let mut a = p.at.clone();
                    a.push(At::Place(0));
                    a
                } else {
                    p.at.clone()
                };
                let path = self.path_rust(&at, &p.name);
                let text_now = text_rust(now);
                // one number among known texts: the text changed exactly when the number did
                let one_number = |ps: &[Piece]| -> Option<(String, TokenStream)> {
                    let holes: Vec<&Piece> = ps.iter().filter(|x| matches!(x, Piece::Hole(..))).collect();
                    match holes.as_slice() {
                        [Piece::Hole(ts, Ty::I32 | Ty::I64)] => Some((ps.iter().map(|x| match x { Piece::Lit(t) => t.clone(), Piece::Hole(..) => "{}".into() }).collect(), ts.clone())),
                        _ => None,
                    }
                };
                if let (Some((shape_now, n)), Some((shape_was, w))) = (one_number(now), one_number(was)) {
                    if shape_now == shape_was {
                        let set = self.page_send(quote!(#cmds::TextChange { at: #path, text: #text_now }));
                        code.push(quote!(if #n != #w { #set }));
                        return Ok(code);
                    }
                }
                let text_was = text_ref(was);
                // one text read in place: compared where it is, cloned only into what is sent
                if let Some(t) = one_text(now) {
                    let set = self.page_send(quote!(#cmds::TextChange { at: #path, text: #t.clone() }));
                    if may_be_empty(now) || may_be_empty(was) {
                        let insert = self.page_send(quote!(#cmds::Insertion { at: #path, html: #krate::patch::Escaped(&#t).to_string() }));
                        let remove = self.page_send(quote!(#cmds::Removal { at: #path }));
                        code.push(quote! {
                            if #t != #text_was {
                                if #text_was.is_empty() {
                                    #insert
                                } else if #t.is_empty() {
                                    #remove
                                } else {
                                    #set
                                }
                            }
                        });
                    } else {
                        code.push(quote!(if #t != #text_was { #set }));
                    }
                    return Ok(code);
                }
                let set = self.page_send(quote!(#cmds::TextChange { at: #path, text }));
                if may_be_empty(now) || may_be_empty(was) {
                    // an empty text is no node: it is put in, or taken out
                    let insert = self.page_send(quote!(#cmds::Insertion { at: #path, html: #krate::patch::Escaped(&text).to_string() }));
                    let remove = self.page_send(quote!(#cmds::Removal { at: #path }));
                    code.push(quote! {
                        let text = #text_now;
                        if text != #text_was {
                            if #text_was.is_empty() {
                                #insert
                            } else if text.is_empty() {
                                #remove
                            } else {
                                #set
                            }
                        }
                    });
                } else {
                    code.push(quote! {
                        let text = #text_now;
                        if text != #text_was {
                            #set
                        }
                    });
                }
            }
            PartKind::Attribute { name, now, was } => {
                let path = self.path_rust(&p.at, &p.name);
                match (now, was) {
                    (Attr::Flag(n), Attr::Flag(w)) => {
                        let set = self.page_send(quote!(#cmds::AttributeChange { at: #path, name: #name.to_string(), value: if #n { #krate::patch::Value::On } else { #krate::patch::Value::Off } }));
                        // (a flag flipped in this arm changed: it is not compared)
                        if w.to_string() == quote!(!#n).to_string() {
                            code.push(set);
                        } else {
                            code.push(quote!(if #n != #w { #set }));
                        }
                    }
                    (Attr::Text(n), Attr::Text(w)) => {
                        let tn = text_rust(n);
                        let tw = text_ref(w);
                        let set = self.page_send(quote!(#cmds::AttributeChange { at: #path, name: #name.to_string(), value: #krate::patch::Value::Text(text) }));
                        code.push(quote!({ let text = #tn; if text != #tw { #set } }));
                    }
                    _ => return not_built("an attribute that is a text at one time and a flag at another"),
                }
            }
            PartKind::Rows { .. } => return not_built("a keyed list compared as one part"),
        }
        let _ = step;
        Ok(code)
    }

    /// What the page sends before any event: the page whole (its first look), and after the
    /// other handlers' first looks, the commands of each part they changed, all known.
    pub(super) fn page_first(&self, before_looks: bool) -> R<()> {
        if self.page.borrow().is_none() {
            return Ok(());
        }
        let first = self.page_view(Moment::Init)?;
        if before_looks {
            let mut segs = Vec::new();
            self.html_of(&first, &mut segs);
            let html = known_segs(&segs).ok_or(()).or_else(|_| not_built("a page whose first look is worked out at run time"))?;
            let c = format_ident!("FIRST_PAGE");
            if !self.consts.borrow().iter().any(|(x, ..)| *x == c) {
                self.consts.borrow_mut().push((c.clone(), quote!(&str), quote!(#html), "The page at the start, as the browser is sent it.".into()));
            }
            let cmds = self.page_commands();
            let at = self.path_rust(&[At::Place(0)], "page");
            let send = self.page_send(quote!(#cmds::Insertion { at: #at, html: #c.to_string() }));
            self.static_out.borrow_mut().push(send);
            return Ok(());
        }
        // after the first looks: what is kept is as they left it
        let now = self.page_view(Moment::Now)?;
        let mut parts = Vec::new();
        self.parts_of(&now, &first, &[], "page", true, &mut parts)?;
        let cmds = self.page_commands();
        let krate = self.page_crate();
        for p in parts {
            match &p.what {
                PartKind::Text { now, was } | PartKind::Inside { now, was } => {
                    let (Some(n), Some(w)) = (known(now), known(was)) else { return not_built("a first look worked out at run time") };
                    if n == w {
                        continue;
                    }
                    let mut at = p.at.clone();
                    if matches!(p.what, PartKind::Inside { .. }) {
                        at.push(At::Place(0));
                    }
                    let path = self.path_rust(&at, &p.name);
                    let command = if w.is_empty() {
                        let html = escaped(&n);
                        quote!(#cmds::Insertion { at: #path, html: #html.to_string() })
                    } else if n.is_empty() {
                        quote!(#cmds::Removal { at: #path })
                    } else {
                        quote!(#cmds::TextChange { at: #path, text: #n.to_string() })
                    };
                    let send = self.page_send(command);
                    self.static_out.borrow_mut().push(send);
                }
                PartKind::Attribute { name, now, was } => {
                    let value = |a: &Attr| -> Option<Option<String>> {
                        match a {
                            Attr::On => Some(None),
                            Attr::Text(ps) => known(ps).map(Some),
                            Attr::Flag(_) => None,
                        }
                    };
                    let (Some(n), Some(w)) = (value(now), value(was)) else { return not_built("a first look worked out at run time") };
                    if n == w {
                        continue;
                    }
                    let path = self.path_rust(&p.at, &p.name);
                    let v = match n {
                        None => quote!(#krate::patch::Value::On),
                        Some(t) => quote!(#krate::patch::Value::Text(#t.to_string())),
                    };
                    let send = self.page_send(quote!(#cmds::AttributeChange { at: #path, name: #name.to_string(), value: #v }));
                    self.static_out.borrow_mut().push(send);
                }
                // (no row is made before any event)
                PartKind::Rows { .. } => {}
            }
        }
        Ok(())
    }

    /// The arm of a browser that connects: the page as it is now, to it alone.
    pub(super) fn page_connect(&self) -> R<Vec<TokenStream>> {
        let cmds = self.page_commands();
        let at = self.path_rust(&[At::Place(0)], "page");
        self.page_html_fn()?;
        Ok(vec![self.page_send(quote!(#cmds::Insertion { at: #at, html: self.page_html() }))])
    }

    /// `page_html`: the page as it is now, one `format!` of the texts known and the values.
    fn page_html_fn(&self) -> R<()> {
        let now = self.page_view(Moment::Now)?;
        let mut segs = Vec::new();
        self.html_of(&now, &mut segs);
        let krate = self.page_crate();
        let mut fns = Vec::new();
        for x in &segs {
            if let Seg::Rows(r) = x {
                fns.push((*r, self.row_fn(*r)?));
            }
        }
        let rows = |r: usize| (ident(&self.rows.borrow()[r].name), fns.iter().find(|(x, _)| *x == r).map(|(_, f)| f.clone()).unwrap());
        let body = segs_rust(&segs, &krate, &rows);
        let f = quote! {
            #[doc = "The page as it is now, as a browser that connects is sent it."]
            fn page_html(&self) -> String {
                #body
            }
        };
        let mut methods = self.methods.borrow_mut();
        methods.clear();
        methods.push(f);
        Ok(())
    }
}

/// A piece of the page's HTML: known, a value at run time, a flag's attribute written when
/// it is `true`, or the rows of a keyed list.
enum Seg {
    Lit(String),
    Hole(TokenStream, Ty),
    Flag(TokenStream, String),
    Rows(usize),
}

fn text_segs(ps: &[Piece], out: &mut Vec<Seg>) {
    for p in ps {
        match p {
            Piece::Lit(t) => out.push(Seg::Lit(escaped(t))),
            Piece::Hole(ts, ty) => out.push(Seg::Hole(ts.clone(), ty.clone())),
        }
    }
}

fn known_segs(segs: &[Seg]) -> Option<String> {
    let mut s = String::new();
    for x in segs {
        match x {
            Seg::Lit(t) => s.push_str(t),
            _ => return None,
        }
    }
    Some(s)
}

/// The HTML of `segs` as one `format!` (a literal when everything is known); with a keyed
/// list's rows, the text before them, each row as its function writes it (`rows` gives the
/// map and the function), and the text after.
fn segs_rust(segs: &[Seg], krate: &TokenStream, rows: &dyn Fn(usize) -> (Ident, Ident)) -> TokenStream {
    if !segs.iter().any(|x| matches!(x, Seg::Rows(_))) {
        return one_format(segs, krate);
    }
    let mut code = Vec::new();
    let mut first = true;
    for (n, chunk) in segs.split(|x| matches!(x, Seg::Rows(_))).enumerate() {
        if n > 0 {
            let at = segs.iter().filter(|x| matches!(x, Seg::Rows(_))).nth(n - 1);
            let Some(Seg::Rows(r)) = at else { unreachable!() };
            let (map, f) = rows(*r);
            if first {
                code.push(quote!(let mut html = String::new();));
                first = false;
            }
            code.push(quote!(for (&k, row) in &self.#map { html.push_str(&#f(k, row)); }));
        }
        if chunk.is_empty() {
            continue;
        }
        let text = one_format(chunk, krate);
        if first {
            code.push(quote!(let mut html = #text;));
            first = false;
        } else {
            match known_segs(chunk) {
                Some(t) => code.push(quote!(html.push_str(#t);)),
                None => code.push(quote!(html.push_str(&#text);)),
            }
        }
    }
    quote!(#(#code)* html)
}

/// The HTML of `segs` (no rows) as one `format!`, a literal when everything is known.
fn one_format(segs: &[Seg], krate: &TokenStream) -> TokenStream {
    let mut text = String::new();
    let mut args = Vec::new();
    for x in segs {
        match x {
            Seg::Lit(t) => text.push_str(&t.replace('{', "{{").replace('}', "}}")),
            Seg::Hole(ts, Ty::Str) => {
                text.push_str("{}");
                args.push(quote!(#krate::patch::Escaped(&#ts)));
            }
            Seg::Hole(ts, _) => {
                text.push_str("{}");
                args.push(ts.clone());
            }
            Seg::Flag(c, attr) => {
                text.push_str("{}");
                args.push(quote!(if #c { #attr } else { "" }));
            }
            Seg::Rows(_) => unreachable!(),
        }
    }
    let l = Literal::string(&text);
    if args.is_empty() {
        quote!(#l.to_string())
    } else {
        quote!(format!(#l, #(#args),*))
    }
}

/// A key as Rust, owned: a text, or a value written as one (`k.to_string()`).
fn key_rust(ps: &[Piece]) -> TokenStream {
    let ps2: Vec<&Piece> = ps.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).collect();
    match ps2.as_slice() {
        [Piece::Hole(ts, Ty::Str)] => quote!(#ts.clone()),
        [Piece::Hole(ts, _)] => quote!(#ts.to_string()),
        _ => text_rust(ps),
    }
}

/// A text as Rust, owned.
fn text_rust(ps: &[Piece]) -> TokenStream {
    let ps: Vec<&Piece> = ps.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).collect();
    match ps.as_slice() {
        [] => quote!(String::new()),
        [Piece::Hole(ts, Ty::Str)] => quote!(#ts.clone()),
        _ => {
            let mut text = String::new();
            let mut args = Vec::new();
            for p in ps {
                match p {
                    Piece::Lit(t) => text.push_str(&t.replace('{', "{{").replace('}', "}}")),
                    Piece::Hole(ts, _) => {
                        text.push_str("{}");
                        args.push(ts.clone());
                    }
                }
            }
            let l = Literal::string(&text);
            if args.is_empty() {
                quote!(#l.to_string())
            } else {
                quote!(format!(#l, #(#args),*))
            }
        }
    }
}

/// The one text value `ps` is, when it is one.
fn one_text(ps: &[Piece]) -> Option<TokenStream> {
    let ps: Vec<&Piece> = ps.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).collect();
    match ps.as_slice() {
        [Piece::Hole(ts, Ty::Str)] => Some(ts.clone()),
        _ => None,
    }
}

/// A text as Rust, to compare with: a value read in place where it is one.
fn text_ref(ps: &[Piece]) -> TokenStream {
    let ps2: Vec<&Piece> = ps.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).collect();
    match ps2.as_slice() {
        [Piece::Hole(ts, Ty::Str)] => ts.clone(),
        [] => quote!(""),
        _ => text_rust(ps),
    }
}

/// Whether `ts` reads the field `name` of `self` (`self.name`).
fn reads_self(ts: &TokenStream, name: &str) -> bool {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    for w in v.windows(3) {
        if let (TokenTree::Ident(a), TokenTree::Punct(p), TokenTree::Ident(b)) = (&w[0], &w[1], &w[2]) {
            if a == "self" && p.as_char() == '.' && b == name {
                return true;
            }
        }
    }
    v.iter().any(|t| match t {
        TokenTree::Group(g) => reads_self(&g.stream(), name),
        _ => false,
    }) || v.iter().any(|t| matches!(t, TokenTree::Ident(i) if i == name))
}
