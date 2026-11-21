//! The library's default view of a value (book section 10, `repr` and `display`): what
//! `{:?}` writes for a value that gives no `repr` of its own, and what the REPL answers.
//!
//! - A number, text, Bool or tag is written as the language writes it.
//! - A list is its members in brackets.
//! - A struct is its data fields in braces: every field except those that back the
//!   language's notation (`add sub mul div rem eq cmp repr display`).
//! - A field that holds a set, or a value not known, is written as its set.
//!
//! The bounded view is written breadth first. The top level is written whole. Then, one depth
//! at a time, the entries of that depth are opened left to right, each while the whole text
//! stays within [`BUDGET`] characters; an entry that does not fit stays collapsed (`{…}`,
//! `[… 3 members]`). Only the entries opened go one depth deeper. An entry no longer written
//! out than its collapse marker is always written out. A long list writes its first
//! [`MEMBERS`] members and `… N more`, and a text is cut at [`TEXT`] characters. The full
//! view (`{:#?}`, the REPL's `:full`) writes everything.

use super::eval::{err, Ev, R};
use super::show::{fmt_value, sorted_fields};
use super::val::*;
use crate::facts::V3;
use crate::value::Value;
use proc_macro2::Span;

/// How many characters the bounded view tries to stay within.
pub const BUDGET: usize = 160;
/// How many members of a list the bounded view writes before `… N more`.
pub const MEMBERS: usize = 10;
/// How many characters of a text the bounded view writes before `…`.
pub const TEXT: usize = 60;

/// The fields that back the language's notation (operators, `{:?}`, `{}`): not data.
pub const NOTATION: [&str; 9] = [
    "add", "sub", "mul", "div", "rem", "eq", "cmp", "repr", "display",
];

/// How a view is written.
#[derive(Clone, Copy)]
pub struct Bounds {
    /// Whether the bounds apply (`false`: `{:#?}`, everything).
    pub bounded: bool,
    /// Whether a value not known is an error (`E-NOT-KNOWN`) rather than written as its set:
    /// the REPL asks so, to answer such a value its own way.
    pub known: bool,
}

/// The entries opened under an entry: a field name (none for a list member) and the entry;
/// and how many members are not written.
type Opened = (Vec<(Option<String>, usize)>, usize);

/// One entry of a value being written.
enum Shape {
    /// A number, text, Bool or tag, or a set; `unknown` says why, for a value not known.
    Leaf { text: String, unknown: Option<String>, set: Option<V> },
    /// A struct (`list: false`) or list, with how many entries it has, and them once opened.
    Many { list: bool, value: V, count: usize, open: Option<Opened> },
}

struct Arena {
    nodes: Vec<Shape>,
    /// The entries that are fields their struct's statements give a set, not a value
    /// computed from other fields: what a run of the struct is given.
    given: std::collections::HashSet<usize>,
}

impl Arena {
    fn marker(&self, i: usize) -> String {
        match &self.nodes[i] {
            Shape::Leaf { text, .. } => text.clone(),
            Shape::Many { list: true, count: 0, .. } => "[]".into(),
            Shape::Many { list: true, count: 1, .. } => "[… 1 member]".into(),
            Shape::Many { list: true, count, .. } => format!("[… {count} members]"),
            Shape::Many { list: false, count: 0, .. } => "{}".into(),
            Shape::Many { list: false, .. } => "{…}".into(),
        }
    }

    fn write(&self, i: usize, out: &mut String) {
        match &self.nodes[i] {
            Shape::Many { list, open: Some((xs, more)), .. } => {
                if !*list && xs.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push_str(if *list { "[" } else { "{ " });
                for (k, (name, x)) in xs.iter().enumerate() {
                    if k > 0 {
                        out.push_str(", ");
                    }
                    if let Some(n) = name {
                        out.push_str(n);
                        out.push_str(": ");
                    }
                    self.write(*x, out);
                }
                if *more > 0 {
                    if !xs.is_empty() {
                        out.push_str(", ");
                    }
                    out.push_str(&format!("… {more} more"));
                }
                out.push_str(if *list { "]" } else { " }" });
            }
            _ => out.push_str(&self.marker(i)),
        }
    }

    fn text(&self, i: usize) -> String {
        let mut s = String::new();
        self.write(i, &mut s);
        s
    }

    /// Why the first value not known that is written is not known, if one is.
    fn unknown(&self, i: usize) -> Option<String> {
        match &self.nodes[i] {
            Shape::Leaf { unknown, .. } => unknown.clone(),
            Shape::Many { open: Some((xs, _)), .. } => {
                xs.iter().find_map(|(_, x)| self.unknown(*x))
            }
            Shape::Many { .. } => None,
        }
    }

    fn children(&self, i: usize) -> Vec<usize> {
        match &self.nodes[i] {
            Shape::Many { open: Some((xs, _)), .. } => xs.iter().map(|(_, x)| *x).collect(),
            _ => vec![],
        }
    }
}

/// A value written as a tree (the web REPL's Runtime pane): each entry with its path, as
/// the language writes it, and whether the bounded view opens it.
#[derive(Clone, Debug)]
pub struct TreeNode {
    /// The field names and positions from the value at the top.
    pub path: Vec<String>,
    /// `value` (a number, text, Bool or tag), `set` (a set, or a value not known), `struct`
    /// or `list`.
    pub kind: &'static str,
    /// A leaf's text; for a struct or list, its collapse marker.
    pub text: String,
    /// The entries (field name or position, and the entry), when they were worked out.
    pub children: Vec<(String, TreeNode)>,
    /// Members of a list not given.
    pub more: usize,
    /// Whether the bounded view writes it open.
    pub open: bool,
    /// For a struct known to be in the library's `Html`, its page.
    pub html: Option<String>,
    /// Whether it is a field its struct gives a set for (not one computed from others).
    pub given: bool,
    /// For a set (a value not known yet): where an editor starts, written in the language
    /// (Rust's `Default` of its store when that is in the set, else the least member that
    /// can be named), and whether it is the `Default`. `None`: pick a value.
    pub default: Option<(String, bool)>,
}

impl Ev {
    /// The view of a value: bounded (`{:?}`, the REPL) or full (`{:#?}`, `:full`).
    pub fn view_text(&mut self, v: &V, b: Bounds, span: Span) -> R<String> {
        let mut a = Arena { nodes: vec![], given: Default::default() };
        let root = self.view_make(&mut a, v, b, span)?;
        self.view_open_bounded(&mut a, root, b, span)?;
        if b.known {
            if let Some(m) = a.unknown(root) {
                return err("E-NOT-KNOWN", span, m);
            }
        }
        Ok(a.text(root))
    }

    /// The value as a tree: opened as the bounded view opens it, and further, closed, down
    /// to `depth` levels, with up to `members` members of each list.
    pub fn view_tree(&mut self, v: &V, depth: usize, members: usize, span: Span) -> R<TreeNode> {
        let b = Bounds { bounded: true, known: false };
        let mut a = Arena { nodes: vec![], given: Default::default() };
        let root = self.view_make(&mut a, v, b, span)?;
        self.view_open_bounded(&mut a, root, b, span)?;
        let shown: Vec<bool> = (0..a.nodes.len())
            .map(|i| matches!(a.nodes[i], Shape::Many { open: Some(_), .. }))
            .collect();
        let mut level = vec![root];
        for _ in 0..depth {
            let mut next = Vec::new();
            for i in level {
                if matches!(a.nodes[i], Shape::Many { open: None, .. }) {
                    self.view_open(&mut a, i, b, members, span)?;
                }
                next.extend(a.children(i));
            }
            level = next;
        }
        // the structs known to be in `Html`, with their page
        let html_set = match self.lib_by_name.get("Html").copied() {
            Some(i) => Some(self.name_value(i)?),
            None => None,
        };
        let mut html = vec![None; a.nodes.len()];
        if let Some(h) = html_set {
            for (i, n) in a.nodes.iter().enumerate() {
                if let Shape::Many { list: false, value: V::Struct(sv), .. } = n {
                    if !sv.has("html") {
                        continue;
                    }
                    let v = V::Struct(sv.clone());
                    if !matches!(self.fits(&v, &h, span), Ok(Fit::Yes)) {
                        continue;
                    }
                    if let Ok(V::Val(Value::Str(t))) = self.field(sv, "html", span) {
                        html[i] = Some(t.to_string());
                    }
                }
            }
        }
        let mut defaults = vec![None; a.nodes.len()];
        let sets: Vec<(usize, V)> = a
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| match n {
                Shape::Leaf { set: Some(v), .. } => Some((i, v.clone())),
                _ => None,
            })
            .collect();
        for (i, v) in sets {
            defaults[i] = self.default_of(&v, 0, span);
        }
        Ok(tree_of(&a, root, vec![], &shown, &html, &defaults))
    }

    /// Where an editor of a value in `s` starts: Rust's `Default` of its store when it is
    /// in `s` (0, `0.float`, `""`, `false`, `None`, `[]`), else the least member that can be
    /// named (the lowest bound of a range, the first alternative of a choice of tags), with
    /// whether it is the `Default`. `None` when no member can be named.
    pub fn default_of(&mut self, s: &V, depth: u32, span: Span) -> Option<(String, bool)> {
        if depth > 8 {
            return None;
        }
        let s = match s {
            V::Res(_, x) => (**x).clone(),
            other => other.clone(),
        };
        let candidates: Vec<(V, &str)> = vec![
            (V::Val(Value::int(0)), "0"),
            (V::Val(Value::F64(0.0)), "0.float"),
            (V::Val(Value::F32(0.0)), "0.float32"),
            (V::Val(Value::Str("".into())), "\"\""),
            (V::Val(self.cx.bool_val(false)), "false"),
            (super::lists::list_of(vec![]), "[]"),
        ];
        // `T | None`: None
        if let V::Union(alts) = &s {
            if alts.iter().any(|a| matches!(a, V::Val(x @ Value::Tag(..)) if fmt_value(x) == "None")) {
                return Some(("None".into(), true));
            }
        }
        for (c, text) in candidates {
            if matches!(self.fits(&c, &s, span), Ok(Fit::Yes)) {
                return Some((text.to_string(), true));
            }
        }
        match &s {
            V::Ty(d) => match &**d {
                crate::value::Desc::Range { lo: Some(lo), whole, .. } => {
                    let mut x = lo.clone();
                    if *whole && !crate::value::is_whole(&x) {
                        x = x.ceil();
                    }
                    let c = V::Val(Value::Num(x.clone()));
                    matches!(self.fits(&c, &s, span), Ok(Fit::Yes))
                        .then(|| (super::show::fmt_rat(&x), false))
                        .or_else(|| {
                            let y = x + crate::value::rat(1);
                            Some((super::show::fmt_rat(&y), false))
                        })
                }
                crate::value::Desc::Range { lo: None, hi: Some(hi), .. } => {
                    Some((super::show::fmt_rat(hi), false))
                }
                _ => None,
            },
            V::Val(x) => Some((fmt_value(x), false)),
            V::Union(alts) => {
                let alts: Vec<V> = alts.iter().cloned().collect();
                alts.iter().find_map(|a| self.default_of(a, depth + 1, span)).map(|(t, _)| (t, false))
            }
            _ => None,
        }
    }

    /// Opens the entries breadth first, each while the text stays within the budget (all of
    /// them when unbounded).
    fn view_open_bounded(&mut self, a: &mut Arena, root: usize, b: Bounds, span: Span) -> R<()> {
        let members = if b.bounded { MEMBERS } else { usize::MAX };
        let mut level = vec![root];
        let mut len = a.text(root).chars().count();
        let mut first = true;
        while !level.is_empty() {
            let mut next = Vec::new();
            for i in level {
                if !matches!(a.nodes[i], Shape::Many { open: None, .. }) {
                    continue;
                }
                let before = a.marker(i).chars().count();
                self.view_open(a, i, b, members, span)?;
                let after = a.text(i).chars().count();
                let grown = (len + after).saturating_sub(before);
                if !b.bounded || first || after <= before || grown <= BUDGET {
                    len = grown;
                    next.extend(a.children(i));
                } else if let Shape::Many { open, .. } = &mut a.nodes[i] {
                    *open = None;
                }
            }
            first = false;
            level = next;
        }
        Ok(())
    }

    /// One entry, not opened.
    fn view_make(&mut self, a: &mut Arena, v: &V, b: Bounds, span: Span) -> R<usize> {
        let shape = self.deep(span, |ev| ev.view_shape(v, b, span))?;
        a.nodes.push(shape);
        Ok(a.nodes.len() - 1)
    }

    fn view_shape(&mut self, v: &V, b: Bounds, span: Span) -> R<Shape> {
        let leaf = |text: String| Shape::Leaf { text, unknown: None, set: None };
        match v {
            V::Val(Value::Str(s)) if b.bounded && s.chars().count() > TEXT => {
                let cut: String = s.chars().take(TEXT).collect();
                let mut w = fmt_value(&Value::Str(cut.into()));
                w.insert(w.len() - 1, '…');
                Ok(leaf(w))
            }
            V::Val(x) => Ok(leaf(fmt_value(x))),
            V::Never => err("E-NEVER", span, "this has no value: its set is empty"),
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(x) => self.view_shape(&x, b, span),
                None => err("E-NEVER", span, "this value needs itself"),
            },
            V::Guarded(c, x) if self.cx.prove(*c) == V3::Yes => {
                let x = (**x).clone();
                self.view_shape(&x, b, span)
            }
            V::List(_) | V::Gen(..) => {
                if matches!(v, V::Gen(..)) && self.list_ends(v)? == Some(false) {
                    return super::lists::endless(span);
                }
                match self.list_items(v, span)? {
                    Some(items) => Ok(Shape::Many {
                        list: true,
                        value: v.clone(),
                        count: items.len(),
                        open: None,
                    }),
                    None => Ok(self.view_set(v)),
                }
            }
            V::Struct(sv) => {
                // the conditions first: a struct whose condition fails has no value at all
                for (x, s, sp) in self.struct_conditions(sv)? {
                    match self.fits(&x, &s, sp)? {
                        Fit::Yes => {}
                        Fit::No => {
                            return err(
                                "E-NEVER",
                                sp,
                                "this struct has no value: one of its conditions does not hold",
                            )
                        }
                        _ if b.known => {
                            return err(
                                "E-NOT-KNOWN",
                                sp,
                                "whether this struct's condition holds is not known when compiling",
                            )
                        }
                        _ => {}
                    }
                }
                // a struct that names the list shapes at each level is a list
                if let Some(l) = self.written_list(v, span)? {
                    return self.view_shape(&l, b, span);
                }
                let count = data_fields(sv).len();
                Ok(Shape::Many { list: false, value: v.clone(), count, open: None })
            }
            _ => Ok(self.view_set(v)),
        }
    }

    /// Opens an entry: makes its entries, not opened.
    fn view_open(
        &mut self,
        a: &mut Arena,
        i: usize,
        b: Bounds,
        members: usize,
        span: Span,
    ) -> R<()> {
        let Shape::Many { list, value, .. } = &a.nodes[i] else {
            return Ok(());
        };
        let (list, value) = (*list, value.clone());
        let mut xs = Vec::new();
        let mut more = 0;
        if list {
            let items = self.list_items(&value, span)?.unwrap_or_default();
            let shown = items.len().min(members);
            for x in &items[..shown] {
                xs.push((None, self.view_make(a, x, b, span)?));
            }
            more = items.len() - shown;
        } else if let V::Struct(sv) = &value {
            let sv = sv.clone();
            for f in data_fields(&sv) {
                let made = self
                    .field(&sv, &f, span)
                    .and_then(|x| self.view_make(a, &x, b, span));
                let n = match made {
                    Ok(n) => n,
                    // a value written for people to look into (`known: false`) shows what
                    // cannot be worked out where it is, and goes on
                    Err(e) if !b.known && e.code != "E-DEPTH" => {
                        a.nodes.push(Shape::Leaf {
                            text: format!("({}: {})", e.code, e.message),
                            unknown: Some(e.message.clone()),
                            set: None,
                        });
                        a.nodes.len() - 1
                    }
                    Err(mut e) => {
                        if e.code != "E-DEPTH" && !e.message.starts_with("field `") {
                            e.message = format!("field `{f}`: {}", e.message);
                        }
                        return Err(e);
                    }
                };
                if self.field_is_input(&sv, &f) {
                    a.given.insert(n);
                }
                xs.push((Some(f), n));
            }
        }
        if let Shape::Many { open, .. } = &mut a.nodes[i] {
            *open = Some((xs, more));
        }
        Ok(())
    }

    /// A value not known, or a set: written as its set.
    fn view_set(&mut self, v: &V) -> Shape {
        let unknown = match v {
            V::Res(..) | V::Choice(..) | V::Guarded(..) => {
                "this is not known when compiling: it waits for a value that arrives while the program runs"
            }
            _ => "this is a set of many values, not one value",
        };
        Shape::Leaf {
            text: self.set_text(v, 0),
            unknown: Some(unknown.to_string()),
            set: Some(v.clone()),
        }
    }
}

fn data_fields(sv: &StructV) -> Vec<String> {
    sorted_fields(sv.fields())
        .into_iter()
        .filter(|f| !NOTATION.contains(&f.as_str()))
        .collect()
}

fn tree_of(
    a: &Arena,
    i: usize,
    path: Vec<String>,
    shown: &[bool],
    html: &[Option<String>],
    defaults: &[Option<(String, bool)>],
) -> TreeNode {
    let (kind, more, children) = match &a.nodes[i] {
        Shape::Leaf { unknown: Some(_), .. } => ("set", 0, vec![]),
        Shape::Leaf { .. } => ("value", 0, vec![]),
        Shape::Many { list, open, .. } => {
            let kind = if *list { "list" } else { "struct" };
            match open {
                Some((xs, more)) => {
                    let ch = xs
                        .iter()
                        .enumerate()
                        .map(|(k, (name, x))| {
                            let label = name.clone().unwrap_or_else(|| k.to_string());
                            let mut p = path.clone();
                            p.push(label.clone());
                            (label, tree_of(a, *x, p, shown, html, defaults))
                        })
                        .collect();
                    (kind, *more, ch)
                }
                None => (kind, 0, vec![]),
            }
        }
    };
    TreeNode {
        path,
        kind,
        text: a.marker(i),
        children,
        more,
        open: shown.get(i).copied().unwrap_or(false),
        html: html.get(i).cloned().flatten(),
        default: defaults.get(i).cloned().flatten(),
        given: a.given.contains(&i),
    }
}

/// A struct's own `repr`, when it gives one: the reason `{:?}` does not use the view.
pub fn gives_repr(v: &V) -> bool {
    matches!(v, V::Struct(sv) if sv.has("repr"))
}
