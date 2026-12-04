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
//! view (`{:#?}`, the REPL's `:full`) writes everything, laid out as the notebook's card
//! lays it out (`inspect.rs`): one field a line at the top, given fields before computed
//! ones, a nested value on one line when it fits [`PRETTY_WIDTH`], a list of plain values
//! filling its lines.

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
/// How wide `{:#?}` lays a value out, in characters: a nested value that fits stays on one
/// line.
pub const PRETTY_WIDTH: usize = 80;
/// A whole number with fewer members than this is edited as a choice of them.
pub const SMALL_CHOICE: usize = 16;

/// The fields that back the language's notation (`{:?}`, `{}`): not data. (The operators
/// are no fields: OPEN_QUESTIONS 139, option C.)
pub const NOTATION: [&str; 2] = ["repr", "display"];

/// How a view is written.
#[derive(Clone, Copy)]
pub struct Bounds {
    /// Whether the bounds apply (`false`: `{:#?}`, everything).
    pub bounded: bool,
    /// Whether a value that is a set of many values is an error (`E-MANY-VALUES`) rather than
    /// written as its set: the REPL asks so, to answer such a value its own way.
    pub known: bool,
}

/// The entries opened under an entry: a field name (none for a list member) and the entry;
/// and how many members are not written.
type Opened = (Vec<(Option<String>, usize)>, usize);

/// One entry of a value being written.
enum Shape {
    /// A number, text, Bool or tag, or a set; `unknown` says why, for a value not known.
    Leaf {
        text: String,
        unknown: Option<String>,
        set: Option<V>,
    },
    /// A struct (`list: false`) or list, with how many entries it has, and them once opened.
    Many {
        list: bool,
        value: V,
        count: usize,
        open: Option<Opened>,
    },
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
            Shape::Many {
                list: true,
                count: 0,
                ..
            } => "[]".into(),
            Shape::Many {
                list: true,
                count: 1,
                ..
            } => "[… 1 member]".into(),
            Shape::Many {
                list: true, count, ..
            } => format!("[… {count} members]"),
            Shape::Many {
                list: false,
                count: 0,
                ..
            } => "{}".into(),
            Shape::Many { list: false, .. } => "{…}".into(),
        }
    }

    fn write(&self, i: usize, out: &mut String) {
        match &self.nodes[i] {
            Shape::Many {
                list,
                open: Some((xs, more)),
                ..
            } => {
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
            Shape::Many {
                open: Some((xs, _)),
                ..
            } => xs.iter().find_map(|(_, x)| self.unknown(*x)),
            Shape::Many { .. } => None,
        }
    }

    fn children(&self, i: usize) -> Vec<usize> {
        match &self.nodes[i] {
            Shape::Many {
                open: Some((xs, _)),
                ..
            } => xs.iter().map(|(_, x)| *x).collect(),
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
    /// For a value known to be in the library's `Html`, its page.
    pub html: Option<String>,
    /// Whether it is a field its struct gives a set for (not one computed from others).
    pub given: bool,
    /// For a set: the editor it takes (a list's rows, a struct's fields, …).
    pub shape: Option<InputShape>,
    /// For a set (a value not known yet): where an editor starts, written in the language
    /// (Rust's `Default` of its store when that is in the set, else the least member that
    /// can be named), and whether it is the `Default`. `None`: pick a value.
    pub default: Option<(String, bool)>,
}

/// A recognized template, rendered as HTML or as plain text by a notebook.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplatePreview {
    pub content_type: &'static str,
    pub text: String,
}

impl Ev {
    /// Whether a value is known to be in the library's `Template`.
    pub fn is_template(&mut self, v: &V, _span: Span) -> bool {
        super::templates::text_template(v)
    }

    /// Whether a value is known to be in the library's `Html` (a text of HTML with holes,
    /// or an element or a component of the HTML library).
    pub fn is_html(&mut self, v: &V, span: Span) -> bool {
        let V::Struct(sv) = v else { return false };
        if !sv.has("content_type") || !sv.has("html") {
            return false;
        }
        let Some(&i) = self.lib_by_name.get("Html") else {
            return false;
        };
        let Ok(html) = self.name_value(i) else {
            return false;
        };
        matches!(self.fits(v, &html, span), Ok(Fit::Yes))
    }

    /// An `Html` as its page (its `html`). (A `Template` that is a text is shown as the text
    /// it is, as any text is: `templates.rs`.)
    pub fn template_preview(&mut self, v: &V, span: Span) -> Option<TemplatePreview> {
        let V::Struct(sv) = v else { return None };
        let (content_type, field) = if self.is_html(v, span) {
            ("text/html", "html")
        } else {
            return None;
        };
        let V::Val(Value::Str(text)) = self.field(sv, field, span).ok()? else {
            return None;
        };
        Some(TemplatePreview {
            content_type,
            text: text.to_string(),
        })
    }

    /// The view of a value: bounded (`{:?}`, the REPL) or full (`{:#?}`, `:full`).
    pub fn view_text(&mut self, v: &V, b: Bounds, span: Span) -> R<String> {
        // `{:#?}` is laid out as the notebook's card lays a value out (`inspect.rs`)
        if !b.bounded && b.known {
            return self.pretty_text(v, PRETTY_WIDTH, span);
        }
        let mut a = Arena {
            nodes: vec![],
            given: Default::default(),
        };
        let root = self.view_make(&mut a, v, b, span)?;
        self.view_open_bounded(&mut a, root, b, span)?;
        if b.known {
            if let Some(m) = a.unknown(root) {
                return err("E-MANY-VALUES", span, m);
            }
        }
        Ok(a.text(root))
    }

    /// The value as a tree: opened as the bounded view opens it, and further, closed, down
    /// to `depth` levels, with up to `members` members of each list.
    pub fn view_tree(&mut self, v: &V, depth: usize, members: usize, span: Span) -> R<TreeNode> {
        let b = Bounds {
            bounded: true,
            known: false,
        };
        let mut a = Arena {
            nodes: vec![],
            given: Default::default(),
        };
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
        let mut html = vec![None; a.nodes.len()];
        for (i, n) in a.nodes.iter().enumerate() {
            if let Shape::Many {
                list: false, value, ..
            } = n
            {
                if let Some(preview) = self.template_preview(value, span) {
                    if preview.content_type == "text/html" {
                        html[i] = Some(preview.text);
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
        let mut shapes = vec![None; a.nodes.len()];
        for (i, v) in sets {
            defaults[i] = self.default_of(&v, 0, span);
            // a field given by its struct, or the value asked for when it is still a set
            if a.given.contains(&i) || i == root {
                let sh = self.input_shape(&v, 0, span);
                if defaults[i].is_none() {
                    defaults[i] = sh.start().map(|t| (t, false));
                }
                shapes[i] = Some(sh);
            }
        }
        Ok(tree_of(
            &a,
            root,
            vec![],
            &shown,
            &html,
            &defaults,
            &shapes,
        ))
    }

    /// The editor a value in `s` takes: a list's rows, a struct's fields, a choice, a map's
    /// pairs, a set's members, or a value typed in the language.
    pub fn input_shape(&mut self, s: &V, depth: u32, span: Span) -> InputShape {
        let text = |ev: &mut Self, s: &V| ev.leaf_shape(s, span);
        if depth > 6 {
            return text(self, s);
        }
        match s {
            V::Res(_, x) => {
                let x = (**x).clone();
                self.input_shape(&x, depth, span)
            }
            V::Lazy(i) => match self.resolve_lazy(*i) {
                Ok(Some(x)) => self.input_shape(&x, depth, span),
                _ => text(self, s),
            },
            // a set made with `in` from a list known now: one of its members (each once)
            V::Listed(l) if !matches!(l.list, V::Res(..)) => match &l.members {
                V::Val(x) => InputShape::Values(vec![fmt_value(x)]),
                V::Never => InputShape::Values(vec![]),
                m => {
                    let m = m.clone();
                    self.input_shape(&m, depth, span)
                }
            },
            // one of two, chosen while the program runs: the same as either
            V::Choice(_, a, b) => {
                let mut alts = Vec::new();
                for x in [a, b] {
                    match &**x {
                        V::Union(xs) => alts.extend(xs.iter().cloned()),
                        other => alts.push(other.clone()),
                    }
                }
                let u = V::Union(std::rc::Rc::new(alts));
                self.input_shape(&u, depth, span)
            }
            V::Union(alts) => {
                let mut alts: Vec<V> = alts.iter().cloned().collect();
                for a in alts.iter_mut() {
                    if let V::Lazy(i) = a {
                        if let Ok(Some(x)) = self.resolve_lazy(*i) {
                            *a = x;
                        }
                    }
                }
                // a choice of values (tags, texts, numbers): one of them
                if alts.iter().all(|a| matches!(a, V::Val(_))) {
                    let names: Vec<String> = alts
                        .iter()
                        .filter_map(|a| match a {
                            V::Val(x) => Some(fmt_value(x)),
                            _ => None,
                        })
                        .collect();
                    if names.len() == 2
                        && names.contains(&"true".into())
                        && names.contains(&"false".into())
                    {
                        return InputShape::Bool;
                    }
                    return InputShape::Values(names);
                }
                let names: Vec<String> = alts
                    .iter()
                    .filter_map(|a| match a {
                        V::Val(x @ Value::Tag(..)) => Some(fmt_value(x)),
                        _ => None,
                    })
                    .collect();
                if names.iter().any(|n| n == "None") {
                    let rest: Vec<V> = alts
                        .into_iter()
                        .filter(
                            |a| !matches!(a, V::Val(x @ Value::Tag(..)) if fmt_value(x) == "None"),
                        )
                        .collect();
                    let inner = V::union(rest);
                    return InputShape::Optional(Box::new(self.input_shape(
                        &inner,
                        depth + 1,
                        span,
                    )));
                }
                if alts.iter().all(|a| matches!(a, V::Struct(_))) {
                    let tell = self.telling_field(&alts, span);
                    return InputShape::Choice {
                        alts: alts
                            .iter()
                            .map(|a| self.input_shape(a, depth + 1, span))
                            .collect(),
                        tell,
                    };
                }
                // any other choice (`Int32 | "auto"`): pick an alternative, then give its
                // value in its own editor; each value of the choice is an alternative of its own
                let mut either = Vec::new();
                for a in &alts {
                    let label = self.set_text(a, 0);
                    either.push((label, self.input_shape(a, depth + 1, span)));
                }
                InputShape::Either(either)
            }
            V::Val(x) => InputShape::Values(vec![fmt_value(x)]),
            // a list written a place at a time (`[Str, Int32]`): each place its own editor
            V::List(l) if l.tail.is_none() && !l.items.is_empty() => {
                let items = l.items.clone();
                InputShape::Tuple(
                    items
                        .iter()
                        .map(|x| self.input_shape(x, depth + 1, span))
                        .collect(),
                )
            }
            V::ListSet(_) | V::Inter(_) if self.res_member_set(s).is_some() => {
                let member = self.res_member_set(s).unwrap_or(V::Any);
                // the longest list the set holds (`len: <= N`, a pool's capacity), up to 64
                let mut max: Option<usize> = None;
                let parts: Vec<V> = match s {
                    V::Inter(ps) => ps
                        .iter()
                        .filter(|p| matches!(p, V::Struct(_)))
                        .cloned()
                        .collect(),
                    other => vec![other.clone()],
                };
                for p in parts {
                    let Ok(len) = self.get_field(p, "len", span) else {
                        continue;
                    };
                    let len = match len {
                        V::Res(_, x) => (*x).clone(),
                        other => other,
                    };
                    if let crate::value::Desc::Range { hi: Some(hi), .. } = &*self.to_desc(&len) {
                        if let Some(n) = num_traits::ToPrimitive::to_usize(&hi.floor().to_integer())
                        {
                            if n <= 1 << 16 {
                                max = Some(max.map_or(n, |m| m.min(n)));
                            }
                        }
                    }
                }
                InputShape::List {
                    member: Box::new(self.input_shape(&member, depth + 1, span)),
                    max,
                }
            }
            V::Map(m) => {
                let (k, v) = (m.key.clone(), m.value.clone());
                let none_valued =
                    matches!(&v, V::Val(x @ Value::Tag(..)) if fmt_value(x) == "None");
                if none_valued {
                    InputShape::SetData {
                        member: Box::new(self.input_shape(&k, depth + 1, span)),
                    }
                } else {
                    InputShape::Map {
                        key: Box::new(self.input_shape(&k, depth + 1, span)),
                        value: Box::new(self.input_shape(&v, depth + 1, span)),
                    }
                }
            }
            V::Struct(sv) => {
                let sv = sv.clone();
                let name = self.struct_name(&sv);
                let mut fields = Vec::new();
                for f in data_fields(&sv) {
                    if !self.field_is_input(&sv, &f) {
                        continue;
                    }
                    let x = match self.field(&sv, &f, span) {
                        Ok(x) => x,
                        Err(_) => continue,
                    };
                    // a field already one value is not given again
                    if matches!(x, V::Val(_)) {
                        continue;
                    }
                    fields.push((f, self.input_shape(&x, depth + 1, span)));
                }
                InputShape::Struct { name, fields }
            }
            _ => text(self, s),
        }
    }

    /// The editor of a set that is not a list, struct, map or choice: by what its members
    /// are (its descriptor). A text is typed as itself; a number in its bounds (a whole
    /// number with a few members is one of them); anything else is written in the language.
    fn leaf_shape(&mut self, s: &V, span: Span) -> InputShape {
        use crate::value::{is_whole, rat, Desc};
        let set = self.set_text(s, 0);
        let start = self.default_of(s, 0, span).map(|(t, _)| t);
        let desc = self.to_desc(s);
        let fits = |ev: &mut Self, n: &crate::value::Rat| {
            matches!(ev.fits(&V::Val(Value::Num(std::rc::Rc::new(n.clone()))), s, span), Ok(Fit::Yes))
        };
        match &*desc {
            Desc::Str => InputShape::Str { set, start },
            Desc::F64 | Desc::F32 => InputShape::Number {
                set,
                start,
                whole: false,
                min: None,
                max: None,
                float: Some(if matches!(*desc, Desc::F64) { "F64" } else { "F32" }),
            },
            Desc::Range { lo, hi, whole: true } => {
                // the bounds a member reaches (`> 0` starts at 1)
                let mut lo = lo.as_ref().map(|x| x.ceil());
                let mut hi = hi.as_ref().map(|x| x.floor());
                if let Some(l) = lo.clone() {
                    if !fits(self, &l) {
                        lo = Some(l + rat(1));
                    }
                }
                if let Some(h) = hi.clone() {
                    if !fits(self, &h) {
                        hi = Some(h - rat(1));
                    }
                }
                if let (Some(l), Some(h)) = (&lo, &hi) {
                    if h >= l && h - l < rat(SMALL_CHOICE as i64) {
                        let mut values = Vec::new();
                        let mut x = l.clone();
                        while &x <= h {
                            if is_whole(&x) && fits(self, &x) {
                                values.push(super::show::fmt_rat(&x));
                            }
                            x += rat(1);
                        }
                        if !values.is_empty() {
                            return InputShape::Values(values);
                        }
                    }
                }
                InputShape::Number {
                    set,
                    start,
                    whole: true,
                    min: lo.map(|x| super::show::fmt_rat(&x)),
                    max: hi.map(|x| super::show::fmt_rat(&x)),
                    float: None,
                }
            }
            _ => InputShape::Text { set, start },
        }
    }

    /// The field that tells a choice's structs apart: one each of them gives a value, a
    /// different one each (book section 5: "give each alternative a field that differs"),
    /// with those values written. `None`: the structs cannot be told apart, and a value
    /// given to the choice may be more than one of them.
    fn telling_field(&mut self, alts: &[V], span: Span) -> Option<(String, Vec<String>)> {
        let svs: Vec<std::rc::Rc<StructV>> = alts
            .iter()
            .filter_map(|a| match a {
                V::Struct(sv) => Some(sv.clone()),
                _ => None,
            })
            .collect();
        let first = svs.first()?.clone();
        'fields: for f in data_fields(&first) {
            let mut vals: Vec<String> = Vec::new();
            for sv in &svs {
                if !sv.has(&f) {
                    continue 'fields;
                }
                match self.field(sv, &f, span) {
                    Ok(V::Val(x)) => {
                        let t = fmt_value(&x);
                        if vals.contains(&t) {
                            continue 'fields;
                        }
                        vals.push(t);
                    }
                    _ => continue 'fields,
                }
            }
            return Some((f, vals));
        }
        None
    }

    /// The top-level name of the program a struct set is, when it is one (`Circle`).
    fn struct_name(&mut self, sv: &StructV) -> Option<String> {
        let keys = sv.lit_keys();
        let names: Vec<(String, usize)> =
            self.by_name.iter().map(|(n, i)| (n.clone(), *i)).collect();
        let mut found: Vec<String> = Vec::new();
        for (n, i) in names {
            if !n.chars().next().is_some_and(|c| c.is_uppercase()) {
                continue;
            }
            if let Ok(V::Struct(d)) = self.name_value(i) {
                if d.lit_keys() == keys {
                    found.push(n);
                }
            }
        }
        found.sort();
        found.into_iter().next()
    }

    /// Whether the known value `c` is surely not in `s` because `s` is a run-time choice one of
    /// whose sides is a known value other than `c` (`state: None | Self`, a handler one step
    /// back), its condition not known: `c` is then the choice only where the other side is
    /// taken, so `fits` would not say `Yes`. `fits` finds that by comparing `c` with both
    /// sides, and comparing a value with a struct reads the struct's `eq` through every rule
    /// the struct has: for a handler that is an element (Events 7's `hall`, a `div`), a third
    /// of a second and some 25 MB for each `None | Self` of the Values pane's tree. Only a pair
    /// the language compares without a float (`compare_vals`, as `compare` does), or with a
    /// tag, which is equal only to itself, is decided here.
    fn surely_not_choice(&mut self, c: &V, s: &V) -> bool {
        let (V::Val(c), V::Choice(t, x, y)) = (c, s) else { return false };
        if self.cx.prove(*t) != V3::Unknown {
            return false;
        }
        let float = |v: &Value| super::floats::value_fkind(v).is_some();
        [x, y].into_iter().any(|side| match &**side {
            V::Val(side) if !matches!(side, Value::Map(_)) && !matches!(c, Value::Map(_)) => {
                let tag = matches!(side, Value::Tag(..)) || matches!(c, Value::Tag(..));
                (tag || !(float(side) || float(c)))
                    && matches!(self.compare_vals(graph_syntax::book::Compare::Eq, c, side), V::Val(b) if self.cx.as_bool(&b) == Some(false))
            }
            _ => false,
        })
    }

    /// Where an editor of a value in `s` starts: Rust's `Default` of its store when it is
    /// in `s` (0, `0f64`, `""`, `false`, `None`, `[]`), else the least member that can be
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
            (V::Val(Value::F64(0.0)), "0f64"),
            (V::Val(Value::F32(0.0)), "0f32"),
            (V::Val(Value::Str("".into())), "\"\""),
            (V::Val(self.cx.bool_val(false)), "false"),
            (super::lists::list_of(vec![]), "[]"),
        ];
        // `T | None`: None
        if let V::Union(alts) = &s {
            if alts
                .iter()
                .any(|a| matches!(a, V::Val(x @ Value::Tag(..)) if fmt_value(x) == "None"))
            {
                return Some(("None".into(), true));
            }
        }
        for (c, text) in candidates {
            if self.surely_not_choice(&c, &s) {
                continue;
            }
            if matches!(self.fits(&c, &s, span), Ok(Fit::Yes)) {
                return Some((text.to_string(), true));
            }
        }
        match &s {
            V::Ty(d) => match &**d {
                crate::value::Desc::Range {
                    lo: Some(lo),
                    whole,
                    ..
                } => {
                    let mut x = lo.clone();
                    if *whole && !crate::value::is_whole(&x) {
                        x = x.ceil();
                    }
                    let c = V::Val(Value::Num(std::rc::Rc::new(x.clone())));
                    matches!(self.fits(&c, &s, span), Ok(Fit::Yes))
                        .then(|| (super::show::fmt_rat(&x), false))
                        .or_else(|| {
                            let y = x + crate::value::rat(1);
                            Some((super::show::fmt_rat(&y), false))
                        })
                }
                crate::value::Desc::Range {
                    lo: None,
                    hi: Some(hi),
                    ..
                } => Some((super::show::fmt_rat(hi), false)),
                _ => None,
            },
            V::Val(x) => Some((fmt_value(x), false)),
            V::Union(alts) => {
                let alts: Vec<V> = alts.iter().cloned().collect();
                alts.iter()
                    .find_map(|a| self.default_of(a, depth + 1, span))
                    .map(|(t, _)| (t, false))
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
        // a template that is a text is shown as its text (`templates.rs`)
        if super::templates::text_template(v) {
            let t = self.template_text(v, span)?.unwrap_or(V::Never);
            return self.view_shape(&t, b, span);
        }
        let leaf = |text: String| Shape::Leaf {
            text,
            unknown: None,
            set: None,
        };
        match v {
            V::Val(Value::Str(s)) if b.bounded && s.chars().count() > TEXT => {
                let cut: String = s.chars().take(TEXT).collect();
                let mut w = fmt_value(&Value::Str(cut.into()));
                w.insert(w.len() - 1, '…');
                Ok(leaf(w))
            }
            V::Val(x) => Ok(leaf(fmt_value(x))),
            // a set held as one value: written as it is written, `== Rational`
            V::Held(s) => {
                let s = (**s).clone();
                Ok(leaf(format!("== {}", self.set_text(&s, 1))))
            }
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
            // a copy, at another of its steps, of a struct being opened: `Self`
            V::Struct(sv)
                if !self.view_selves.is_empty()
                    && sv.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. }))
                    && super::inspect::same_kind(&self.view_selves, &sv.lit_keys()) =>
            {
                Ok(leaf("Self".into()))
            }
            V::Struct(sv) => {
                // the conditions first: a struct whose condition fails has no value at all
                for (x, s, sp) in self.struct_conditions(sv)? {
                    match self.condition_fit(&x, &s, sp)? {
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
                                "E-MANY-VALUES",
                                sp,
                                "whether this struct's condition holds depends on what arrives while the program runs",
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
                Ok(Shape::Many {
                    list: false,
                    value: v.clone(),
                    count,
                    open: None,
                })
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
            // (a copy of it at another of its steps, inside it, is `Self`: `view_selves`)
            self.view_selves.push(sv.lit_keys());
            let r = self.view_open_fields(a, &sv, b, span, &mut xs);
            self.view_selves.pop();
            r?;
        }
        if let Shape::Many { open, .. } = &mut a.nodes[i] {
            *open = Some((xs, more));
        }
        Ok(())
    }

    /// The entries of the fields of `sv`, being opened.
    fn view_open_fields(&mut self, a: &mut Arena, sv: &std::rc::Rc<StructV>, b: Bounds, span: Span, xs: &mut Vec<(Option<String>, usize)>) -> R<()> {
        {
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
                            text: format!("({}: {})", e.code, e.one_line()),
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
        Ok(())
    }

    /// A value not known, or a set: written as its set.
    fn view_set(&mut self, v: &V) -> Shape {
        let unknown = match v {
            V::Res(..) | V::Choice(..) | V::Guarded(..) => self.not_one_value(v),
            _ => "this is a set of many values, not one value",
        };
        Shape::Leaf {
            text: self.set_text(v, 0),
            unknown: Some(unknown.to_string()),
            set: Some(v.clone()),
        }
    }
}

/// A struct's data: its fields but those that back notation and those said to the compiler
/// (`postlude.properties`, a definition's `build`).
fn data_fields(sv: &StructV) -> Vec<String> {
    let props = super::library::library_properties();
    sorted_fields(sv.fields())
        .into_iter()
        .filter(|f| !NOTATION.contains(&f.as_str()) && !props.contains(f))
        .collect()
}

fn tree_of(
    a: &Arena,
    i: usize,
    path: Vec<String>,
    shown: &[bool],
    html: &[Option<String>],
    defaults: &[Option<(String, bool)>],
    shapes: &[Option<InputShape>],
) -> TreeNode {
    let (kind, more, children) = match &a.nodes[i] {
        Shape::Leaf {
            unknown: Some(_), ..
        } => ("set", 0, vec![]),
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
                            (
                                label,
                                tree_of(a, *x, p, shown, html, defaults, shapes),
                            )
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
        shape: shapes.get(i).cloned().flatten(),
    }
}

/// A struct's own `repr`, when it gives one: the reason `{:?}` does not use the view.
pub fn gives_repr(v: &V) -> bool {
    matches!(v, V::Struct(sv) if sv.has("repr"))
}

/// The editor a value given to a struct takes (the web REPL's Runtime pane). What it makes
/// is written in the language: a list `[a, b]`, a struct `Name: { f: v }`, a map
/// `{ self[k for [k, v] in [[k1, v1]]]: v }`, a set held as data `{ self[m for m in [m1]]: None }`.
#[derive(Clone, Debug, PartialEq)]
pub enum InputShape {
    /// A value typed in the language, in this set, starting here.
    Text {
        set: String,
        start: Option<String>,
    },
    Bool,
    /// A text, typed as itself (its quotes are not typed), in this set, starting here.
    Str {
        set: String,
        start: Option<String>,
    },
    /// A number in this set, starting here: whole or not, within `min ..= max` when those
    /// are known; `float` names the floating kind (`F64`, `F32`) it is given as.
    Number {
        set: String,
        start: Option<String>,
        whole: bool,
        min: Option<String>,
        max: Option<String>,
        float: Option<&'static str>,
    },
    /// One of these values (tags, texts, numbers), each written in the language: a choice
    /// of values, or a whole number with only a few members.
    Values(Vec<String>),
    /// One of these alternatives, each with what it is written as and its own editor: a
    /// choice of sets that are not all values or all structs (`Int32 | "auto"`).
    Either(Vec<(String, InputShape)>),
    /// `T | None`.
    Optional(Box<InputShape>),
    /// Rows of members, at most `max` of them.
    List {
        member: Box<InputShape>,
        max: Option<usize>,
    },
    /// A list of so many places, each with its own editor (`[Str, Int32]`).
    Tuple(Vec<InputShape>),
    /// Each field its own editor; `name` is the struct's name in the program, if it has one.
    Struct {
        name: Option<String>,
        fields: Vec<(String, InputShape)>,
    },
    /// One of these structs; `tell` is the field that tells them apart and its value in
    /// each (`None`: they cannot be told apart).
    Choice {
        alts: Vec<InputShape>,
        tell: Option<(String, Vec<String>)>,
    },
    /// Name and value rows.
    Map {
        key: Box<InputShape>,
        value: Box<InputShape>,
    },
    /// Members, each once.
    SetData {
        member: Box<InputShape>,
    },
}

impl InputShape {
    /// Where an editor of this shape starts, written in the language (`None`: a value must
    /// be picked).
    pub fn start(&self) -> Option<String> {
        match self {
            InputShape::Text { start, .. } => start.clone(),
            InputShape::Bool => Some("false".into()),
            InputShape::Str { start, .. } | InputShape::Number { start, .. } => start.clone(),
            InputShape::Values(t) => t.first().cloned(),
            InputShape::Either(alts) => alts.iter().find_map(|(_, s)| s.start()),
            InputShape::Optional(_) => Some("None".into()),
            InputShape::List { .. } => Some("[]".into()),
            InputShape::Tuple(items) => {
                let parts: Option<Vec<String>> = items.iter().map(|s| s.start()).collect();
                Some(format!("[{}]", parts?.join(", ")))
            }
            InputShape::Struct { name, fields } => {
                let mut parts = Vec::new();
                for (f, s) in fields {
                    parts.push(format!("{}: {}", graph_syntax::book::name_text(f), s.start()?));
                }
                let body = if parts.is_empty() {
                    "{}".to_string()
                } else {
                    format!("{{ {} }}", parts.join(", "))
                };
                Some(match name {
                    Some(n) => format!("{n}: {body}"),
                    None => body,
                })
            }
            // the first alternative, with the field that tells it apart, so that it is only
            // that one
            InputShape::Choice { alts, tell } => {
                let first = alts.first()?;
                let InputShape::Struct { name, fields } = first else {
                    return first.start();
                };
                let mut parts = Vec::new();
                if let Some((f, vals)) = tell {
                    parts.push(format!("{}: {}", graph_syntax::book::name_text(f), vals.first()?));
                }
                for (f, s) in fields {
                    parts.push(format!("{}: {}", graph_syntax::book::name_text(f), s.start()?));
                }
                let body = format!("{{ {} }}", parts.join(", "));
                Some(match name {
                    Some(n) => format!("{n}: {body}"),
                    None => body,
                })
            }
            // the map and the set with no names (a walk over no pairs)
            InputShape::Map { .. } => Some("{ self[k for [k, v] in []]: v }".into()),
            InputShape::SetData { .. } => Some("{ self[m for m in []]: None }".into()),
        }
    }
}
