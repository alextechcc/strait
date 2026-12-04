//! The page (`html.graph`'s `BrowserPage`) as Rust: the README's rules P1–P8 (targets
//! `events/watching.rs`, `events/page.rs`).
//!
//! A `BrowserPage` is an `EventHandler` that watches each part of its view (`parts`: a
//! `Changed` with `watched` narrowed for each text, attribute and keyed list) and sends the browser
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
//!   arms, at paths that hold its key (P6–P8);
//! - what is inside an element every node of which is known by a key, and some of which come and
//!   go (a node a `match` chooses, rows a test chosen at run time keeps), is one part (README
//!   T4): its method compares what it shows from what it is worked out from as it was (kept at
//!   the start of each arm that can change it) with what it shows now, in `Diff`'s order.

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
    /// A keyed list (`KeyedRows`) of things made while running (`rows`): each row's view,
    /// known by its key (`k`), none before any event; with `test`, only the rows it holds for
    /// (read as `row`), a test chosen at run time (`match filter { … }`).
    Rows { r: usize, row: Vec<Node>, empty: bool, test: Option<TokenStream> },
    /// Finished HTML (`{ content_type: "text/html", html: … }`), known when compiling: written as
    /// it is.
    Html(String),
    /// Nodes a `match` chooses at run time (`..match todos.values.len { 0 => [p], _ => [list,
    /// foot] }`): the value matched, and each arm's pattern and nodes.
    Choice { scrut: TokenStream, arms: Vec<(TokenStream, Vec<Node>)> },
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
    /// What is inside the element at the part's path, watched as one part (every node there is
    /// known by a key) whose nodes come and go (a choice, rows a test keeps): compared as the
    /// page's `Diff` changes it (README T3, `region_fn`).
    Region { now: Vec<Node> },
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

/// `html.graph`'s `attr_name`: `_` is `-`.
fn attr_name(field: &str) -> String {
    field.replace('_', "-")
}

/// `html.graph`'s `AriaName`: an ARIA attribute, whose `Bool` is written as a text.
fn aria(field: &str) -> bool {
    field.starts_with("aria_") || field.starts_with("aria-")
}

/// `html.graph`'s table of the attributes HTML knows (`html_attributes`), as the program has
/// it: each name, with the elements it is on (`None` for every element).
pub(super) struct Attrs {
    names: BTreeMap<String, Option<Vec<String>>>,
}

impl Attrs {
    /// `html.graph`'s `is_attribute`: whether the field `field` of an element of the kind
    /// `tag` is an attribute: one HTML's patterns name (`PatternName`, `data_…`, `aria_…`), or
    /// one the table knows for every element or for this one.
    fn is_attr(&self, tag: &str, field: &str) -> bool {
        let pattern = ["data_", "data-", "aria_", "aria-"].iter().any(|p| field.starts_with(p));
        pattern
            || match self.names.get(field) {
                Some(None) => true,
                Some(Some(tags)) => tags.iter().any(|t| t == tag),
                None => false,
            }
    }
}

/// A list of class names, each a known text or one `match`'s choice of known texts (the same
/// `match` for each, flattened as `flat_cases` does), as that choice of the names joined with a
/// space between each two, the empty ones left out (`html.graph`'s `spaced_tokens`).
fn tokens_choice<'a>(items: &[V<'a>]) -> Option<Cases<'a>> {
    let flat: Vec<V<'a>> = items
        .iter()
        .map(|v| match v {
            V::Cases(c) => flat_cases(Cases { scrut: c.scrut.clone(), arms: c.arms.clone(), bind: c.bind.clone() }),
            other => other.clone(),
        })
        .collect();
    let mut chosen = flat.iter().filter_map(|v| match v {
        V::Cases(c) => Some(c.clone()),
        _ => None,
    });
    let first = chosen.next()?;
    let scrut = first.scrut.to_string();
    let texts = |c: &Cases<'a>| c.arms.iter().all(|(_, x)| matches!(x, V::Text(_)));
    if !texts(&first) || !chosen.all(|c| c.scrut.to_string() == scrut && c.arms.len() == first.arms.len() && texts(&c)) {
        return None;
    }
    if !flat.iter().all(|v| matches!(v, V::Text(_) | V::Cases(_))) {
        return None;
    }
    let arms = first
        .arms
        .iter()
        .enumerate()
        .map(|(n, (p, _))| {
            let words: Vec<&str> = flat
                .iter()
                .filter_map(|v| match v {
                    V::Text(t) => Some(t.as_ref()),
                    V::Cases(c) => match &c.arms[n].1 {
                        V::Text(t) => Some(t.as_ref()),
                        _ => None,
                    },
                    _ => None,
                })
                .filter(|t| !t.is_empty())
                .collect();
            (p.clone(), V::Text(words.join(" ").into()))
        })
        .collect();
    Some(Cases { scrut: first.scrut.clone(), arms, bind: first.bind.clone() })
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
                ast::Entry::Statement(s) if s.left.as_name().is_some_and(|n| n.name == "events") => match &s.right.kind {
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

    /// `html.graph`'s table of the attributes HTML knows (`html_attributes`), read from the
    /// program as the library writes it.
    fn not_attr(&self) -> R<Attrs> {
        let mut names = BTreeMap::new();
        if let Some((sts, is_lib)) = self.m.defs("html_attributes", true) {
            let env = if is_lib { Env::lib() } else { Env::default() };
            let table = self.make_obj(&sts[0].right, &env, vec!["html_attributes".to_string()], vec![false])?;
            for name in table.names() {
                let on = match self.field(&table, name)? {
                    V::Obj(entry) if entry.has("on") => match self.field(&entry, "on")? {
                        V::List(tags) => Some(tags.iter().filter_map(|t| match t {
                            V::Text(t) => Some(t.to_string()),
                            _ => None,
                        }).collect()),
                        _ => return not_built("an attribute of the table whose elements are no list of texts"),
                    },
                    _ => None,
                };
                names.insert(name.to_string(), on);
            }
        }
        Ok(Attrs { names })
    }

    /// The view of the page at moment `m`, as nodes.
    fn page_view(&self, m: Moment<'a>) -> R<Vec<Node>> {
        let page = self.page.borrow().as_ref().map(|p| p.obj.clone()).unwrap();
        let not_attr = self.not_attr()?;
        self.at(m, || {
            let v = self.field(&page, "inner")?;
            let mut out = Vec::new();
            self.nodes_of(&v, &not_attr, &mut out, 0)?;
            Ok(out)
        })
    }

    /// The nodes of a value a `body` holds (`html.graph`'s `nodes_of`): texts side by side
    /// are one, an empty text is none.
    fn nodes_of(&self, v: &V<'a>, not_attr: &Attrs, out: &mut Vec<Node>, depth: usize) -> R<()> {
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
            // nodes a `match` chooses: each arm's (a choice of texts is a text)
            V::Cases(c) if c.arms.iter().any(|(_, x)| matches!(x, V::List(_) | V::Obj(_))) => {
                let mut arms = Vec::new();
                for (p, x) in &c.arms {
                    let mut nodes = Vec::new();
                    self.nodes_of(x, not_attr, &mut nodes, depth + 1)?;
                    arms.push((strip_binding(p), nodes));
                }
                out.push(Node::Choice { scrut: c.scrut.clone(), arms });
            }
            V::Rust(_) | V::Cases(_) => text(out, self.text_pieces(v)?),
            V::List(l) => {
                for x in l.iter() {
                    self.nodes_of(x, not_attr, out, depth + 1)?;
                }
            }
            // a keyed list (`KeyedRows`), as the host reads one: its rows
            V::Obj(o) if o.has("rows") && o.has("shown") => out.push(self.keyed_rows(o, not_attr, depth)?),
            V::Obj(o) if o.has("element") => out.push(self.element(o, not_attr, depth)?),
            // finished HTML, written as it is
            V::Obj(o) if o.has("html") && o.has("content_type") => match self.field(o, "html")? {
                V::Text(t) => out.push(Node::Html(t.to_string())),
                _ => return not_built("finished HTML worked out at run time in a page"),
            },
            other => return not_built(format!("{} in a page", other.describe())),
        }
        Ok(())
    }

    /// A keyed list of things made while running, shown by the page: the rows' view with the
    /// key of a row (`k`), and `row` for the row. Every row there is shown: the test that keeps
    /// some (`[pair for pair: [_, { deleted: false }] in rows.pairs]`) fits every row the map
    /// holds (a row whose flag is set is dropped, `find_drops`).
    fn keyed_rows(&self, o: &Rc<Obj<'a>>, not_attr: &Attrs, depth: usize) -> R<Node> {
        let V::Obj(map) = self.field(o, "rows")? else { return not_built("a keyed list whose rows are no map") };
        let (r, test, shown) = match self.field(&map, "pairs")? {
            V::Rows(r, test) => (r, test, None),
            // the rows a test chosen at run time keeps
            V::RowsShown(r, t) => (r, None, Some((*t).clone())),
            _ => return not_built("a keyed list of rows that are not made while running"),
        };
        let template = self.rows.borrow()[r].template.clone();
        let shown = match shown {
            Some(t) => Some(self.rows_test_fn(&map, &t, r)?),
            None => None,
        };
        match test {
            None if shown.is_some() => {}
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
        // (the row is the element it narrows)
        let mut row = Vec::new();
        let r2 = self.nodes_of(&V::Obj(template.clone()), not_attr, &mut row, depth + 1);
        self.page_row.set(outer);
        r2?;
        // the row's view is known by the row's key
        match row.as_mut_slice() {
            [Node::El { key, .. }] => *key = Some(vec![Piece::Hole(quote!(k), Ty::Index)]),
            _ => return not_built("a row that is no one element"),
        }
        Ok(Node::Rows { r, row, empty, test: shown })
    }

    /// The test that keeps the rows of `r` a keyed list shows (`match filter { "active" =>
    /// !row.done, … }`, chosen at run time): a `const fn` of the values of the program it reads
    /// and the row, made once and named for the list (`visible(self.todomvc_filter, row)`).
    fn rows_test_fn(&self, map: &Rc<Obj<'a>>, t: &TokenStream, r: usize) -> R<TokenStream> {
        if !matches!(self.moment(), Moment::Now) {
            return Ok(t.clone());
        }
        // (`self.x` read: each a value given)
        fn reads(ts: &TokenStream, out: &mut Vec<String>) {
            let v: Vec<TokenTree> = ts.clone().into_iter().collect();
            for (n, t) in v.iter().enumerate() {
                match t {
                    TokenTree::Ident(s) if s == "self" => {
                        if let (Some(TokenTree::Punct(d)), Some(TokenTree::Ident(x))) = (v.get(n + 1), v.get(n + 2)) {
                            let call = matches!(v.get(n + 3), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis) || matches!(v.get(n + 3), Some(TokenTree::Punct(p)) if p.as_char() == '.');
                            if d.as_char() == '.' && !call && !out.contains(&x.to_string()) {
                                out.push(x.to_string());
                            }
                        }
                    }
                    TokenTree::Group(g) => reads(&g.stream(), out),
                    _ => {}
                }
            }
        }
        let mut xs = Vec::new();
        reads(t, &mut xs);
        let mut params = Vec::new();
        let mut args = Vec::new();
        let mut body = t.clone();
        for x in &xs {
            let (ty, copy) = self.app_field(x)?;
            if !copy {
                return Ok(t.clone());
            }
            let id = ident(x);
            params.push(quote!(#id: #ty));
            args.push(quote!(self.#id));
            body = lists::replace_run(body, &quote!(self.#id).into_iter().collect::<Vec<_>>(), &quote!(#id));
        }
        if mentions(&body, "self") {
            return Ok(t.clone());
        }
        let name = map.path.last().cloned().unwrap_or_else(|| "shown".into());
        let Ok(f) = syn::parse_str::<Ident>(&name) else { return Ok(t.clone()) };
        if !self.page_fns.borrow().iter().any(|(x, _)| *x == f) {
            let st = format_ident!("{}", self.rows.borrow()[r].ty_name);
            let doc = format!("Whether `{}` holds a row of `{}`.", map.path.join("."), self.rows.borrow()[r].name.replace('_', "."));
            self.page_fns.borrow_mut().push((f.clone(), quote! {
                #[doc = #doc]
                const fn #f(#(#params,)* row: &#st) -> bool {
                    #body
                }
            }));
        }
        Ok(quote!(#f(#(#args,)* row)))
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
            // a choice (nested or not) of known texts, none empty and none to escape: the text it
            // chooses, lent
            V::Cases(_) if texts_choice(v).is_some() => Ok(vec![Piece::Hole(texts_choice(v).unwrap(), Ty::StrRef)]),
            V::Cases(_) => {
                let ts = self.to_rust(v, &Ty::Str)?;
                Ok(vec![Piece::Hole(ts, Ty::Str)])
            }
            other => not_built(format!("{} as a text of a page", other.describe())),
        }
    }

    /// A choice of more than two known texts an element in a row has (`class: match editing {
    /// true => …, false => match done { … } }`), which the row's HTML writes and its changes
    /// compare and send: a `const fn` of the row, made once, named for the element (the row's
    /// own: the row's type) and the attribute (`todo_class(row)`).
    fn row_choice(&self, o: &Rc<Obj<'a>>, attr: &str, ps: Vec<Piece>) -> R<Vec<Piece>> {
        let Some(r) = self.page_row.get() else { return Ok(ps) };
        let [Piece::Hole(ts, Ty::StrRef)] = ps.as_slice() else { return Ok(ps) };
        fn texts(ts: &TokenStream) -> usize {
            ts.clone().into_iter().map(|t| match t {
                TokenTree::Literal(l) if l.to_string().starts_with('"') => 1,
                TokenTree::Group(g) => texts(&g.stream()),
                _ => 0,
            }).sum()
        }
        if !matches!(self.moment(), Moment::Now) || texts(ts) < 3 || mentions(ts, "self") || !mentions(ts, "row") || mentions(ts, "k") {
            return Ok(ps);
        }
        let (tpath, ty_name) = {
            let rb = self.rows.borrow();
            (rb[r].template.path.len(), rb[r].ty_name.clone())
        };
        let base = if o.path.len() <= tpath + 1 { snake(&ty_name) } else { name_of(o) };
        // (a quoted name may hold what no Rust name does: `"data-row"`)
        let attr_part: String = attr.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let f = format_ident!("{}_{}", base, attr_part);
        if !self.page_fns.borrow().iter().any(|(x, _)| *x == f) {
            let st = format_ident!("{}", ty_name);
            let doc = format!("`{}` of a row of `{}`.", attr_name(attr), self.rows.borrow()[r].name.replace('_', "."));
            self.page_fns.borrow_mut().push((f.clone(), quote! {
                #[doc = #doc]
                const fn #f(row: &#st) -> &'static str {
                    #ts
                }
            }));
        }
        Ok(vec![Piece::Hole(quote!(#f(row)), Ty::StrRef)])
    }

    /// An element, as the browser's host writes it.
    fn element(&self, o: &Rc<Obj<'a>>, not_attr: &Attrs, depth: usize) -> R<Node> {
        let V::Text(tag) = self.field(o, "element")? else { return not_built("an element whose kind is worked out at run time") };
        // (in a row, the path of its id holds the row's key: `todos.rows.11.done_box`)
        let address = match self.page_row.get() {
            Some(r) => {
                let at = self.rows.borrow()[r].template.path.len();
                if o.path.len() > at && o.path[..at] == self.rows.borrow()[r].template.path[..] {
                    vec![Piece::Lit(format!("{}.", o.path[..at].join("."))), Piece::Hole(quote!(k), Ty::Index), Piece::Lit(format!(".{}", o.path[at..].join(".")))]
                } else if o.path[..] == self.rows.borrow()[r].template.path[..] {
                    // (the row itself, an element that takes events: its key is its place)
                    vec![Piece::Lit(format!("{}.", o.path.join("."))), Piece::Hole(quote!(k), Ty::Index)]
                } else {
                    vec![Piece::Lit(o.path.join("."))]
                }
            }
            None => vec![Piece::Lit(o.path.join("."))],
        };
        let mut attrs = Vec::new();
        // (in the order of their names, as `html.graph`'s walk of the element's fields: the
        // attributes the table names for it (`is_attribute`); an element that hears is
        // written with its address where `events` is; then those of its `x_attrs`)
        let mut names = o.names();
        names.sort_unstable();
        for f in names {
            // (its entries are no attributes: `x_attrs` holds those, below)
            if graph_syntax::book::is_entry_member(f) {
                continue;
            }
            // an element that hears is written with its address
            if f == "events" {
                if o.own_id {
                    attrs.push(("data-at".to_string(), Attr::Text(address.clone())));
                }
                continue;
            }
            // (an `id` of the language is the value's identity, written as its address: no
            // attribute)
            if !not_attr.is_attr(&tag, f) || f == "id" && o.own_id {
                continue;
            }
            if let Some(value) = self.attr_value(o, f, self.field(o, f)?)? {
                attrs.push((attr_name(f), value));
            }
        }
        if o.has("x_attrs") {
            let V::Obj(more) = self.field(o, "x_attrs")? else { return not_built("`x_attrs` that is no struct") };
            let mut names = more.names();
            names.sort_unstable();
            // (its entries, each at the attribute's name: OPEN_QUESTIONS 159)
            for f in names {
                let Some(graph_syntax::book::EntryKey::Text(name)) = graph_syntax::book::entry_key(f) else { continue };
                if let Some(value) = self.attr_value(&more, f, self.field(&more, f)?)? {
                    attrs.push((attr_name(name), value));
                }
            }
        }
        let key = if o.has("key") {
            match self.field(o, "key")? {
                V::Text(t) => Some(vec![Piece::Lit(t.to_string())]),
                V::Int(n, _) => Some(vec![Piece::Lit(n.to_string())]),
                _ => return not_built("an element whose key is worked out at run time"),
            }
        } else if o.own_id {
            Some(address)
        } else if let (true, Ok(V::Text(t))) = (o.has("id"), self.field(o, "id")) {
            Some(vec![Piece::Lit(t.to_string())])
        } else {
            None
        };
        let region_path = o.path.join(".");
        let body = if VOID.contains(&tag.as_ref()) {
            Body::Void
        } else if matches!(self.moment(), Moment::Before) && self.region_paths.borrow().contains(&region_path) {
            // (what is inside a part whose nodes come and go is compared from what it reads as it
            // was, `region_fn`: not worked out as it was here)
            Body::Nodes(Vec::new())
        } else if o.has("inner") {
            let b = self.field(o, "inner")?;
            let mut nodes = Vec::new();
            self.nodes_of(&b, not_attr, &mut nodes, depth + 1)?;
            if region(&nodes) {
                self.region_paths.borrow_mut().insert(region_path);
            }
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

    /// What HTML writes of the attribute `f` of `o` holding `v` (`html.graph`'s
    /// `written_pair`): written alone, a text, a flag chosen at run time, or nothing.
    fn attr_value(&self, o: &Rc<Obj<'a>>, f: &str, v: V<'a>) -> R<Option<Attr>> {
        Ok(Some(match v {
            // (ARIA's `true` and `false` are texts: `aria-hidden="true"`)
            V::Bool(b) if aria(f) => Attr::Text(vec![Piece::Lit(b.to_string())]),
            V::Bool(true) => Attr::On,
            V::Bool(false) => return Ok(None),
            V::Text(t) => Attr::Text(vec![Piece::Lit(t.to_string())]),
            V::Int(n, _) => Attr::Text(vec![Piece::Lit(n.to_string())]),
            // a list of class names known but for one `match`'s choice of known texts: the
            // texts it chooses between, each joined (`["btn", "tm-all", match left { 0 =>
            // "btn-success", _ => "" }]` is `match left { 0 => "btn tm-all btn-success", _ =>
            // "btn tm-all" }`), as a format of such values is (T5)
            V::List(items) if tokens_choice(&items).is_some() => {
                let v = V::Cases(Rc::new(tokens_choice(&items).unwrap()));
                Attr::Text(self.row_choice(o, f, self.text_pieces(&v)?)?)
            }
            // a list of class names: with a space between each two, the empty ones left out
            V::List(items) => {
                let mut words = Vec::new();
                let mut later = false;
                for x in items.iter() {
                    match x {
                        V::Text(t) if t.is_empty() => {}
                        V::Text(t) => words.push(quote!(#t)),
                        v => {
                            later = true;
                            let ts = self.to_rust(v, &Ty::Str)?;
                            words.push(quote!(&#ts));
                        }
                    }
                }
                if words.is_empty() {
                    return Ok(None);
                }
                if !later {
                    let known: Vec<String> = items.iter().filter_map(|x| match x {
                        V::Text(t) if !t.is_empty() => Some(t.to_string()),
                        _ => None,
                    }).collect();
                    Attr::Text(vec![Piece::Lit(known.join(" "))])
                } else {
                    // (some worked out at run time: written with a space between each two, the
                    // empty ones left out, as `html.graph`'s `spaced_tokens`)
                    let n = words.len();
                    Attr::Text(vec![Piece::Hole(
                        quote!({
                            let words: [&str; #n] = [#(#words),*];
                            words.iter().copied().filter(|w| !w.is_empty()).collect::<::std::vec::Vec<&str>>().join(" ")
                        }),
                        Ty::Str,
                    )])
                }
            }
            v @ (V::Rust(_) | V::Cases(_)) => match self.ty_of(&v)? {
                Ty::Bool => Attr::Flag(self.to_rust(&v, &Ty::Bool)?),
                _ => Attr::Text(self.row_choice(o, f, self.text_pieces(&v)?)?),
            },
            _ => return Ok(None),
        }))
    }

    // ------------------------------------------------------------ the page as HTML

    /// The nodes as HTML, as the browser's host writes them: pieces of text known and values.
    fn html_of(&self, nodes: &[Node], out: &mut Vec<Seg>) {
        for n in nodes {
            match n {
                Node::Text(ps) => text_segs(ps, out),
                Node::Html(h) => out.push(Seg::Lit(h.clone())),
                // the rows, each as `row_html` writes it (none at the start)
                Node::Rows { r, empty, test, .. } => {
                    if !empty {
                        out.push(Seg::Rows(*r, test.clone()));
                    }
                }
                Node::Choice { scrut, arms } => {
                    let arms = arms
                        .iter()
                        .map(|(p, ns)| {
                            let mut segs = Vec::new();
                            self.html_of(ns, &mut segs);
                            (p.clone(), segs)
                        })
                        .collect();
                    out.push(Seg::Choice(scrut.clone(), arms));
                }
                Node::El { tag, key, attrs, body, .. } => {
                    // (a node with a `const` or a function of its own is written by it)
                    if self.node_calls.get() {
                        let mut raw = Vec::new();
                        self.node_calls.set(false);
                        self.html_of(std::slice::from_ref(n), &mut raw);
                        self.node_calls.set(true);
                        let sig = segs_sig(&raw);
                        if self.skip_sig.borrow().as_deref() != Some(sig.as_str()) {
                            if let Some(f) = self.node_fns.borrow().iter().find(|f| f.sig == sig) {
                                out.push(Seg::Call(f.call.clone(), f.known));
                                continue;
                            }
                        }
                    }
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
                        // what is inside, known by keys, whose nodes come and go: one part
                        (Body::Nodes(n), Body::Nodes(_)) if region(n) => {
                            out.push(Part { at: here.clone(), name: name.clone(), what: PartKind::Region { now: n.clone() } });
                        }
                        (Body::Nodes(n), Body::Nodes(w)) => self.parts_of(n, w, &here, name, all, out)?,
                        (Body::Void, Body::Void) => {}
                        _ => return not_built("an element whose body is a text at one time and elements at another"),
                    }
                }
                (Node::Html(_), Node::Html(_)) => {}
                (Node::Choice { .. }, _) | (_, Node::Choice { .. }) => return not_built("nodes a `match` chooses among nodes not each known by a key"),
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
            if let PartKind::Region { now } = &p.what {
                code.extend(self.region_part(&p.at, &p.name, now, &names)?);
                continue;
            }
            let changed = match &p.what {
                PartKind::Text { now, .. } | PartKind::Inside { now, .. } => reads(now),
                PartKind::Attribute { now, .. } => match now {
                    Attr::Flag(c) => names.iter().any(|(_, n)| reads_self(c, n)),
                    Attr::Text(ps) => reads(ps),
                    Attr::On => false,
                },
                PartKind::Rows { .. } | PartKind::Region { .. } => unreachable!(),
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
                PartKind::Region { .. } => return not_built("a part whose nodes come and go inside a row's own parts"),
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
        let Some(row) = rows_nodes(&now, r) else {
            return not_built("a row the page does not show");
        };
        // (its nodes with a `const` or a function of their own written by it)
        let mut segs = Vec::new();
        let prev = self.node_calls.replace(true);
        self.html_of(&row, &mut segs);
        self.node_calls.set(prev);
        let krate = self.page_crate();
        // (a choice in the row, `match row.editing { … }`: the text each arm writes)
        let body = segs_rust(&segs, &krate, &|_| unreachable!("rows inside a row"));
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
        // (inside a region's method, which `use`s it)
        if self.short_names.get() {
            return quote!(Step);
        }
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
        let path = syn::parse_str::<syn::Path>(&self.m.hosts[h].commands).ok();
        if self.short_names.get() {
            if let Some(last) = path.as_ref().and_then(|p| p.segments.last()) {
                let id = &last.ident;
                return quote!(#id);
            }
        }
        path.map(|p| quote!(#p)).unwrap_or_else(|| quote!(()))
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
        // (inside a region's method: its `send`, to the browser itself)
        if self.short_names.get() {
            return quote!(send(#command););
        }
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
                // one number among known texts (and choices by it): the text changed exactly
                // when the number did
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
                    // (a choice of two texts by a `bool` this arm flips: changed, not compared)
                    (Attr::Text(n), Attr::Text(w)) if flipped_choice(n, w) => {
                        let tn = text_rust(n);
                        code.push(self.page_send(quote!(#cmds::AttributeChange { at: #path, name: #name.to_string(), value: #krate::patch::Value::Text(#tn) })));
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
            PartKind::Rows { .. } | PartKind::Region { .. } => return not_built("a keyed list compared as one part"),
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
                // (no row is made before any event; what comes and goes is as the page put it in)
                PartKind::Rows { .. } | PartKind::Region { .. } => {}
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
        let prev = self.node_calls.replace(true);
        self.html_of(&now, &mut segs);
        self.node_calls.set(prev);
        let krate = self.page_crate();
        let mut fns = Vec::new();
        let mut rs = Vec::new();
        seg_rows(&segs, &mut rs);
        for r in rs {
            if !fns.iter().any(|(x, _)| *x == r) {
                fns.push((r, self.row_fn(r)?));
            }
        }
        let rows = |r: usize| (ident(&self.rows.borrow()[r].name), fns.iter().find(|(x, _)| *x == r).map(|(_, f)| f.clone()).unwrap());
        let body = self.bind_named(segs_rust(&segs, &krate, &rows), false);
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
    /// The rows of a keyed list, those a test chosen at run time holds for (reading `row`), if
    /// it has one.
    Rows(usize, Option<TokenStream>),
    /// What a `match` chooses: each arm's pattern and HTML.
    Choice(TokenStream, Vec<(TokenStream, Vec<Seg>)>),
    /// A node written by its `const` (`true`) or its function (`node_fn`).
    Call(TokenStream, bool),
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
    // (no rows: one `format!`, a choice the text each of its arms writes)
    let mut rs = Vec::new();
    seg_rows(segs, &mut rs);
    if rs.is_empty() {
        return one_format(segs, krate);
    }
    // (with a choice, or rows a test keeps: written piece by piece)
    if segs.iter().any(|x| matches!(x, Seg::Choice(..) | Seg::Rows(_, Some(_)))) {
        let code = segs_push(segs, krate, rows);
        return quote!(let mut html = String::new(); #(#code)* html);
    }
    let mut code = Vec::new();
    let mut first = true;
    for (n, chunk) in segs.split(|x| matches!(x, Seg::Rows(..))).enumerate() {
        if n > 0 {
            let at = segs.iter().filter(|x| matches!(x, Seg::Rows(..))).nth(n - 1);
            let Some(Seg::Rows(r, _)) = at else { unreachable!() };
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

/// The rows of keyed lists `segs` writes, in order (in a choice's arms too).
fn seg_rows(segs: &[Seg], out: &mut Vec<usize>) {
    for x in segs {
        match x {
            Seg::Rows(r, _) => out.push(*r),
            Seg::Choice(_, arms) => arms.iter().for_each(|(_, a)| seg_rows(a, out)),
            _ => {}
        }
    }
}

/// The HTML of `segs` pushed onto `html`, piece by piece: what is known and the values as one
/// `format!` each, the rows a test keeps each as its function writes it, a choice as a `match`.
fn segs_push(segs: &[Seg], krate: &TokenStream, rows: &dyn Fn(usize) -> (Ident, Ident)) -> Vec<TokenStream> {
    let mut code = Vec::new();
    let mut run: Vec<&Seg> = Vec::new();
    let flush = |run: &mut Vec<&Seg>, code: &mut Vec<TokenStream>| {
        if run.is_empty() {
            return;
        }
        let chunk: Vec<Seg> = run.drain(..).map(seg_clone).collect();
        match (known_segs(&chunk), chunk.as_slice()) {
            (_, [Seg::Call(c, true)]) => code.push(quote!(html.push_str(#c);)),
            (_, [Seg::Call(c, false)]) => code.push(quote!(html.push_str(&#c);)),
            (Some(t), _) => code.push(quote!(html.push_str(#t);)),
            (None, _) => {
                let text = one_format(&chunk, krate);
                code.push(quote!(html.push_str(&#text);));
            }
        }
    };
    for x in segs {
        match x {
            Seg::Rows(r, test) => {
                flush(&mut run, &mut code);
                let (map, f) = rows(*r);
                code.push(match test {
                    Some(t) => quote!(for (&k, row) in &self.#map { if #t { html.push_str(&#f(k, row)); } }),
                    None => quote!(for (&k, row) in &self.#map { html.push_str(&#f(k, row)); }),
                });
            }
            Seg::Choice(scrut, arms) => {
                flush(&mut run, &mut code);
                let arms: Vec<(TokenStream, Vec<TokenStream>)> = arms.iter().map(|(p, a)| (p.clone(), segs_push(a, krate, rows))).collect();
                code.push(match arms.as_slice() {
                    // (a test and the other arm: `if`)
                    [(p0, x0), (p1, x1)] if p1.to_string() == "_" || p0.to_string() == "true" && p1.to_string() == "false" => {
                        let c = choice_cond(scrut, p0);
                        if x1.is_empty() {
                            quote!(if #c { #(#x0)* })
                        } else if x0.is_empty() {
                            let n = not(&c);
                            quote!(if #n { #(#x1)* })
                        } else {
                            quote!(if #c { #(#x0)* } else { #(#x1)* })
                        }
                    }
                    _ => {
                        let arms = arms.iter().map(|(p, x)| quote!(#p => { #(#x)* }));
                        quote!(match #scrut { #(#arms)* })
                    }
                });
            }
            other => run.push(other),
        }
    }
    flush(&mut run, &mut code);
    code
}

fn seg_clone(x: &Seg) -> Seg {
    match x {
        Seg::Lit(t) => Seg::Lit(t.clone()),
        Seg::Hole(ts, ty) => Seg::Hole(ts.clone(), ty.clone()),
        Seg::Flag(c, a) => Seg::Flag(c.clone(), a.clone()),
        Seg::Rows(r, t) => Seg::Rows(*r, t.clone()),
        Seg::Choice(s, a) => Seg::Choice(s.clone(), a.iter().map(|(p, x)| (p.clone(), x.iter().map(seg_clone).collect())).collect()),
        Seg::Call(c, k) => Seg::Call(c.clone(), *k),
    }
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
            Seg::Call(c, _) => {
                text.push_str("{}");
                args.push(c.clone());
            }
            // (a choice: the text each arm writes)
            Seg::Choice(scrut, arms) => {
                text.push_str("{}");
                let arms: Vec<(TokenStream, TokenStream)> = arms
                    .iter()
                    .map(|(p, a)| {
                        let x = match a.as_slice() {
                            [] => quote!(String::new()),
                            [Seg::Call(c, false)] => c.clone(),
                            [Seg::Call(c, true)] => quote!(#c.to_string()),
                            _ => one_format(a, krate),
                        };
                        (p.clone(), x)
                    })
                    .collect();
                args.push(match arms.as_slice() {
                    // (a test and the other arm: `if`)
                    [(p0, x0), (p1, x1)] if p1.to_string() == "_" || p0.to_string() == "true" && p1.to_string() == "false" => {
                        let c = choice_cond(scrut, p0);
                        quote!(if #c { #x0 } else { #x1 })
                    }
                    _ => {
                        let arms = arms.iter().map(|(p, x)| quote!(#p => #x,));
                        quote!(match #scrut { #(#arms)* })
                    }
                });
            }
            Seg::Rows(..) => unreachable!(),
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
        [Piece::Hole(ts, Ty::StrRef)] => quote!(#ts.to_string()),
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
        [Piece::Hole(ts, Ty::Str | Ty::StrRef)] => ts.clone(),
        [] => quote!(""),
        _ => text_rust(ps),
    }
}

/// The type of a text's one value (a text lent, `&str`, or a `String`), else `String`.
fn ps_ty(ps: &[Piece]) -> Ty {
    let ps: Vec<&Piece> = ps.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).collect();
    match ps.as_slice() {
        [Piece::Hole(_, Ty::StrRef)] => Ty::StrRef,
        [Piece::Hole(_, Ty::Str)] => Ty::Str,
        _ => Ty::Str,
    }
}

/// A choice of texts as the value it chooses by and its arms, each pattern and text: `match
/// s { arms }`, or `if c { a } else { b }` (`c` is `s == p`, `matches!(s, p)`, else a test:
/// `true` and `false`).
fn split_choice(ts: &TokenStream) -> Option<(TokenStream, Vec<(TokenStream, TokenStream)>)> {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    match (v.first(), v.last()) {
        (Some(TokenTree::Ident(m)), Some(TokenTree::Group(g))) if m == "match" && g.delimiter() == Delimiter::Brace && v.len() > 2 => {
            return Some((v[1..v.len() - 1].iter().cloned().collect(), match_arms(g)));
        }
        (Some(TokenTree::Ident(i)), _) if i == "if" => {}
        _ => return None,
    }
    let at = v.iter().position(|t| matches!(t, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace))?;
    let TokenTree::Group(a) = &v[at] else { return None };
    if !matches!(v.get(at + 1), Some(TokenTree::Ident(e)) if e == "else") {
        return None;
    }
    let b: TokenStream = match &v[at + 2..] {
        [TokenTree::Group(g)] if g.delimiter() == Delimiter::Brace => g.stream(),
        rest => rest.iter().cloned().collect(),
    };
    let cond: Vec<TokenTree> = v[1..at].to_vec();
    let (a, rest) = (a.stream(), quote!(_));
    // `s == p`
    if let Some(eq) = cond.windows(2).position(|w| matches!((&w[0], &w[1]), (TokenTree::Punct(x), TokenTree::Punct(y)) if x.as_char() == '=' && y.as_char() == '=')) {
        let (sc, p): (TokenStream, TokenStream) = (cond[..eq].iter().cloned().collect(), cond[eq + 2..].iter().cloned().collect());
        if eq > 0 && !matches!(&cond[eq - 1], TokenTree::Punct(x) if matches!(x.as_char(), '!' | '<' | '>' | '=')) {
            return Some((sc, vec![(p, a), (rest, b)]));
        }
    }
    // `matches!(s, p)`
    if let [TokenTree::Ident(m), TokenTree::Punct(bang), TokenTree::Group(g)] = cond.as_slice() {
        if m == "matches" && bang.as_char() == '!' {
            if let [sc, p] = split_commas(g.stream()).as_slice() {
                return Some((sc.clone(), vec![(p.clone(), a), (rest, b)]));
            }
        }
    }
    Some((cond.into_iter().collect(), vec![(quote!(true), a), (quote!(false), b)]))
}

/// Whether a text is a choice of two different texts by a `bool` (`if s { "dark" } else {
/// "light" }`) that, as it was, chose by its negation (`!s`: the arm flipped it), so it changed.
fn flipped_choice(now: &[Piece], was: &[Piece]) -> bool {
    let (Some(n), Some(w)) = (one_choice(now), one_choice(was)) else { return false };
    let (Some((s, arms)), Some((ws, warms))) = (split_choice(&n), split_choice(&w)) else { return false };
    let text = |a: &[(TokenStream, TokenStream)]| a.iter().map(|(p, x)| format!("{p} => {x}")).collect::<Vec<_>>().join(", ");
    let lit = |x: &TokenStream| matches!(x.clone().into_iter().collect::<Vec<_>>().as_slice(), [TokenTree::Literal(_)]);
    matches!(arms.as_slice(), [(t, a), (f, b)] if t.to_string() == "true" && f.to_string() == "false" && lit(a) && lit(b) && a.to_string() != b.to_string())
        && ws.to_string() == not(&s).to_string()
        && text(&arms) == text(&warms)
}

/// The one choice of known texts a text is (`match s { … }`, lent).
fn one_choice(ps: &[Piece]) -> Option<TokenStream> {
    let ps: Vec<&Piece> = ps.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).collect();
    match ps.as_slice() {
        [Piece::Hole(ts, Ty::StrRef)] if split_choice(ts).is_some() => Some(ts.clone()),
        _ => None,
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

/// Whether the nodes inside an element are watched as one part whose nodes come and go: each
/// is known by a key (`html.graph`'s `inside_parts`, "by keys"; a choice's in each of its arms),
/// and somewhere inside there is a choice, or rows a test chosen at run time keeps.
fn region(nodes: &[Node]) -> bool {
    fn keyed(n: &Node) -> bool {
        match n {
            Node::El { key, .. } => key.as_ref().is_some_and(|k| !pieces_text(k).is_empty()),
            Node::Choice { arms, .. } => arms.iter().all(|(_, a)| a.iter().all(keyed)),
            _ => false,
        }
    }
    fn moves(n: &Node) -> bool {
        match n {
            Node::Choice { .. } => true,
            Node::Rows { test, row, .. } => test.is_some() || row.iter().any(moves),
            Node::El { body: Body::Nodes(ns), .. } => ns.iter().any(moves),
            _ => false,
        }
    }
    !nodes.is_empty() && nodes.iter().all(keyed) && nodes.iter().any(moves)
}

/// The nodes of a row of `r` (its view), wherever the page shows them.
fn rows_nodes(nodes: &[Node], r: usize) -> Option<Vec<Node>> {
    for n in nodes {
        let found = match n {
            Node::Rows { r: x, row, .. } if *x == r => Some(row.clone()),
            Node::Rows { row, .. } => rows_nodes(row, r),
            Node::El { body: Body::Nodes(ns), .. } => rows_nodes(ns, r),
            Node::Choice { arms, .. } => arms.iter().find_map(|(_, a)| rows_nodes(a, r)),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// `ts` as it was before the event: `self.x` read from `was`, and in a row, the row as it was
/// (`was_row` for `row`).
fn was_of(ts: &TokenStream, in_row: bool) -> TokenStream {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    let mut out = Vec::new();
    for (n, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(i) if i == "self" && matches!(v.get(n + 1), Some(TokenTree::Punct(p)) if p.as_char() == '.') => out.push(TokenTree::Ident(Ident::new("was", i.span()))),
            TokenTree::Ident(i) if in_row && i == "row" => out.push(TokenTree::Ident(Ident::new("was_row", i.span()))),
            TokenTree::Group(g) => {
                let mut x = Group::new(g.delimiter(), was_of(&g.stream(), in_row));
                x.set_span(g.span());
                out.push(TokenTree::Group(x));
            }
            o => out.push(o.clone()),
        }
    }
    out.into_iter().collect()
}

/// The fields of `self` that `ts` reads (`self.x`).
fn self_reads(ts: &TokenStream, out: &mut BTreeSet<String>) {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    for (n, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(i) if i == "self" => {
                if let (Some(TokenTree::Punct(p)), Some(TokenTree::Ident(f))) = (v.get(n + 1), v.get(n + 2)) {
                    if p.as_char() == '.' {
                        out.insert(f.to_string());
                    }
                }
            }
            TokenTree::Group(g) => self_reads(&g.stream(), out),
            _ => {}
        }
    }
}

fn pieces_reads(ps: &[Piece], out: &mut BTreeSet<String>) {
    for p in ps {
        if let Piece::Hole(ts, _) = p {
            self_reads(ts, out);
        }
    }
}

/// What the nodes read of `self`, and the rows they show (by their maps' names, read too).
fn nodes_reads(nodes: &[Node], rows: &dyn Fn(usize) -> String, out: &mut BTreeSet<String>) {
    for n in nodes {
        match n {
            Node::Text(ps) => pieces_reads(ps, out),
            Node::Html(_) => {}
            Node::El { key, attrs, body, .. } => {
                if let Some(k) = key {
                    pieces_reads(k, out);
                }
                for (_, a) in attrs {
                    match a {
                        Attr::Text(ps) => pieces_reads(ps, out),
                        Attr::Flag(c) => self_reads(c, out),
                        Attr::On => {}
                    }
                }
                match body {
                    Body::Text(ps) => pieces_reads(ps, out),
                    Body::Nodes(ns) => nodes_reads(ns, rows, out),
                    Body::Void => {}
                }
            }
            Node::Rows { r, row, test, .. } => {
                out.insert(rows(*r));
                if let Some(t) = test {
                    self_reads(t, out);
                }
                nodes_reads(row, rows, out);
            }
            Node::Choice { scrut, arms } => {
                self_reads(scrut, out);
                arms.iter().for_each(|(_, a)| nodes_reads(a, rows, out));
            }
        }
    }
}

/// Where a node of a region is put in, worked out as the region is walked: the places known
/// before it, and the counts of what comes and goes before it.
#[derive(Clone)]
struct Place {
    fixed: u32,
    more: Vec<TokenStream>,
}

impl Place {
    fn at(&self, plus: u32) -> TokenStream {
        let n = Literal::u32_unsuffixed(self.fixed + plus);
        if self.more.is_empty() {
            return quote!(#n);
        }
        let more = &self.more;
        if self.fixed + plus == 0 {
            return quote!(#(#more)+*);
        }
        quote!(#n #(+ #more)*)
    }
}

impl<'a> L<'a> {
    /// The commands of a part whose nodes come and go, in the arm being written: where the arm
    /// can change what it reads, the region's method compares it with what it was (kept at the
    /// arm's start, `arm_was`).
    fn region_part(&self, at: &[At], name: &str, now: &[Node], names: &[(usize, String)]) -> R<Vec<TokenStream>> {
        let row_names = |r: usize| self.rows.borrow()[r].name.clone();
        let mut reads = BTreeSet::new();
        nodes_reads(now, &row_names, &mut reads);
        // the arm changes what it reads: a value it reads, or the rows it shows (made, dropped
        // or changed here)
        let arm_rows = self.arm_input.get().and_then(|i| {
            let ins = self.inputs.borrow();
            let rows = self.rows.borrow();
            ins[i].rows.map(|r| rows[r].name.clone())
        });
        let changed = names.iter().any(|(_, n)| reads.contains(n) || now_reads_name(now, n)) || arm_rows.as_ref().is_some_and(|m| reads.contains(m)) || self.rows_written.borrow().iter().any(|m| reads.contains(m));
        if !changed {
            return Ok(Vec::new());
        }
        let (f, st) = self.region_fn(at, name, now, &reads)?;
        // what it reads, as it was: kept at the arm's start
        let mut fields = Vec::new();
        for x in &reads {
            let id = ident(x);
            let copy = self.app_field(x)?.1;
            fields.push(if copy { quote!(#id: self.#id) } else { quote!(#id: self.#id.clone()) });
        }
        // (made by a method of its own, one line in each arm)
        let m = format_ident!("{}_was", name);
        if !self.page_methods.borrow().iter().any(|(n, _)| *n == m) {
            let doc = format!("What `{}` shows is worked out from, as it is now: kept at the start of an event that can change it.", name.replace('_', "."));
            self.page_methods.borrow_mut().push((m.clone(), quote! {
                #[doc = #doc]
                fn #m(&self) -> #st {
                    #st { #(#fields),* }
                }
            }));
        }
        *self.arm_was.borrow_mut() = Some(quote!(let was = self.#m();));
        let h = self.page.borrow().as_ref().map(|p| p.host).unwrap_or(0);
        self.hosts_used.borrow_mut().insert(h);
        let sink = ident(self.m.hosts[h].name);
        Ok(vec![quote!(self.#f(&was, #sink);)])
    }

    /// The Rust type of the app's field `name` (a kept value, or a map of rows), and whether
    /// it is `Copy`.
    fn app_field(&self, name: &str) -> R<(TokenStream, bool)> {
        for k in 0..self.kept.borrow().len() {
            if self.kept_row(k).is_none() && self.kept_ident(k) == name {
                let t = self.kept.borrow()[k].ty.clone();
                return Ok((self.rust_ty(&t), self.copy(&t)));
            }
        }
        for r in 0..self.rows.borrow().len() {
            if self.rows.borrow()[r].name == name {
                let kt = self.rust_ty(&self.row_key_ty(r)?);
                let st = format_ident!("{}", self.rows.borrow()[r].ty_name);
                return Ok((quote!(::std::collections::BTreeMap<#kt, #st>), false));
            }
        }
        not_built(format!("the page reading `{name}`, which the program does not keep"))
    }

    /// The method that sends the commands of a part whose nodes come and go, as the page's
    /// `Diff` changes it from what it was (`was`, a struct of what it reads, as it was) to what it
    /// is now; made once.
    fn region_fn(&self, at: &[At], name: &str, now: &[Node], reads: &BTreeSet<String>) -> R<(Ident, Ident)> {
        let f = format_ident!("{}_changes", name);
        let st = format_ident!("{}Was", camel(name));
        if self.page_methods.borrow().iter().any(|(n, _)| *n == f) {
            return Ok((f, st));
        }
        let mut code = Vec::new();
        let outer = self.short_names.replace(true);
        self.region_choices.borrow_mut().clear();
        self.region_lets.borrow_mut().clear();
        let base: Vec<TokenStream> = at.iter().map(|s| self.step_rust(s)).collect();
        let r = self.region_children(now, &[quote!(__base)], false, &mut code);
        self.short_names.set(outer);
        r?;
        let h = self.page.borrow().as_ref().map(|p| p.host).unwrap_or(0);
        let sink = ident(self.m.hosts[h].name);
        let cmds = self.page_commands();
        let krate = self.page_crate();
        let short = self.page_commands_short();
        // (which arm each choice shows, as it was and now, first; then the values read more than
        // once, named for their fields)
        let lets = std::mem::take(&mut *self.region_lets.borrow_mut());
        let body: TokenStream = lets.into_iter().chain(code).collect();
        let body = roll(self.bind_named(body, true));
        let uses = if mentions(&body, "Value") { quote!(use #krate::patch::{Step, Value};) } else { quote!(use #krate::patch::Step;) };
        let use_cmds = if cmds.to_string().ends_with(&format!(":: {short}")) { quote!(use #cmds;) } else { quote!(use #cmds as #short;) };
        let doc = format!("The commands that change what is inside `{}` from what it was (`was`) to what it is now, as the page's `Diff` changes it.", name.replace('_', "."));
        self.page_methods.borrow_mut().push((f.clone(), quote! {
            #[doc = #doc]
            fn #f(&self, was: &#st, #sink: &mut impl FnMut(&[::graph_runtime::host::Step], #cmds)) {
                #uses
                #use_cmds
                // (where what is inside it is, and the steps from there)
                let at = |steps: &[Step]| [&[#(#base),*][..], steps].concat();
                let mut send = |c: #short| #sink(&[], c);
                #body
            }
        }));
        let mut fields = Vec::new();
        for x in reads {
            let id = ident(x);
            let (t, _) = self.app_field(x)?;
            let d = format!("`{}`.", x.replace('_', "."));
            fields.push(quote!(#[doc = #d] #id: #t,));
        }
        let doc = format!("What `{}` shows is worked out from, as it was before an event that can change it.", name.replace('_', "."));
        self.page_fns.borrow_mut().push((st.clone(), quote!(#[doc = #doc] struct #st { #(#fields)* })));
        Ok((f, st))
    }

    /// A step of a path as Rust (in a region's method, a key by `key`).
    fn step_rust(&self, s: &At) -> TokenStream {
        let step = self.page_step();
        match s {
            At::Place(n) => {
                let l = Literal::u32_unsuffixed(*n);
                quote!(#step::Place(#l))
            }
            At::Key(k) => self.key_step(k),
        }
    }

    /// A step to the node known by the key `k`: `key("foot")`, `key(k)`; the function `key` is
    /// made once.
    fn key_step(&self, k: &[Piece]) -> TokenStream {
        let f = format_ident!("key");
        if !self.page_fns.borrow().iter().any(|(n, _)| *n == f) {
            let krate = self.page_crate();
            self.page_fns.borrow_mut().push((f.clone(), quote! {
                #[doc = "A step to the node known by `key`."]
                fn key(key: impl ToString) -> #krate::patch::Step {
                    #krate::patch::Step::Key(key.to_string())
                }
            }));
        }
        let ps: Vec<&Piece> = k.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).collect();
        match (known(k), ps.as_slice()) {
            (Some(t), _) => quote!(key(#t)),
            (None, [Piece::Hole(ts, _)]) => quote!(key(#ts)),
            _ => {
                let t = text_rust(k);
                quote!(key(#t))
            }
        }
    }

    fn send_at(&self, at: &[TokenStream], command: impl FnOnce(TokenStream) -> TokenStream) -> TokenStream {
        let cmds = self.page_commands();
        // (inside the region: its path, then the steps from there)
        let path = match at.first() {
            Some(b) if b.to_string() == "__base" => {
                let rest = &at[1..];
                quote!(at(&[#(#rest),*]))
            }
            _ => quote!(vec![#(#at),*]),
        };
        let c = command(path);
        self.page_send(quote!(#cmds::#c))
    }

    /// The type of an attribute's value (`Value`, which a region's method `use`s).
    fn page_value(&self) -> TokenStream {
        if self.short_names.get() {
            return quote!(Value);
        }
        let krate = self.page_crate();
        quote!(#krate::patch::Value)
    }

    /// Which arm of a choice of two a part shows, as it was and now (`was_empty`, `empty`),
    /// named for a node it shows, worked out once at the start of the method (or of a row's
    /// changes) and the same for every choice of the same value and pattern: the two values,
    /// each `true` where the arm the name says is shown, and whether that is the first arm.
    #[allow(clippy::too_many_arguments)]
    fn choice_flags(&self, scrut: &TokenStream, p0: &TokenStream, a0: &[Node], a1: &[Node], in_row: bool) -> (TokenStream, TokenStream, bool) {
        let (was_id, now_id, first) = choice_names(a0, a1);
        let at = format!("{in_row} {scrut} {p0}");
        let found = self.region_choices.borrow().iter().find(|(x, ..)| *x == at).map(|(_, w, n, f)| (w.clone(), n.clone(), *f));
        if let Some((w, n, f)) = found {
            return if f == first { (w, n, first) } else { (not(&w), not(&n), first) };
        }
        let w = was_of(scrut, in_row);
        let (c0, w0) = (choice_cond(scrut, p0), choice_cond(&w, p0));
        let (c0, w0) = if first { (c0, w0) } else { (negate(&c0), negate(&w0)) };
        let lets = quote!(let #was_id = #w0; let #now_id = #c0;);
        if in_row {
            self.row_lets.borrow_mut().push(lets);
        } else {
            self.region_lets.borrow_mut().push(lets);
        }
        let (w, n) = (quote!(#was_id), quote!(#now_id));
        self.region_choices.borrow_mut().push((at, w.clone(), n.clone(), first));
        (w, n, first)
    }

    /// The commands inside the element at `at` (its steps), in `Diff`'s order: the nodes known
    /// by a key that is gone are taken out first, then each node wanted, in order, is changed
    /// where it is or put in at its place.
    fn region_children(&self, nodes: &[Node], at: &[TokenStream], in_row: bool, code: &mut Vec<TokenStream>) -> R<()> {
        let step = self.page_step();
        let with = |at: &[TokenStream], s: TokenStream| -> Vec<TokenStream> {
            let mut v = at.to_vec();
            v.push(s);
            v
        };
        let node_key = |n: &Node| -> Option<String> {
            match n {
                Node::El { key: Some(k), .. } => Some(pieces_text(k)),
                _ => None,
            }
        };
        // the nodes whose key is gone
        for n in nodes {
            match n {
                Node::Choice { scrut, arms } => {
                    let [(p0, a0), (_, a1)] = arms.as_slice() else { return not_built("a choice of more than two in a page's part whose nodes come and go") };
                    // (which it is, as it was and now, named for a node it shows)
                    let (was_on, now_on, first) = self.choice_flags(scrut, p0, a0, a1, in_row);
                    let gone = |from: &[Node], to: &[Node]| -> Vec<TokenStream> {
                        let keys: Vec<Option<String>> = to.iter().map(node_key).collect();
                        from.iter()
                            .filter(|x| !keys.contains(&node_key(x)))
                            .filter_map(|x| match x {
                                Node::El { key: Some(k), .. } => Some(self.send_at(&with(at, self.key_step(k)), |a| quote!(Removal { at: #a }))),
                                _ => None,
                            })
                            .collect()
                    };
                    let (g01, g10) = (gone(a0, a1), gone(a1, a0));
                    // (the first arm is the one the name says when `first`)
                    let (g_on, g_off) = if first { (g01, g10) } else { (g10, g01) };
                    if !g_on.is_empty() {
                        let c = and_not(&was_on, &now_on);
                        code.push(quote!(if #c { #(#g_on)* }));
                    }
                    if !g_off.is_empty() {
                        let c = and_not(&now_on, &was_on);
                        code.push(quote!(if #c { #(#g_off)* }));
                    }
                }
                Node::Rows { r, test, .. } => {
                    let map = ident(&self.rows.borrow()[*r].name);
                    let t = test.clone().unwrap_or_else(|| quote!(true));
                    let wt = was_of(&t, true);
                    let kk = self.key_step(&[Piece::Hole(quote!(k), Ty::Index)]);
                    let removal = self.send_at(&with(at, kk), |a| quote!(Removal { at: #a }));
                    code.push(quote! {
                        for (&k, was_row) in &was.#map {
                            if #wt && !self.#map.get(&k).is_some_and(|row| #t) {
                                #removal
                            }
                        }
                    });
                }
                _ => {}
            }
        }
        // each node wanted, in order
        let mut place = Place { fixed: 0, more: Vec::new() };
        for n in nodes {
            match n {
                Node::El { key, .. } => {
                    let s = match key {
                        Some(k) if !pieces_text(k).is_empty() => self.key_step(k),
                        _ => {
                            let p = place.at(0);
                            quote!(#step::Place(#p))
                        }
                    };
                    self.element_changes(n, &with(at, s), in_row, code)?;
                    place.fixed += 1;
                }
                Node::Html(_) => place.fixed += 1,
                Node::Text(ps) => {
                    let (now, was) = (text_rust(ps), was_of(&text_rust(ps), in_row));
                    if now.to_string() != was.to_string() {
                        if may_be_empty(ps) {
                            return not_built("a text that may be empty among other nodes of a part whose nodes come and go");
                        }
                        let p = place.at(0);
                        code.push(self.text_changes(ps, &with(at, quote!(#step::Place(#p))), in_row));
                    }
                    place.fixed += 1;
                }
                Node::Choice { scrut, arms } => {
                    let [(p0, a0), (_, a1)] = arms.as_slice() else { return not_built("a choice of more than two in a page's part whose nodes come and go") };
                    let (was_on, now_on, first) = self.choice_flags(scrut, p0, a0, a1, in_row);
                    let alt = |a: &[Node], same: bool| -> R<Vec<TokenStream>> {
                        let mut out = Vec::new();
                        for (j, x) in a.iter().enumerate() {
                            let p = place.at(j as u32);
                            if same {
                                let s = match x {
                                    Node::El { key: Some(k), .. } => self.key_step(k),
                                    _ => quote!(#step::Place(#p)),
                                };
                                self.element_changes(x, &with(at, s), in_row, &mut out)?;
                            } else {
                                let html = self.node_html(x)?;
                                out.push(self.send_at(&with(at, quote!(#step::Place(#p))), |a| quote!(Insertion { at: #a, html: #html })));
                            }
                        }
                        Ok(out)
                    };
                    let (c0, i0, c1, i1) = (alt(a0, true)?, alt(a0, false)?, alt(a1, true)?, alt(a1, false)?);
                    // (the arm the name says, and the other)
                    let (c_on, i_on, c_off, i_off) = if first { (c0, i0, c1, i1) } else { (c1, i1, c0, i0) };
                    let block = |c: Vec<TokenStream>, i: Vec<TokenStream>, was_same: TokenStream| -> TokenStream {
                        let i: TokenStream = i.into_iter().collect();
                        match (c.is_empty(), i.is_empty()) {
                            (true, true) => quote!(),
                            (false, true) => quote!(if #was_same { #(#c)* }),
                            (true, false) => {
                                let n = not(&was_same);
                                quote!(if #n { #i })
                            }
                            (false, false) => {
                                let e = else_of(&i);
                                quote!(if #was_same { #(#c)* } #e)
                            }
                        }
                    };
                    let on = block(c_on, i_on, was_on.clone());
                    let off = block(c_off, i_off, not(&was_on));
                    let not_now = not(&now_on);
                    code.push(match (on.is_empty(), off.is_empty()) {
                        (true, true) => quote!(),
                        (false, true) => quote!(if #now_on { #on }),
                        (true, false) => quote!(if #not_now { #off }),
                        (false, false) => {
                            let e = else_of(&off);
                            quote!(if #now_on { #on } #e)
                        }
                    });
                    if a0.len() == a1.len() {
                        place.fixed += a0.len() as u32;
                    } else {
                        let (l0, l1) = (Literal::u32_unsuffixed(a0.len() as u32), Literal::u32_unsuffixed(a1.len() as u32));
                        place.more.push(quote!(if matches!(#scrut, #p0) { #l0 } else { #l1 }));
                    }
                }
                Node::Rows { r, row, test, .. } => {
                    let map = ident(&self.rows.borrow()[*r].name);
                    let t = test.clone().unwrap_or_else(|| quote!(true));
                    let wt = was_of(&t, true);
                    let [el] = row.as_slice() else { return not_built("a row whose view is no one element") };
                    // (a row's own changes: at paths from its element, `at` again)
                    let mut changes = Vec::new();
                    let outer = (self.region_row.replace(Some(*r)), std::mem::take(&mut *self.row_lets.borrow_mut()));
                    let made = self.element_changes(el, &[quote!(__base)], true, &mut changes);
                    let lets = std::mem::replace(&mut *self.row_lets.borrow_mut(), outer.1);
                    self.region_row.set(outer.0);
                    self.region_choices.borrow_mut().retain(|(x, ..)| !x.starts_with("true "));
                    made?;
                    let f = self.row_fn(*r)?;
                    let p = place.at(0);
                    let p = if p.to_string() == "0" { quote!(n as u32) } else { quote!(#p + n as u32) };
                    let put = self.send_at(&with(at, quote!(#step::Place(#p))), |a| quote!(Insertion { at: #a, html: #f(k, row) }));
                    let row_at = with(&at[1..], self.key_step(&[Piece::Hole(quote!(k), Ty::Index)]));
                    code.push(quote! {
                        for (n, (&k, row)) in self.#map.iter().filter(|(_, row)| #t).enumerate() {
                            match was.#map.get(&k).filter(|was_row| #wt) {
                                Some(was_row) => {
                                    let at = |steps: &[Step]| at(&[&[#(#row_at),*][..], steps].concat());
                                    #(#lets)*
                                    #(#changes)*
                                }
                                None => { #put }
                            }
                        }
                    });
                    place.more.push(quote!(self.#map.values().filter(|row| #t).count() as u32));
                }
            }
        }
        Ok(())
    }

    /// The commands that change a text node at `at` (a text among others, or the one text inside
    /// an element) from what it was: a text that is one number among known texts and choices
    /// by that number is compared by the number; one text read in place, where it is; else the
    /// text made once. An empty text is no node: put in, or taken out.
    fn text_changes(&self, ps: &[Piece], at: &[TokenStream], in_row: bool) -> TokenStream {
        let krate = self.page_crate();
        let now = text_rust(ps);
        let was_ps = pieces_was(ps, in_row);
        if let (Some((shape, n)), Some((was_shape, w))) = (one_number(ps), one_number(&was_ps)) {
            if shape == was_shape {
                let set = self.send_at(at, |a| quote!(TextChange { at: #a, text: #now }));
                return quote!(if #n != #w { #set });
            }
        }
        let (t, owned, wt) = match one_text(ps) {
            Some(t) => {
                let wt = was_of(&t, in_row);
                (t.clone(), quote!(#t.clone()), wt)
            }
            None => (quote!(text), quote!(text), was_of(&now, in_row)),
        };
        let set = self.send_at(at, |a| quote!(TextChange { at: #a, text: #owned }));
        let compare = if may_be_empty(ps) {
            let insert = self.send_at(at, |a| quote!(Insertion { at: #a, html: #krate::patch::Escaped(&#t).to_string() }));
            let remove = self.send_at(at, |a| quote!(Removal { at: #a }));
            quote! {
                if #t != #wt {
                    if #wt.is_empty() {
                        #insert
                    } else if #t.is_empty() {
                        #remove
                    } else {
                        #set
                    }
                }
            }
        } else {
            quote!(if #t != #wt { #set })
        };
        match one_text(ps) {
            Some(_) => compare,
            None => quote!({ let text = #now; #compare }),
        }
    }

    /// The commands that change the element `n` at `at` from what it was: its attributes (each
    /// there now that changed, in the order of their names, then each that is gone), then what
    /// is inside it.
    fn element_changes(&self, n: &Node, at: &[TokenStream], in_row: bool, code: &mut Vec<TokenStream>) -> R<()> {
        let Node::El { attrs, body, .. } = n else { return not_built("a node of a part whose nodes come and go that is no element") };
        let step = self.page_step();
        let value = self.page_value();
        let mut gone = Vec::new();
        // (the last attribute that changed, where it is a flag: put in or taken out)
        let mut last_flag = None;
        for (name, a) in attrs {
            match a {
                Attr::On => {}
                Attr::Text(ps) => {
                    let now = text_ref(ps);
                    let was = was_of(&now, in_row);
                    if now.to_string() == was.to_string() {
                        continue;
                    }
                    let owned = text_rust(ps);
                    // a choice of two different known texts: compared by which it chooses
                    if let Some(c) = choice_test(ps) {
                        let w = was_of(&c, in_row);
                        let set = self.send_at(at, |a| quote!(AttributeChange { at: #a, name: #name.into(), value: #value::Text(#owned) }));
                        let (c, w) = (paren(&c), paren(&w));
                        code.push(quote!(if #c != #w { #set }));
                    // (one value: compared where it is, made the text sent only then; else the
                    // text made once)
                    } else if one_text(ps).is_some() || ps_ty(ps) == Ty::StrRef && ps.iter().filter(|p| !matches!(p, Piece::Lit(t) if t.is_empty())).count() == 1 {
                        let set = self.send_at(at, |a| quote!(AttributeChange { at: #a, name: #name.into(), value: #value::Text(#owned) }));
                        code.push(quote!(if #now != #was { #set }));
                    } else {
                        let set = self.send_at(at, |a| quote!(AttributeChange { at: #a, name: #name.into(), value: #value::Text(text) }));
                        code.push(quote!({ let text = #owned; if text != #was { #set } }));
                    }
                    last_flag = None;
                }
                Attr::Flag(c) => {
                    let w = was_of(c, in_row);
                    if c.to_string() == w.to_string() {
                        continue;
                    }
                    let on = self.send_at(at, |a| quote!(AttributeChange { at: #a, name: #name.into(), value: #value::On }));
                    let off = self.send_at(at, |a| quote!(AttributeChange { at: #a, name: #name.into(), value: #value::Off }));
                    let (set, unset) = (and_not(c, &w), and_not(&w, c));
                    code.push(quote!(if #set { #on }));
                    gone.push(quote!(if #unset { #off }));
                    last_flag = Some((c.clone(), w, name.clone()));
                }
            }
        }
        // (one flag that changed last, and the only one: set or unset, as it is now)
        if let (Some((c, w, name)), 1) = (last_flag, gone.len()) {
            code.pop();
            gone.clear();
            let set = self.send_at(at, |a| quote!(AttributeChange { at: #a, name: #name.into(), value: if #c { #value::On } else { #value::Off } }));
            let (c2, w2) = (paren(&c), paren(&w));
            code.push(quote!(if #c2 != #w2 { #set }));
        }
        code.extend(gone);
        match body {
            Body::Void => {}
            Body::Text(ps) => {
                let now = text_rust(ps);
                let was = was_of(&now, in_row);
                if now.to_string() != was.to_string() {
                    let mut inside = at.to_vec();
                    inside.push(quote!(#step::Place(0)));
                    code.push(self.text_changes(ps, &inside, in_row));
                }
            }
            Body::Nodes(ns) => self.region_children(ns, at, in_row, code)?,
        }
        Ok(())
    }

    /// The last name of the commands' type (`ElementCommand`), as a region's method `use`s it.
    fn page_commands_short(&self) -> Ident {
        let h = self.page.borrow().as_ref().map(|p| p.host).unwrap_or(0);
        syn::parse_str::<syn::Path>(&self.m.hosts[h].commands).ok().and_then(|p| p.segments.last().map(|s| s.ident.clone())).unwrap_or_else(|| format_ident!("Command"))
    }

    /// One node as the browser is sent it (what an `Insertion` puts in): by its `const` or its
    /// function (`node_fn`).
    fn node_html(&self, n: &Node) -> R<TokenStream> {
        let (call, known) = self.node_fn(n)?;
        Ok(if known { quote!(#call.to_string()) } else { call })
    }

    /// The `const` (known) or the function that writes node `n`, made once and named for its
    /// key (`EMPTY`, `self.foot_html()`, `done_html(row)`), and whether it is a `const`: the page's
    /// HTML and a row's write the node by it too (`finish_page`).
    fn node_fn(&self, n: &Node) -> R<(TokenStream, bool)> {
        let mut raw = Vec::new();
        let prev = self.node_calls.replace(false);
        self.html_of(std::slice::from_ref(n), &mut raw);
        self.node_calls.set(prev);
        let sig = segs_sig(&raw);
        if let Some(f) = self.node_fns.borrow().iter().find(|f| f.sig == sig) {
            return Ok((f.call.clone(), f.known));
        }
        let krate = self.page_crate();
        let base = match n {
            Node::El { key: Some(k), .. } if known(k).is_some_and(|t| !t.is_empty()) => known(k).unwrap(),
            Node::El { name, .. } => name.clone(),
            _ => "node".to_string(),
        };
        let mut base: String = base.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        if base.starts_with(|c: char| c.is_ascii_digit()) {
            base = format!("n{base}");
        }
        let taken = |id: &Ident| self.page_fns.borrow().iter().any(|(x, _)| x == id) || self.page_methods.borrow().iter().any(|(x, _)| x == id) || self.consts.borrow().iter().any(|(x, ..)| x == id) || self.node_fns.borrow().iter().any(|f| f.name == *id) || *id == "page_html";
        let unique = |make: &dyn Fn(String) -> Ident| {
            let mut id = make(base.clone());
            let mut j = 2;
            while taken(&id) {
                id = make(format!("{base}_{j}"));
                j += 1;
            }
            id
        };
        let row = self.region_row.get();
        if known_segs(&raw).is_some() {
            let name = unique(&|b| format_ident!("{}", b.to_uppercase()));
            let call = quote!(#name);
            self.node_fns.borrow_mut().push(NodeFn { sig, node: n.clone(), name, call: call.clone(), known: true, row, params: Vec::new() });
            return Ok((call, true));
        }
        // (what it reads: the program, `self`, a method; a row, `row`; its key, `k`)
        let rows = |r: usize| (ident(&self.rows.borrow()[r].name), format_ident!("{}_html", snake(&self.rows.borrow()[r].ty_name)));
        let body = segs_rust(&raw, &krate, &rows);
        // (outside a row, `k` and `row` are those of a walk of rows inside it)
        let (on_self, on_row, on_k) = (mentions(&body, "self"), row.is_some() && mentions(&body, "row"), row.is_some() && mentions(&body, "k"));
        if on_self && on_row {
            return Ok((body, false));
        }
        let name = unique(&|b| format_ident!("{}_html", b));
        let mut params = Vec::new();
        let mut args = Vec::new();
        if on_k {
            let kt = self.rust_ty(&self.row_key_ty(row.unwrap())?);
            params.push(quote!(k: #kt));
            args.push(quote!(k));
        }
        if on_row {
            let st = format_ident!("{}", self.rows.borrow()[row.unwrap()].ty_name);
            params.push(quote!(row: &#st));
            args.push(quote!(row));
        }
        let call = if on_self { quote!(self.#name(#(#args),*)) } else { quote!(#name(#(#args),*)) };
        if on_self {
            params.insert(0, quote!(&self));
        }
        self.node_fns.borrow_mut().push(NodeFn { sig, node: n.clone(), name, call: call.clone(), known: false, row, params });
        Ok((call, false))
    }

    /// `body` with each value of the program's fields (`named`) it reads more than once (with
    /// `was`, each as it was too, `was.…`) worked out once at its start, named for its field
    /// (`let left = …;`, `let was_left = …;`).
    pub(super) fn bind_named(&self, body: TokenStream, was: bool) -> TokenStream {
        let mut cands: Vec<(String, Vec<TokenTree>, Ident)> = Vec::new();
        for (text, name) in self.named.borrow().iter() {
            let Ok(ts) = text.parse::<TokenStream>() else { continue };
            cands.push((ts.to_string(), ts.clone().into_iter().collect(), ident(name)));
            if was {
                let w = was_of(&ts, false);
                cands.push((w.to_string(), w.into_iter().collect(), format_ident!("was_{}", name)));
            }
        }
        // (the longest first: a value read inside another is named inside it)
        cands.sort_by_key(|(t, ..)| std::cmp::Reverse(t.len()));
        let marker = quote!(__graph_named);
        let mut body = body;
        let mut lets: Vec<(Vec<TokenTree>, Ident)> = Vec::new();
        for (_, run, id) in cands {
            if mentions(&body, &id.to_string()) || count_ident(&lists::replace_run(body.clone(), &run, &marker), "__graph_named") < 2 {
                continue;
            }
            body = lists::replace_run(body, &run, &quote!(#id));
            lets.push((run, id));
        }
        lets.reverse();
        let mut out = Vec::new();
        for j in 0..lets.len() {
            let mut e: TokenStream = lets[j].0.iter().cloned().collect();
            for (run, id) in &lets[..j] {
                e = lists::replace_run(e, run, &quote!(#id));
            }
            // (no parentheses around the whole)
            let v: Vec<TokenTree> = e.clone().into_iter().collect();
            let e = match v.as_slice() {
                [TokenTree::Group(g)] if g.delimiter() == Delimiter::Parenthesis => g.stream(),
                _ => e,
            };
            let id = &lets[j].1;
            out.push(quote!(let #id = #e;));
        }
        quote!(#(#out)* #body)
    }

    /// The page's functions written again once every node's `const` or function is known: those
    /// of the nodes (each written with the others'), the rows' (`todo_html`) and `page_html`.
    pub(super) fn finish_page(&self) -> R<()> {
        if self.page.borrow().is_none() {
            return Ok(());
        }
        let krate = self.page_crate();
        let n = self.node_fns.borrow().len();
        for j in 0..n {
            let (sig, node, name, is_known, row, params) = {
                let f = &self.node_fns.borrow()[j];
                (f.sig.clone(), f.node.clone(), f.name.clone(), f.known, f.row, f.params.clone())
            };
            let mut segs = Vec::new();
            let prev = (self.node_calls.replace(true), self.skip_sig.replace(Some(sig)));
            self.html_of(std::slice::from_ref(&node), &mut segs);
            self.node_calls.set(prev.0);
            *self.skip_sig.borrow_mut() = prev.1;
            let doc = match &node {
                Node::El { key: Some(k), .. } if known(k).is_some() => format!("`{}`, as the browser is sent it.", known(k).unwrap()),
                Node::El { name, .. } => format!("`{}`, as the browser is sent it.", name.replace('_', ".")),
                _ => "A node, as the browser is sent it.".to_string(),
            };
            if is_known {
                let mut raw = Vec::new();
                let prev = self.node_calls.replace(false);
                self.html_of(std::slice::from_ref(&node), &mut raw);
                self.node_calls.set(prev);
                let text = known_segs(&raw).unwrap_or_default();
                if !self.consts.borrow().iter().any(|(c, ..)| *c == name) {
                    self.consts.borrow_mut().push((name.clone(), quote!(&str), quote!(#text), doc));
                }
                continue;
            }
            let mut fns = Vec::new();
            let mut rs = Vec::new();
            seg_rows(&segs, &mut rs);
            for r in rs {
                if !fns.iter().any(|(x, _)| *x == r) {
                    fns.push((r, self.row_fn(r)?));
                }
            }
            let rows = |r: usize| (ident(&self.rows.borrow()[r].name), fns.iter().find(|(x, _)| *x == r).map(|(_, f)| f.clone()).unwrap());
            let body = self.bind_named(segs_rust(&segs, &krate, &rows), false);
            let item = quote! {
                #[doc = #doc]
                fn #name(#(#params),*) -> String {
                    #body
                }
            };
            let _ = row;
            if params.first().is_some_and(|p| p.to_string() == "& self") {
                self.page_methods.borrow_mut().push((name, item));
            } else {
                self.page_fns.borrow_mut().push((name, item));
            }
        }
        // the rows' functions and the page's HTML, written with the nodes' (`row_fn`)
        if n > 0 {
            let rows: Vec<usize> = (0..self.rows.borrow().len()).collect();
            for r in rows {
                let f = format_ident!("{}_html", snake(&self.rows.borrow()[r].ty_name));
                let at = self.page_fns.borrow().iter().position(|(x, _)| *x == f);
                let Some(at) = at else { continue };
                self.page_fns.borrow_mut().remove(at);
                self.row_fn(r)?;
            }
            if !self.methods.borrow().is_empty() {
                self.page_html_fn()?;
            }
        }
        Ok(())
    }
}

/// A node a part whose nodes come and go puts in, written by a `const` (known) or a function of
/// its own, by which the page's HTML and a row's write it too.
pub(super) struct NodeFn {
    /// Its HTML's pieces, as text: what it is found by.
    sig: String,
    node: Node,
    name: Ident,
    /// How it is written where it goes (`EMPTY`, `self.foot_html()`, `done_html(row)`).
    call: TokenStream,
    /// A `const` text (else a function that gives a `String`).
    known: bool,
    /// The rows it is in.
    row: Option<usize>,
    params: Vec<TokenStream>,
}

/// HTML pieces as one text to find a node by.
fn segs_sig(segs: &[Seg]) -> String {
    let mut s = String::new();
    for x in segs {
        match x {
            Seg::Lit(t) => s.push_str(t),
            Seg::Hole(ts, _) => s.push_str(&format!("{{{ts}}}")),
            Seg::Flag(c, a) => s.push_str(&format!("{{{c}?{a}}}")),
            Seg::Rows(r, t) => s.push_str(&format!("{{rows {r} {}}}", t.as_ref().map(|t| t.to_string()).unwrap_or_default())),
            Seg::Choice(sc, arms) => {
                s.push_str(&format!("{{match {sc}"));
                for (p, a) in arms {
                    s.push_str(&format!(" {p} => {}", segs_sig(a)));
                }
                s.push('}');
            }
            Seg::Call(c, _) => s.push_str(&format!("{{call {c}}}")),
        }
    }
    s
}

/// The pieces of a text as it was (`self.x` read from `was`; in a row, `was_row`).
fn pieces_was(ps: &[Piece], in_row: bool) -> Vec<Piece> {
    ps.iter()
        .map(|p| match p {
            Piece::Lit(t) => Piece::Lit(t.clone()),
            Piece::Hole(ts, ty) => Piece::Hole(was_of(ts, in_row), ty.clone()),
        })
        .collect()
}

/// A text that is one whole number among known texts and choices of known texts by that number
/// (`f"{left} {match left { 1 => "item", _ => "items" }} left"`): its shape (the known texts and
/// the choices' arms), and the number. It changed exactly when the number did.
fn one_number(ps: &[Piece]) -> Option<(String, TokenStream)> {
    let mut n: Option<TokenStream> = None;
    let mut scruts = Vec::new();
    let mut shape = String::new();
    for p in ps {
        match p {
            Piece::Lit(t) => shape.push_str(t),
            Piece::Hole(ts, Ty::I32 | Ty::I64) if n.is_none() => {
                n = Some(ts.clone());
                shape.push_str("{}");
            }
            Piece::Hole(ts, Ty::StrRef) => {
                let (s, arms) = split_choice(ts)?;
                scruts.push(s.to_string());
                for (p, x) in arms {
                    shape.push_str(&format!("{{{p} => {x}}}"));
                }
            }
            _ => return None,
        }
    }
    let n = n?;
    scruts.iter().all(|s| *s == n.to_string()).then_some((shape, n))
}

/// The arms of a `match`'s braces: each pattern and value.
fn match_arms(g: &Group) -> Vec<(TokenStream, TokenStream)> {
    split_commas(g.stream())
        .into_iter()
        .filter_map(|arm| {
            let v: Vec<TokenTree> = arm.into_iter().collect();
            let at = v.windows(2).position(|w| matches!((&w[0], &w[1]), (TokenTree::Punct(a), TokenTree::Punct(b)) if a.as_char() == '=' && b.as_char() == '>'))?;
            Some((v[..at].iter().cloned().collect(), v[at + 2..].iter().cloned().collect()))
        })
        .collect()
}

/// A text that is a choice of two different known texts (`match left { 0 => "…", _ => "…" }`):
/// the test that it is the first (`left == 0`), by which two such texts are compared.
fn choice_test(ps: &[Piece]) -> Option<TokenStream> {
    let ch = one_choice(ps)?;
    let (s, arms) = split_choice(&ch)?;
    // (`if c { … } else { … }`: `c`)
    let v: Vec<TokenTree> = ch.clone().into_iter().collect();
    let cond = match v.first() {
        Some(TokenTree::Ident(i)) if i == "if" => v.iter().position(|t| matches!(t, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace)).map(|at| v[1..at].iter().cloned().collect::<TokenStream>()),
        _ => None,
    };
    let [(p0, v0), (_, v1)] = arms.as_slice() else { return None };
    let lit = |v: &TokenStream| matches!(v.clone().into_iter().collect::<Vec<_>>().as_slice(), [TokenTree::Literal(_)]);
    if !lit(v0) || !lit(v1) || v0.to_string() == v1.to_string() {
        return None;
    }
    Some(cond.unwrap_or_else(|| choice_cond(&s, p0)))
}

/// `ts` with each run of three or more statements that differ only in constants (texts,
/// numbers, paths of `::`: `Filter::All`, `"all"`) written as one walk of those constants (`for
/// (name, filter) in [("all", Filter::All), …] { … }`), in every block.
fn roll(ts: TokenStream) -> TokenStream {
    let v: Vec<TokenTree> = ts.into_iter().map(|t| match t {
        TokenTree::Group(g) => {
            let mut x = Group::new(g.delimiter(), roll(g.stream()));
            x.set_span(g.span());
            TokenTree::Group(x)
        }
        t => t,
    }).collect();
    // the statements: each ends at a `;`, or at the block of an `if`, `for`, `while` or `match`
    // that no `else` follows
    let mut stmts: Vec<Vec<TokenTree>> = Vec::new();
    let mut cur: Vec<TokenTree> = Vec::new();
    for (n, t) in v.iter().enumerate() {
        cur.push(t.clone());
        let block_kw = matches!(cur.first(), Some(TokenTree::Ident(i)) if matches!(i.to_string().as_str(), "if" | "for" | "while" | "match"));
        let ends = match t {
            TokenTree::Punct(p) => p.as_char() == ';',
            TokenTree::Group(g) => g.delimiter() == Delimiter::Brace && block_kw && !matches!(v.get(n + 1), Some(TokenTree::Ident(e)) if e == "else"),
            _ => false,
        };
        if ends {
            stmts.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        stmts.push(cur);
    }
    // each statement's shape (its constants left out) and its constants, in order
    fn leaves(ts: &[TokenTree], shape: &mut String, out: &mut Vec<TokenStream>) {
        let mut n = 0;
        while n < ts.len() {
            match &ts[n] {
                TokenTree::Literal(l) => {
                    out.push(quote!(#l));
                    shape.push_str(" #");
                }
                // (a path of `::` that is no call, macro or struct)
                TokenTree::Ident(_) if path_end(ts, n).is_some() => {
                    let (end, value) = path_end(ts, n).unwrap();
                    let path: TokenStream = ts[n..=end].iter().cloned().collect();
                    if value {
                        out.push(path);
                        shape.push_str(" #");
                    } else {
                        shape.push_str(&format!(" {path}"));
                    }
                    n = end;
                }
                TokenTree::Group(g) => {
                    let (open, close) = match g.delimiter() {
                        Delimiter::Parenthesis => ("(", ")"),
                        Delimiter::Brace => ("{", "}"),
                        Delimiter::Bracket => ("[", "]"),
                        Delimiter::None => ("", ""),
                    };
                    shape.push_str(&format!(" {open}"));
                    leaves(&g.stream().into_iter().collect::<Vec<_>>(), shape, out);
                    shape.push_str(&format!(" {close}"));
                }
                t => shape.push_str(&format!(" {t}")),
            }
            n += 1;
        }
    }
    let shaped: Vec<(String, Vec<TokenStream>)> = stmts.iter().map(|st| {
        let (mut shape, mut out) = (String::new(), Vec::new());
        leaves(st, &mut shape, &mut out);
        (shape, out)
    }).collect();
    let mut out: Vec<TokenStream> = Vec::new();
    let mut n = 0;
    while n < stmts.len() {
        let mut end = n + 1;
        while end < stmts.len() && shaped[end].0 == shaped[n].0 && shaped[end].1.len() == shaped[n].1.len() {
            end += 1;
        }
        let run = &shaped[n..end];
        let st: TokenStream = stmts[n].iter().cloned().collect();
        // (no pattern among the constants: no `match`, `let` or `matches!`)
        let patterns = mentions(&st, "match") || mentions(&st, "let") || mentions(&st, "matches");
        let varying: Vec<usize> = (0..run[0].1.len()).filter(|&j| run.iter().any(|x| x.1[j].to_string() != run[0].1[j].to_string())).collect();
        if run.len() < 3 || varying.is_empty() || patterns {
            out.push(st);
            n += 1;
            continue;
        }
        // one name per way the constants vary: `filter` for a path of a type, `name` for a text
        let mut groups: Vec<(Vec<String>, Ident, Vec<usize>)> = Vec::new();
        for &j in &varying {
            let col: Vec<String> = run.iter().map(|x| x.1[j].to_string()).collect();
            if let Some(g) = groups.iter_mut().find(|g| g.0 == col) {
                g.2.push(j);
                continue;
            }
            let first: Vec<TokenTree> = run[0].1[j].clone().into_iter().collect();
            let base = match first.as_slice() {
                [TokenTree::Literal(l)] if l.to_string().starts_with('"') => "name".to_string(),
                [TokenTree::Literal(_)] => "i".to_string(),
                path if path.len() >= 4 => snake(&path[path.len() - 4].to_string()),
                _ => "x".to_string(),
            };
            let mut name = base.clone();
            let mut k = 2;
            while names_var(&st, &name) || groups.iter().any(|g| g.1 == name) {
                name = format!("{base}{k}");
                k += 1;
            }
            groups.push((col, ident(&name), vec![j]));
        }
        // the statement with each varying constant its name
        let mut at = 0;
        fn put(ts: TokenStream, at: &mut usize, names: &[(usize, Ident)]) -> TokenStream {
            let v: Vec<TokenTree> = ts.into_iter().collect();
            let mut out: Vec<TokenTree> = Vec::new();
            let mut n = 0;
            while n < v.len() {
                let leaf_end = match &v[n] {
                    TokenTree::Literal(_) => Some(n),
                    TokenTree::Ident(_) if path_end(&v, n).is_some() => {
                        let (end, value) = path_end(&v, n).unwrap();
                        if !value {
                            out.extend(v[n..=end].iter().cloned());
                            n = end + 1;
                            continue;
                        }
                        Some(end)
                    }
                    _ => None,
                };
                match (leaf_end, &v[n]) {
                    (Some(end), _) => {
                        match names.iter().find(|(j, _)| *j == *at) {
                            Some((_, id)) => out.push(TokenTree::Ident(id.clone())),
                            None => out.extend(v[n..=end].iter().cloned()),
                        }
                        *at += 1;
                        n = end + 1;
                    }
                    (None, TokenTree::Group(g)) => {
                        let mut x = Group::new(g.delimiter(), put(g.stream(), at, names));
                        x.set_span(g.span());
                        out.push(TokenTree::Group(x));
                        n += 1;
                    }
                    (None, t) => {
                        out.push(t.clone());
                        n += 1;
                    }
                }
            }
            out.into_iter().collect()
        }
        let names: Vec<(usize, Ident)> = groups.iter().flat_map(|g| g.2.iter().map(|&j| (j, g.1.clone()))).collect();
        let body = put(st.clone(), &mut at, &names);
        let ids: Vec<&Ident> = groups.iter().map(|g| &g.1).collect();
        let rows: Vec<TokenStream> = run.iter().map(|x| {
            let vals: Vec<&TokenStream> = groups.iter().map(|g| &x.1[g.2[0]]).collect();
            if vals.len() == 1 { quote!(#(#vals)*) } else { quote!((#(#vals),*)) }
        }).collect();
        let pat = if ids.len() == 1 { quote!(#(#ids)*) } else { quote!((#(#ids),*)) };
        out.push(quote!(for #pat in [#(#rows),*] { #body }));
        n = end;
    }
    out.into_iter().collect()
}

/// Whether `ts` names `name` other than as a field of a struct it writes (`name: …`).
fn names_var(ts: &TokenStream, name: &str) -> bool {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    v.iter().enumerate().any(|(n, t)| match t {
        TokenTree::Ident(i) => i == name && !(matches!(v.get(n + 1), Some(TokenTree::Punct(c)) if c.as_char() == ':') && !matches!(v.get(n + 2), Some(TokenTree::Punct(c)) if c.as_char() == ':')),
        TokenTree::Group(g) => names_var(&g.stream(), name),
        _ => false,
    })
}

/// Where a path of `::` that starts at `n` ends (`Filter::All`), and whether it is a value (no
/// call, macro, struct or longer path follows it).
fn path_end(v: &[TokenTree], n: usize) -> Option<(usize, bool)> {
    let colons = |at: usize| matches!((v.get(at), v.get(at + 1), v.get(at + 2)), (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b)), Some(TokenTree::Ident(_))) if a.as_char() == ':' && b.as_char() == ':');
    if !colons(n + 1) {
        return None;
    }
    let mut end = n;
    while colons(end + 1) {
        end += 3;
    }
    let value = match v.get(end + 1) {
        Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => {
            // (a struct: `Path { field: …, .. }`; else the block of an `if`)
            let inner: Vec<TokenTree> = g.stream().into_iter().collect();
            !(inner.is_empty() || matches!((inner.first(), inner.get(1), inner.get(2)), (Some(TokenTree::Ident(_)), Some(TokenTree::Punct(c)), next) if c.as_char() == ':' && !matches!(next, Some(TokenTree::Punct(d)) if d.as_char() == ':')) || matches!(inner.first(), Some(TokenTree::Punct(d)) if d.as_char() == '.'))
        }
        Some(TokenTree::Group(_)) => false,
        Some(TokenTree::Punct(p)) => p.as_char() != '!',
        _ => true,
    };
    Some((end, value))
}

/// `a && !b`, written as a Rust programmer writes it.
fn and_not(a: &TokenStream, b: &TokenStream) -> TokenStream {
    let nb = not(b);
    quote!(#a && #nb)
}

/// `!c` of a value that is a name, a field or `!` of one (no `!!`).
fn not(c: &TokenStream) -> TokenStream {
    let v: Vec<TokenTree> = c.clone().into_iter().collect();
    match v.first() {
        Some(TokenTree::Punct(p)) if p.as_char() == '!' && v.len() > 1 && is_path(&v[1..].iter().cloned().collect::<TokenStream>()) => v[1..].iter().cloned().collect(),
        _ => negate(c),
    }
}

/// `c` where it is a name or a field, else in parentheses (an operand of `!=`).
fn paren(c: &TokenStream) -> TokenStream {
    if c.clone().into_iter().count() == 1 || is_path(c) {
        c.clone()
    } else {
        quote!((#c))
    }
}

/// `else` and `body`: `else if …` where the body is one `if`.
fn else_of(body: &TokenStream) -> TokenStream {
    let v: Vec<TokenTree> = body.clone().into_iter().collect();
    // (one `if` with its `else`s: each `if` at the top but the first follows an `else`, and
    // nothing ends a statement there)
    let starts_if = matches!(v.first(), Some(TokenTree::Ident(i)) if i == "if");
    let lone_ifs = v.iter().enumerate().filter(|(n, t)| matches!(t, TokenTree::Ident(i) if i == "if") && !(*n > 0 && matches!(&v[n - 1], TokenTree::Ident(e) if e == "else"))).count();
    let ends = v.iter().any(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ';'));
    if starts_if && lone_ifs == 1 && !ends && matches!(v.last(), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace) {
        quote!(else #body)
    } else {
        quote!(else { #body })
    }
}

/// `!c`, written as a Rust programmer writes it.
fn negate(c: &TokenStream) -> TokenStream {
    bool_condition(c, &quote!(false)).unwrap_or_else(|| quote!(!(#c)))
}

/// The names of which of a choice's two arms a region shows, as it was and now (`was_empty`,
/// `empty`): named for the first node known by a key of the first arm (then `true` is that
/// arm), else of the second (then `true` is the second).
fn choice_names(a0: &[Node], a1: &[Node]) -> (Ident, Ident, bool) {
    let key = |a: &[Node]| {
        a.iter().find_map(|n| match n {
            Node::El { key: Some(k), .. } => known(k).filter(|t| !t.is_empty()),
            _ => None,
        })
    };
    let (name, first) = match (key(a0), key(a1)) {
        (Some(k), _) => (k, true),
        (None, Some(k)) => (k, false),
        (None, None) => ("shown".to_string(), true),
    };
    let base: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let base = if base.starts_with(|c: char| c.is_ascii_digit()) { format!("n{base}") } else { base };
    (format_ident!("was_{}", base), ident(&base), first)
}


/// Whether the nodes read the value named `n` where it is no field of `self` (a row's own,
/// `row.done`).
fn now_reads_name(nodes: &[Node], n: &str) -> bool {
    fn ps(ps: &[Piece], n: &str) -> bool {
        ps.iter().any(|p| matches!(p, Piece::Hole(ts, _) if reads_self(ts, n)))
    }
    nodes.iter().any(|x| match x {
        Node::Text(p) => ps(p, n),
        Node::Html(_) => false,
        Node::El { attrs, body, .. } => {
            attrs.iter().any(|(_, a)| match a {
                Attr::Text(p) => ps(p, n),
                Attr::Flag(c) => reads_self(c, n),
                Attr::On => false,
            }) || match body {
                Body::Text(p) => ps(p, n),
                Body::Nodes(ns) => now_reads_name(ns, n),
                Body::Void => false,
            }
        }
        Node::Rows { row, test, .. } => now_reads_name(row, n) || test.as_ref().is_some_and(|t| reads_self(t, n)),
        Node::Choice { scrut, arms } => reads_self(scrut, n) || arms.iter().any(|(_, a)| now_reads_name(a, n)),
    })
}
