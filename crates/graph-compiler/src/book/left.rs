//! Seeing what is left (book section 13): what compiling leaves, written as source in the
//! language, and as steps that each remember the statement they came from.
//!
//! What is left of a name:
//!
//! - a known value is written as itself;
//! - a struct with fields still to give is written as a struct: each given field as its
//!   statement is written in the program, each computed field as what is left of it. A struct
//!   value made from a definition is written `Definition & { … }` with the fields that
//!   definition leaves to give; a number, text or Bool not known as the expression of the steps
//!   left (`distance.amount / taken.amount`);
//! - a known struct that is the value of a name of the program is written as that name; any
//!   other known struct inside what still waits is written once as a constant of its own
//!   (named by where it is: `pace_speed_unit`), and used by that name.
//!
//! Steps remember their statement: while a field's statement is worked out, the terms made are
//! noted with it (`note_origin`, called by the evaluator). A term made while several statements
//! are being worked out belongs to the innermost one.

use super::eval::{Ev, R};
use super::lower::{expr_names, field_statements_ast};
use super::show::{fmt_value, sorted_fields};
use super::val::*;
use super::{BookError, BookProgram};
use crate::cx::{Op, TagKey, Term};
use crate::value::{TermId, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// The operator fields (one list, kept in `opfields.rs`).
use super::opfields::OP_FIELDS as OPERATOR_FIELDS;

thread_local! {
    // (first term, end, statement): terms first..end were made while it was worked out.
    static ORIGINS: RefCell<Vec<(usize, usize, Rc<ast::Statement>)>> = const { RefCell::new(Vec::new()) };
}

/// Forgets the statements of the program compiled before.
pub fn clear_origins() {
    ORIGINS.with(|o| o.borrow_mut().clear());
}

/// Terms `from..to` were made while `st` was worked out.
pub fn note_origin(from: usize, to: usize, st: &Rc<ast::Statement>) {
    if from < to {
        ORIGINS.with(|o| o.borrow_mut().push((from, to, st.clone())));
    }
}

/// The statement a term was made in: the innermost (noted first) that covers it.
pub fn origin_of(t: TermId) -> Option<Rc<ast::Statement>> {
    let t = t as usize;
    ORIGINS.with(|o| {
        o.borrow()
            .iter()
            .find(|(a, b, _)| *a <= t && t < *b)
            .map(|x| x.2.clone())
    })
}

/// One step left (section 6, `.graph`), with the statement it came from (section 13).
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// What the step does: `input`, `constant`, `div`, `field`, `choose`, …
    pub op: String,
    /// Its text: the name of an input, the value of a constant, the name of a field.
    pub text: String,
    /// The positions of the earlier steps it reads.
    pub reads: Vec<usize>,
    /// The line of the statement it came from (0 when not known).
    pub line: usize,
    /// The statement it came from, as written (empty when not known).
    pub statement: String,
    /// The path of the value it computes or reads (`pace.minutes`), when it is one of the
    /// fields of the value asked for; empty otherwise.
    pub path: String,
}

/// The text of a span of `src` (1-based lines, 0-based columns).
fn span_text(src: &str, sp: Span) -> Option<String> {
    let (s, e) = (sp.start(), sp.end());
    if s.line == 0 || src.is_empty() {
        return None;
    }
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::new();
    for l in s.line..=e.line {
        let line = lines.get(l - 1)?;
        let chars: Vec<char> = line.chars().collect();
        let a = if l == s.line { s.column } else { 0 };
        let b = if l == e.line {
            e.column.min(chars.len())
        } else {
            chars.len()
        };
        if a <= b {
            out.push_str(&chars[a..b].iter().collect::<String>());
        }
        if l != e.line {
            out.push('\n');
        }
    }
    Some(out)
}

/// Writes what is left of values of one program.
struct Writer<'a> {
    ev: &'a mut Ev,
    src: &'a str,
    /// Constants made for known structs (name, text), in order.
    consts: Vec<(String, String)>,
    /// What each term of a value being written stands for: a path of fields.
    paths: HashMap<TermId, String>,
    span: Span,
    /// The full path of the field each term computes (the `path` of its step).
    computes: HashMap<TermId, String>,
}

fn err_text(e: BookError) -> BookError {
    e
}

impl Writer<'_> {
    /// The user's definitions whose value is a struct: (name, its literals).
    fn struct_defs(&mut self) -> Vec<(String, Vec<usize>, Rc<StructV>)> {
        let mut out = Vec::new();
        for i in 0..self.ev.n_user {
            if let super::eval::DefState::Done(V::Struct(sv)) = &*self.ev.defs[i].state.borrow() {
                out.push((self.ev.defs[i].name.clone(), sv.lit_keys(), sv.clone()));
            }
        }
        out
    }

    /// The definition a struct value is made from: the one with the most literals, all of
    /// which are the value's.
    fn made_from(&mut self, sv: &StructV) -> Option<(String, Rc<StructV>)> {
        let keys = sv.lit_keys();
        let mut best: Option<(String, Rc<StructV>, usize)> = None;
        for (n, ks, d) in self.struct_defs() {
            if !ks.is_empty()
                && ks.iter().all(|k| keys.contains(k))
                && best.as_ref().is_none_or(|b| ks.len() > b.2)
            {
                best = Some((n, d, ks.len()));
            }
        }
        best.map(|b| (b.0, b.1))
    }

    fn is_known(&mut self, v: &V, depth: u32) -> bool {
        match v {
            V::Val(_) => true,
            V::Struct(sv) if depth < 6 => {
                let sv = sv.clone();
                for f in sv.fields() {
                    if OPERATOR_FIELDS.contains(&f.as_str()) {
                        continue;
                    }
                    match self.ev.field(&sv, &f, self.span) {
                        Ok(x) if self.is_known(&x, depth + 1) => {}
                        _ => return false,
                    }
                }
                true
            }
            V::List(l) => l.tail.is_none() && l.items.iter().all(|x| matches!(x, V::Val(_))),
            _ => false,
        }
    }

    /// The fields a definition leaves to give: not known, and written from no other field.
    fn left_to_give(&mut self, def: &Rc<StructV>) -> Vec<String> {
        let fresh = def.fresh();
        let all = fresh.fields();
        let mut out = Vec::new();
        for f in sorted_fields(all.clone()) {
            if OPERATOR_FIELDS.contains(&f.as_str()) {
                continue;
            }
            let mut names = Vec::new();
            for st in field_statements_ast(&fresh, &f) {
                expr_names(&st.right, &mut names);
            }
            if names.iter().any(|n| all.contains(n) && *n != f) {
                continue;
            }
            match self.ev.field(&fresh, &f, self.span) {
                Ok(x) if self.is_known(&x, 0) => {}
                Err(_) => {}
                Ok(_) => out.push(f),
            }
        }
        out
    }

    /// The name of the program whose known value this is.
    fn named_value(&mut self, v: &V) -> Option<String> {
        for i in 0..self.ev.n_user {
            let d = match &*self.ev.defs[i].state.borrow() {
                super::eval::DefState::Done(d @ V::Struct(_)) => d.clone(),
                _ => continue,
            };
            if !self.is_known(&d, 0) {
                continue;
            }
            if let Ok(Some(true)) = self.same(v, &d) {
                return Some(self.ev.defs[i].name.clone());
            }
        }
        None
    }

    fn same(&mut self, a: &V, b: &V) -> R<Option<bool>> {
        match (a, b) {
            (V::Val(x), V::Val(y)) => Ok(Some(super::ops::same_value(x, y))),
            (V::Struct(x), V::Struct(y)) => {
                let fx: Vec<String> = x
                    .fields()
                    .into_iter()
                    .filter(|f| !OPERATOR_FIELDS.contains(&f.as_str()))
                    .collect();
                let fy: Vec<String> = y
                    .fields()
                    .into_iter()
                    .filter(|f| !OPERATOR_FIELDS.contains(&f.as_str()))
                    .collect();
                if fx != fy {
                    return Ok(Some(false));
                }
                for f in fx {
                    let p = self.ev.field(x, &f, self.span)?;
                    let q = self.ev.field(y, &f, self.span)?;
                    match self.same(&p, &q)? {
                        Some(true) => {}
                        other => return Ok(other),
                    }
                }
                Ok(Some(true))
            }
            _ => Ok(None),
        }
    }

    /// A known value, written as itself.
    fn known(&mut self, v: &V, depth: u32) -> R<String> {
        match v {
            V::Val(x) => Ok(fmt_value(x)),
            V::List(l) => {
                let mut parts = Vec::new();
                for x in l.items.clone() {
                    parts.push(self.known(&x, depth + 1)?);
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            V::Struct(sv) => {
                let sv = sv.clone();
                if depth > 0 {
                    if let Some(n) = self.named_value(v) {
                        return Ok(n);
                    }
                }
                // a known value is written whole: every field it has
                let mut parts = Vec::new();
                for f in sorted_fields(sv.fields()) {
                    if OPERATOR_FIELDS.contains(&f.as_str()) {
                        continue;
                    }
                    let x = self.ev.field(&sv, &f, self.span)?;
                    parts.push(format!("{f}: {}", self.known(&x, depth + 1)?));
                }
                Ok(if parts.is_empty() {
                    "{}".into()
                } else {
                    format!("{{ {} }}", parts.join(", "))
                })
            }
            _ => self.ev.show_value(v, self.span),
        }
    }

    /// `Definition & { fields it leaves to give }`, or `{ every field }`.
    fn struct_text(&mut self, sv: &Rc<StructV>, depth: u32, at: Option<&str>) -> R<String> {
        let (prefix, fields) = match self.made_from(sv) {
            Some((n, d)) => (format!("{n} & "), self.left_to_give(&d)),
            None => (
                String::new(),
                sorted_fields(sv.fields())
                    .into_iter()
                    .filter(|f| !OPERATOR_FIELDS.contains(&f.as_str()))
                    .collect(),
            ),
        };
        let mut parts = Vec::new();
        for f in fields {
            let x = self.ev.field(sv, &f, self.span)?;
            let path = at.map(|a| format!("{a}_{f}"));
            let t = self.left(&x, depth + 1, path.as_deref())?;
            parts.push(format!("{f}: {t}"));
        }
        Ok(if parts.is_empty() {
            format!("{prefix}{{}}")
                .trim_end_matches(" & {}")
                .to_string()
        } else {
            format!("{prefix}{{ {} }}", parts.join(", "))
        })
    }

    /// What is left of a value that may still wait. `at` names a constant made for a known
    /// struct inside it.
    fn left(&mut self, v: &V, depth: u32, at: Option<&str>) -> R<String> {
        if self.is_known(v, 0) {
            if let (V::Struct(_), Some(at)) = (v, at) {
                if let Some(n) = self.named_value(v) {
                    return Ok(n);
                }
                let text = self.known(v, 0)?;
                if let Some(c) = self.consts.iter().find(|c| c.1 == text) {
                    return Ok(c.0.clone());
                }
                self.consts.push((at.to_string(), text));
                return Ok(at.to_string());
            }
            return self.known(v, depth);
        }
        match v {
            V::Res(t, _) => Ok(self.term(*t, 0)),
            V::Choice(..) => match self.ev.term_of(v) {
                Some(t) => Ok(self.term(t, 0)),
                None => Ok("_".into()),
            },
            V::Struct(sv) => {
                let sv = sv.clone();
                self.struct_text(&sv, depth, at)
            }
            V::Guarded(_, x) => {
                let x = (**x).clone();
                Ok(format!("{} (or nothing)", self.left(&x, depth, at)?))
            }
            other => Ok(self.ev.set_text(other, 0)),
        }
    }

    /// A step left as an expression of the language.
    fn term(&mut self, t: TermId, prec: u8) -> String {
        if let Some(p) = self.paths.get(&t) {
            return p.clone();
        }
        let term = self.ev.cx.terms[t as usize].clone();
        let bin = |w: &mut Self, a: TermId, b: TermId, op: &str, p: u8| {
            let s = format!("{} {op} {}", w.term(a, p), w.term(b, p + 1));
            if p < prec {
                format!("({s})")
            } else {
                s
            }
        };
        match term {
            Term::Const(v) => fmt_value(&v),
            Term::Field(x, k) => {
                let base = self.term(x, 9);
                match k {
                    Value::Kw(n) => format!("{base}.{n}"),
                    other => format!("{base}[{}]", fmt_value(&other)),
                }
            }
            Term::Cast(x) => self.term(x, prec),
            Term::Prim(op, a) => match (op, a.as_slice()) {
                (Op::Add, [x, y]) => bin(self, *x, *y, "+", 4),
                (Op::Sub, [x, y]) => bin(self, *x, *y, "-", 4),
                (Op::Mul, [x, y]) => bin(self, *x, *y, "*", 5),
                (Op::Div, [x, y]) => bin(self, *x, *y, "/", 5),
                (Op::Rem, [x, y]) => bin(self, *x, *y, "%", 5),
                (Op::Lt, [x, y]) => bin(self, *x, *y, "<", 3),
                (Op::Le, [x, y]) => bin(self, *x, *y, "<=", 3),
                (Op::Eq, [x, y]) => bin(self, *x, *y, "==", 3),
                (Op::Not, [x]) => format!("not {}", self.term(*x, 9)),
                (Op::Neg, [x]) => format!("-{}", self.term(*x, 9)),
                (Op::ToF64, [x]) => format!("{}.float", self.term(*x, 9)),
                (Op::ToF32, [x]) => format!("{}.float32", self.term(*x, 9)),
                (Op::Len, [x]) => format!("{}.len", self.term(*x, 9)),
                (Op::Abs, [x]) => format!("{}.abs", self.term(*x, 9)),
                (op, args) => {
                    let a: Vec<String> = args.iter().map(|x| self.term(*x, 0)).collect();
                    format!("{}({})", format!("{op:?}").to_lowercase(), a.join(", "))
                }
            },
            Term::Select(c, a, b) => {
                let (c, a, b) = (self.term(c, 0), self.term(a, 0), self.term(b, 0));
                format!("match {c} {{ true => {a}, false => {b} }}")
            }
            // which kind of value `x` is, as the language asks it: `x is Set`
            Term::TagIs(x, key) => {
                let set = match key {
                    TagKey::Rational => "Rational".to_string(),
                    TagKey::F64 => "Float64".to_string(),
                    TagKey::F32 => "Float32".to_string(),
                    TagKey::Str => "Str".to_string(),
                    TagKey::Map => "{}".to_string(),
                    TagKey::User(k) => self
                        .ev
                        .cx
                        .tags
                        .iter()
                        .find(|d| d.id == k)
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| "a tag".into()),
                    TagKey::Extern(e) => self
                        .ev
                        .cx
                        .extern_tys
                        .iter()
                        .find(|d| d.id == e)
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| "_".into()),
                    TagKey::Alt(_) => match self.ev.alt_sets.get(&t).cloned() {
                        Some(a) => self.ev.set_text(&a, 0),
                        None => "_".into(),
                    },
                    TagKey::Keyword => "a field name".to_string(),
                    TagKey::Site => "a value made with `here`".to_string(),
                };
                format!("({} is {set})", self.term(x, 9))
            }
            Term::Extern(i, args) => {
                let a: Vec<String> = args.iter().map(|x| self.term(*x, 0)).collect();
                format!(
                    "({} & {{ of: [{}] }}).value",
                    self.ev.cx.extern_fns[i].name,
                    a.join(", ")
                )
            }
            Term::Sym(_) | Term::Port(_) | Term::Param(..) => "_".into(),
            other => format!("{other:?}").chars().take(24).collect(),
        }
    }

    /// The steps that compute `roots`, children first.
    fn steps(&mut self, roots: &[TermId]) -> Vec<Step> {
        let mut index: HashMap<TermId, usize> = HashMap::new();
        let mut out = Vec::new();
        fn visit(
            w: &mut Writer,
            t: TermId,
            index: &mut HashMap<TermId, usize>,
            out: &mut Vec<Step>,
        ) {
            if index.contains_key(&t) {
                return;
            }
            let term = w.ev.cx.terms[t as usize].clone();
            let (op, text, kids): (String, String, Vec<TermId>) = if let Some(p) = w.paths.get(&t) {
                ("input".into(), p.clone(), vec![])
            } else {
                match &term {
                    Term::Const(v) => ("constant".into(), fmt_value(v), vec![]),
                    Term::Field(_, k) => (
                        "field".into(),
                        match k {
                            Value::Kw(n) => n.to_string(),
                            o => fmt_value(o),
                        },
                        term.children(),
                    ),
                    Term::Prim(op, _) => (
                        format!("{op:?}").to_lowercase(),
                        String::new(),
                        term.children(),
                    ),
                    Term::Select(..) => ("choose".into(), String::new(), term.children()),
                    Term::Cast(_) => ("as".into(), String::new(), term.children()),
                    Term::Extern(i, _) => (
                        "rust".into(),
                        w.ev.cx.extern_fns[*i].name.clone(),
                        term.children(),
                    ),
                    other => (
                        format!("{other:?}")
                            .split('(')
                            .next()
                            .unwrap_or("")
                            .to_lowercase(),
                        String::new(),
                        term.children(),
                    ),
                }
            };
            for k in &kids {
                visit(w, *k, index, out);
            }
            let (line, statement) = match origin_of(t) {
                Some(st) => (
                    ast::line(st.span),
                    span_text(w.src, st.span).unwrap_or_default(),
                ),
                None => (0, String::new()),
            };
            index.insert(t, out.len());
            let path = w.computes.get(&t).cloned().unwrap_or_default();
            out.push(Step {
                op,
                text,
                reads: kids.iter().map(|k| index[k]).collect(),
                line,
                statement,
                path,
            });
        }
        for r in roots {
            visit(self, *r, &mut index, &mut out);
        }
        out
    }
}

/// Every field of a struct value being run, with a term standing for each given one, so that
/// what is left is written by the names of its fields.
fn run_value(
    ev: &mut Ev,
    sv: &Rc<StructV>,
    span: Span,
    paths: &mut HashMap<TermId, String>,
) -> R<Rc<StructV>> {
    let fresh = sv.fresh();
    let inst = ev.fresh_sym(crate::types::any());
    fresh.inst.set(Some(inst));
    // fields written from no other field first, so a given struct has its term before a
    // computed field makes a new value of it (as `lower` does)
    let all = fresh.fields();
    let mut order: Vec<String> = Vec::new();
    let mut later = Vec::new();
    for f in &all {
        let mut names = Vec::new();
        for st in field_statements_ast(&fresh, f) {
            expr_names(&st.right, &mut names);
        }
        if names.iter().any(|n| all.contains(n) && n != f) {
            later.push(f.clone());
        } else {
            order.push(f.clone());
        }
    }
    let first = order.len();
    order.extend(later);
    for (k, f) in order.into_iter().enumerate() {
        if OPERATOR_FIELDS.contains(&f.as_str()) {
            continue;
        }
        let v = ev.field(&fresh, &f, span)?;
        if let (true, V::Struct(s2)) = (k < first, &v) {
            if s2.inst.get().is_none() {
                let t = ev
                    .cx
                    .term(Term::Field(inst, Value::kw(&f)), crate::types::any());
                s2.inst.set(Some(t));
            }
        }
    }
    let _ = paths;
    Ok(fresh)
}

/// The path of fields from `inst` to `t`, written `a.b`.
fn path_text(ev: &Ev, t: TermId, inst: TermId, syms: &HashMap<TermId, String>) -> Option<String> {
    if t == inst {
        return Some(String::new());
    }
    if let Some(p) = syms.get(&t) {
        return Some(p.clone());
    }
    match &ev.cx.terms[t as usize] {
        Term::Field(x, Value::Kw(k)) => {
            let p = path_text(ev, *x, inst, syms)?;
            Some(if p.is_empty() {
                k.to_string()
            } else {
                format!("{p}.{k}")
            })
        }
        _ => None,
    }
}

/// The terms a value left for run time reads, and the paths of fields they stand for.
fn note_paths(
    ev: &mut Ev,
    sv: &Rc<StructV>,
    inst: TermId,
    at: &str,
    syms: &mut HashMap<TermId, String>,
    depth: u32,
) {
    if depth > 6 {
        return;
    }
    for f in sv.fields() {
        if OPERATOR_FIELDS.contains(&f.as_str()) {
            continue;
        }
        let Ok(V::Struct(s2)) = ev.field(sv, &f, Span::call_site()) else {
            continue;
        };
        if let Some(t) = s2.inst.get() {
            let p = if at.is_empty() {
                f.clone()
            } else {
                format!("{at}.{f}")
            };
            if matches!(ev.cx.terms[t as usize], Term::Sym(_)) && t != inst {
                syms.entry(t).or_insert(p.clone());
            }
            note_paths(ev, &s2, t, &p, syms, depth + 1);
        }
    }
}

impl BookProgram {
    fn writer_value(&self, path: &str) -> Result<(V, Option<TermId>), BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        let sp = Span::call_site();
        match v {
            V::Struct(sv) => {
                let mut paths = HashMap::new();
                let run = run_value(&mut ev, &sv, sp, &mut paths)?;
                let inst = run.inst.get();
                Ok((V::Struct(run), inst))
            }
            other => Ok((other, None)),
        }
    }

    /// What is left of the value at `path`, written as source in the language (section 13):
    /// the constants it uses first, then `name: what is left;`.
    pub fn what_is_left(&self, path: &str) -> Result<String, BookError> {
        let (v, inst) = self.writer_value(path)?;
        let mut ev = self.ev.borrow_mut();
        let mut syms = HashMap::new();
        if let (V::Struct(sv), Some(i)) = (&v, inst) {
            note_paths(&mut ev, sv, i, "", &mut syms, 0);
        }
        let mut w = Writer {
            ev: &mut ev,
            src: &self.source,
            consts: vec![],
            paths: HashMap::new(),
            span: Span::call_site(),
            computes: HashMap::new(),
        };
        if let Some(i) = inst {
            // every term that is a path of fields of the value is written as that path
            let n = w.ev.cx.terms.len();
            for t in 0..n as TermId {
                if let Some(p) = path_text(w.ev, t, i, &syms) {
                    if !p.is_empty() {
                        w.paths.insert(t, p);
                    }
                }
            }
        }
        let name = path.replace('.', "_");
        let body = match &v {
            // the struct being run: given fields as written, computed ones as what is left
            V::Struct(sv) if !w.is_known(&v, 0) => {
                let sv = sv.clone();
                let mut parts = Vec::new();
                for f in sorted_fields(sv.fields()) {
                    if OPERATOR_FIELDS.contains(&f.as_str()) {
                        continue;
                    }
                    let x = w.ev.field(&sv, &f, w.span).map_err(err_text)?;
                    let given = inst.is_some_and(|i| match &x {
                        V::Res(t, _) => {
                            w.paths.get(t).is_some_and(|p| *p == f)
                                || path_text(w.ev, *t, i, &syms).as_deref() == Some(f.as_str())
                        }
                        V::Struct(s2) => s2.inst.get().is_some_and(|t| {
                            path_text(w.ev, t, i, &syms).as_deref() == Some(f.as_str())
                        }),
                        _ => false,
                    });
                    let text = if given {
                        field_statements_ast(&sv, &f)
                            .first()
                            .and_then(|st| span_text(&self.source, st.right.span))
                            .unwrap_or_else(|| "_".into())
                    } else {
                        w.left(&x, 1, Some(&format!("{name}_{f}")))?
                    };
                    parts.push(format!("    {f}: {text},"));
                }
                format!("{{\n{}\n}}", parts.join("\n"))
            }
            other => w
                .known(other, 0)
                .or_else(|_| w.left(other, 0, Some(&name)))?,
        };
        let mut out = String::new();
        for (n, t) in &w.consts {
            out.push_str(&format!("{n}: {t};\n\n"));
        }
        out.push_str(&format!("{name}: {body};\n"));
        Ok(out)
    }

    /// The steps left of the value at `path` (its fields not known), each with the statement
    /// it came from: what a node of the graph expands to (section 13).
    pub fn steps(&self, path: &str) -> Result<Vec<Step>, BookError> {
        let (v, inst) = self.writer_value(path)?;
        let mut ev = self.ev.borrow_mut();
        let mut syms = HashMap::new();
        if let (V::Struct(sv), Some(i)) = (&v, inst) {
            note_paths(&mut ev, sv, i, "", &mut syms, 0);
        }
        let mut roots = Vec::new();
        let mut computes: HashMap<TermId, String> = HashMap::new();
        let mut leaves: Vec<(V, String)> = vec![(v.clone(), path.to_string())];
        let mut seen = 0;
        while let Some((x, at)) = leaves.pop() {
            seen += 1;
            if seen > 200 {
                break;
            }
            match &x {
                V::Struct(sv) => {
                    for f in sv.fields() {
                        if OPERATOR_FIELDS.contains(&f.as_str()) {
                            continue;
                        }
                        if let Ok(y) = ev.field(sv, &f, Span::call_site()) {
                            leaves.push((y, format!("{at}.{f}")));
                        }
                    }
                }
                V::Res(..) | V::Choice(..) => {
                    if let Some(t) = ev.term_of(&x) {
                        roots.push(t);
                        computes.entry(t).or_insert(at);
                    }
                }
                _ => {}
            }
        }
        let mut w = Writer {
            ev: &mut ev,
            src: &self.source,
            consts: vec![],
            paths: HashMap::new(),
            span: Span::call_site(),
            computes,
        };
        if let Some(i) = inst {
            let n = w.ev.cx.terms.len();
            for t in 0..n as TermId {
                if let Some(p) = path_text(w.ev, t, i, &syms) {
                    if !p.is_empty() {
                        // an input's step names the field it is
                        w.computes.entry(t).or_insert(format!("{path}.{p}"));
                        w.paths.insert(t, p);
                    }
                }
            }
        }
        roots.retain(|r| !w.paths.contains_key(r));
        Ok(w.steps(&roots))
    }

    /// The program's text (empty when it was not read from text).
    pub fn source(&self) -> &str {
        &self.source
    }
}

#[allow(dead_code)]
fn _unused(_: BTreeMap<(), ()>) {}
