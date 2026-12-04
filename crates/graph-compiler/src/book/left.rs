//! Seeing what is left (book section 13): what compiling leaves, written as source in the
//! language, and as steps that each remember the statement they came from.
//!
//! What is left of a name:
//!
//! - a known value is written as itself;
//! - a struct with fields still to give is written as a struct: each given field as its
//!   statement is written in the program, each computed field as what is left of it. A struct
//!   value made from a definition is written `Definition: { … }` with the fields that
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
use super::{BookProgram, Error};
use crate::cx::{Op, TagKey, Term};
use crate::value::{TermId, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::HashMap;
use std::rc::Rc;

/// The operator fields (one list, kept in `opfields.rs`).

/// The file a statement is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InFile {
    Program,
    /// An included file's scope.
    Scope(usize),
    Library,
}

impl Ev {
    /// Terms `from..to` were made while `st`, written where `env` is, was worked out.
    pub(crate) fn note_origin(
        &mut self,
        from: usize,
        to: usize,
        st: &Rc<ast::Statement>,
        env: &Env,
    ) {
        if from < to {
            let file = file_of(env);
            self.origins.push((from, to, st.clone(), file));
        }
    }

    /// The text of a file: the program's (`program`), an included file's, or the library's.
    pub(crate) fn file_text(&self, file: InFile, program: &str) -> Rc<str> {
        match file {
            InFile::Program => program.into(),
            InFile::Scope(k) => self.scope_texts.get(k).cloned().flatten().unwrap_or_default(),
            InFile::Library => super::library::LIBRARY_SOURCE.into(),
        }
    }

    /// The statement a term was made in, and its file: the innermost (noted first) that
    /// covers it.
    pub(crate) fn origin_of(&self, t: TermId) -> Option<(Rc<ast::Statement>, InFile)> {
        let t = t as usize;
        self.origins
            .iter()
            .find(|(a, b, _, _)| *a <= t && t < *b)
            .map(|x| (x.2.clone(), x.3))
    }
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

/// The file the scope `env` is in.
pub(crate) fn file_of(env: &Env) -> InFile {
    match env.root {
        Root::Scope(k) => InFile::Scope(k as usize),
        Root::Library => InFile::Library,
        Root::File | Root::Other => InFile::Program,
    }
}

/// The statements of a struct's pieces about `f`, each with the file it is written in.
fn field_statements_in(sv: &StructV, f: &str) -> Vec<(Rc<ast::Statement>, InFile)> {
    let mut out = Vec::new();
    for p in sv.pieces.iter() {
        if let Piece::Lit { lit, skip, env, .. } = p {
            if skip.contains(f) {
                continue;
            }
            for st in &lit.stmts {
                if let ast::Left::Pattern(pt) = &st.left {
                    if pt.names().iter().any(|n| n.name == f) {
                        out.push((st.clone(), file_of(env)));
                    }
                }
            }
        }
    }
    out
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
    /// The names given to the members a walk writes (`[m * 2 for m in xs]`), by template.
    params: HashMap<(usize, usize), String>,
    /// How many steps have been written: a step is written where it is used, so a value
    /// whose steps are shared many times over can be far too long to write (`WRITTEN_MAX`).
    written: usize,
    /// The value being written and the names of its paths, when the paths of its fields are
    /// looked for as terms are written (`what_is_left`) rather than all at once.
    lazy_paths: Option<(TermId, HashMap<TermId, String>)>,
}

/// The most steps written out for one question: past it, what is left is said to be too long
/// to write (a page of many elements chosen as the program runs can be millions of steps
/// written out, though each is worked out once).
const WRITTEN_MAX: usize = 200_000;

fn err_text(e: Error) -> Error {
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
        // a template is a `Str`, written as the text it is (`templates.rs`)
        if let Some(t) = self.ev.template_text_quiet(v) {
            return self.is_known(&t, depth);
        }
        match v {
            V::Val(_) => true,
            V::Struct(sv) if depth < 6 => {
                let sv = sv.clone();
                for f in sv.fields() {
                    match self.ev.field(&sv, &f, self.span) {
                        Ok(x) if self.ev.is_computation(&x, self.span) => {}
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
        let fresh = def.fresh(&self.ev.made);
        let all = fresh.fields();
        let mut out = Vec::new();
        for f in sorted_fields(all.clone()) {
            if self.ev.field_is_computation(&fresh, &f, self.span) {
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
                let mut fx: Vec<String> = Vec::new();
                for f in x.fields() {
                    if !self.ev.field_is_computation(x, &f, self.span) {
                        fx.push(f);
                    }
                }
                let mut fy: Vec<String> = Vec::new();
                for f in y.fields() {
                    if !self.ev.field_is_computation(y, &f, self.span) {
                        fy.push(f);
                    }
                }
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
        if let Some(t) = self.ev.template_text_quiet(v) {
            return self.known(&t, depth);
        }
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
                    let x = self.ev.field(&sv, &f, self.span)?;
                    if self.ev.is_computation(&x, self.span) {
                        continue;
                    }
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

    /// `Definition: { fields it leaves to give }`, or `{ every field }`.
    fn struct_text(&mut self, sv: &Rc<StructV>, depth: u32, at: Option<&str>) -> R<String> {
        let (prefix, fields) = match self.made_from(sv) {
            Some((n, d)) => (format!("{n}: "), self.left_to_give(&d)),
            None => (
                String::new(),
                {
                    let mut fs = Vec::new();
                    for f in sorted_fields(sv.fields()) {
                        if !self.ev.field_is_computation(sv, &f, self.span) {
                            fs.push(f);
                        }
                    }
                    fs
                },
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
                .trim_end_matches(": {}")
                .to_string()
        } else {
            format!("{prefix}{{ {} }}", parts.join(", "))
        })
    }

    /// What is left of a value that may still wait. `at` names a constant made for a known
    /// struct inside it.
    fn left(&mut self, v: &V, depth: u32, at: Option<&str>) -> R<String> {
        if let Some(t) = self.ev.template_text_quiet(v) {
            return self.left(&t, depth, at);
        }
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
            V::Choice(..) => {
                let text = match self.ev.term_of(v) {
                    Some(t) => self.term(t, 0),
                    None => "_".into(),
                };
                Ok(if may_be_nothing(v) {
                    format!("{text} (or nothing)")
                } else {
                    text
                })
            }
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
        if let Some((i, syms)) = &self.lazy_paths {
            if let Some(p) = path_text(self.ev, t, *i, syms).filter(|p| !p.is_empty()) {
                self.paths.insert(t, p.clone());
                return p;
            }
        }
        self.written += 1;
        if self.written > WRITTEN_MAX {
            return "…".into();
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
                (Op::ToF64, [x]) => format!("{}.f64", self.term(*x, 9)),
                (Op::ToF32, [x]) => format!("{}.f32", self.term(*x, 9)),
                (Op::Len, [x]) => format!("{}.len", self.term(*x, 9)),
                (Op::Abs, [x]) => format!("{}.abs", self.term(*x, 9)),
                (op, args) => self.prim(op, &args, prec),
            },
            Term::Select(c, a, b) => {
                let (c, a, b) = (self.term(c, 0), self.term(a, 0), self.term(b, 0));
                format!("match {c} {{ true => {a}, false => {b} }}")
            }
            // which kind of value `x` is, as the language asks it: `x is Set`
            Term::TagIs(x, key) => {
                let set = match key {
                    TagKey::Rational => "Rational".to_string(),
                    TagKey::F64 => "F64".to_string(),
                    TagKey::F32 => "F32".to_string(),
                    TagKey::Str => "Str".to_string(),
                    TagKey::Map => "{}".to_string(),
                    TagKey::User(k) => self
                        .ev
                        .cx
                        .tags
                        .iter()
                        .find(|d| d.id == k)
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| "an id".into()),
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
                    TagKey::Site => "a value made with `id`".to_string(),
                };
                format!("({} is {set})", self.term(x, 9))
            }
            Term::Extern(i, args) => {
                let a: Vec<String> = args.iter().map(|x| self.term(*x, 0)).collect();
                format!("{}[[{}]]", self.ev.cx.extern_fns[i].name, a.join(", "))
            }
            Term::Param(tpl, i) => match self.params.get(&(tpl, i)) {
                Some(n) => n.clone(),
                None => "_".into(),
            },
            Term::Sym(_) | Term::Port(_) => "_".into(),
            Term::KeyIn(x, k) => {
                let k = match k {
                    Value::Kw(n) => n.to_string(),
                    other => fmt_value(&other),
                };
                format!("({} is {{ {k}: _ }})", self.term(x, 9))
            }
            Term::Same(a, b) => format!(
                "same[{{ a: {}, b: {} }}]",
                self.term(a, 0),
                self.term(b, 0)
            ),
            Term::MkRecord(es) => {
                // positions 0, 1, … are a list; names are a struct
                let positions = es.iter().enumerate().all(
                    |(i, (k, _))| matches!(k, Value::Num(r) if *r == std::rc::Rc::new(crate::value::rat(i as i64))),
                );
                let parts: Vec<String> = es
                    .iter()
                    .map(|(k, v)| {
                        let v = self.term(*v, 0);
                        if positions {
                            v
                        } else {
                            match k {
                                Value::Kw(n) => format!("{n}: {v}"),
                                other => format!("{}: {v}", fmt_value(other)),
                            }
                        }
                    })
                    .collect();
                if positions {
                    format!("[{}]", parts.join(", "))
                } else {
                    format!("{{ {} }}", parts.join(", "))
                }
            }
            Term::Each(kind, tpl, args) => self.each(kind, tpl, &args),
            Term::Call(tpl, args) => self.call(tpl, &args),
        }
    }

    /// A name for the member a walk's template reads, not used by an enclosing walk.
    fn member_name(&mut self, tpl: usize) -> String {
        if let Some(n) = self.params.get(&(tpl, 0)) {
            return n.clone();
        }
        let taken: Vec<String> = self.params.values().cloned().collect();
        let n = ["m", "n", "o", "p", "q"]
            .iter()
            .map(|s| s.to_string())
            .find(|s| !taken.contains(s))
            .unwrap_or_else(|| format!("m{tpl}"));
        self.params.insert((tpl, 0), n.clone());
        n
    }

    /// A walk that runs as the program runs, as the `for` it is (section 7).
    fn each(&mut self, kind: crate::cx::EachKind, tpl: usize, args: &[TermId]) -> String {
        use crate::cx::EachKind as K;
        let (Some(coll), Some(body)) = (args.first(), self.ev.cx.templates[tpl].body) else {
            return "…".into();
        };
        let m = self.member_name(tpl);
        let coll = self.term(*coll, 0);
        let body_text = self.term(body, 0);
        self.params.remove(&(tpl, 0));
        match kind {
            K::Map => format!("[{body_text} for {m} in {coll}]"),
            K::Filter => format!("[{m} for [{m}, true] in [[{m}, {body_text}] for {m} in {coll}]]"),
            K::All => format!("([{body_text} for {m} in {coll}] is [true; _])"),
            K::FlatMap => format!("[x for {m} in {coll} for x in {body_text}]"),
            K::Dfa(i) => format!("({coll} is {})", self.ev.cx.dfas[i].text),
        }
    }

    /// A struct that combines with itself, worked out as the program runs: the struct given
    /// its fields, and the field read (section 8).
    fn call(&mut self, tpl: usize, args: &[TermId]) -> String {
        let field = self.ev.cx.templates[tpl].name.clone();
        // a rule that reads its own members: the read at the key (`fib[n - 1]`)
        if let Some((owner, _)) = self.ev.rule_calls.get(&tpl).cloned() {
            let at = args.first().map(|a| self.term(*a, 0)).unwrap_or_default();
            return format!("{owner}[{at}]");
        }
        let (name, given) = match self.ev.call_texts.get(&tpl).cloned() {
            Some((keys, given)) => (self.struct_name(&keys), given),
            None => (None, vec![]),
        };
        let parts: Vec<String> = given
            .iter()
            .zip(args.iter())
            .map(|(g, a)| format!("{g}: {}", self.term(*a, 0)))
            .collect();
        match name {
            Some(n) => format!("({n}: {{ {} }}).{field}", parts.join(", ")),
            None => format!("(…: {{ {} }}).{field}", parts.join(", ")),
        }
    }

    /// The name of the definition made of these literals, when there is one.
    fn struct_name(&mut self, keys: &[usize]) -> Option<String> {
        for d in self.ev.defs.clone() {
            if let super::eval::DefState::Done(V::Struct(sv)) = &*d.state.borrow() {
                if sv.lit_keys() == keys {
                    return Some(d.name.clone());
                }
            }
        }
        None
    }

    /// A step of the library's stores (section 10), written as what the language says.
    fn prim(&mut self, op: Op, args: &[TermId], prec: u8) -> String {
        use crate::value::{ListOp, TextOp};
        let a: Vec<String> = args.iter().map(|x| self.term(*x, 9)).collect();
        let a0: Vec<String> = args.iter().map(|x| self.term(*x, 0)).collect();
        // (a map's entry: `m[k]`, `None` where it has none, OPEN_QUESTIONS 159)
        let get = |m: &str, k: &str| format!("{m}[{k}]");
        let paren = |s: String| if prec > 0 { format!("({s})") } else { s };
        match (op, a.as_slice()) {
            (Op::Quot, [x, y]) => format!("({x} / {y}).floor"),
            (Op::IsWhole, [x]) => format!("({x} is Int)"),
            (Op::Len | Op::TextLen, [x]) => format!("{x}.len"),
            (Op::Has, [_, _]) => format!("not ({} is None)", get(&a0[0], &a0[1])),
            (Op::Index | Op::At, [x, _]) => format!("{x}[{}]", a0[1]),
            (Op::MapAt, [_, _]) => get(&a0[0], &a0[1]),
            (Op::Push, [x, _]) => format!("[..{x}, {}]", a0[1]),
            (Op::Concat, [x, y]) => format!("[..{x}, ..{y}]"),
            (Op::Assoc, [m, _, _]) => format!(
                "{{ self[k for [k, v] in [..[p for p in {m}], [{}, {}]]]: v }}",
                a0[1], a0[2]
            ),
            (Op::Keys, [m]) => format!("[k for [k, _] in {m}]"),
            (Op::Text(TextOp::Split), [_, _]) => {
                format!("(split: {{ text: {}, by: {} }}).parts", a0[0], a0[1])
            }
            (Op::Text(TextOp::Join), [_, _]) => {
                format!("(join: {{ parts: {}, by: {} }}).text", a0[0], a0[1])
            }
            (Op::Text(TextOp::Trim), [x]) => format!("{x}.trim"),
            (Op::Text(TextOp::Upper), [x]) => format!("{x}.upper"),
            (Op::Text(TextOp::Lower), [x]) => format!("{x}.lower"),
            (Op::Text(TextOp::Chars), [x]) => format!("{x}.chars"),
            (Op::Text(TextOp::Replace), [_, _, _]) => format!(
                "(replace: {{ text: {}, this: {}, with: {} }}).text_after",
                a0[0], a0[1], a0[2]
            ),
            (Op::Text(TextOp::Matches), [x, _]) => {
                let re = match &self.ev.cx.terms[args[1] as usize] {
                    Term::Const(Value::Str(r)) => format!("r\"{r}\""),
                    _ => a0[1].clone(),
                };
                paren(format!("{x} is {re}"))
            }
            (Op::List(ListOp::Sum), [x]) => format!("{x}.sum"),
            (Op::List(ListOp::Product), [x]) => format!("{x}.product"),
            (Op::List(ListOp::Min), [x]) => format!("{x}.min"),
            (Op::List(ListOp::Max), [x]) => format!("{x}.max"),
            (Op::List(ListOp::Sort), [x]) => format!("{x}.sorted"),
            (Op::List(ListOp::Reversed), [x]) => format!("{x}.reversed"),
            (Op::List(ListOp::Enumerated), [x]) => format!("{x}.enumerated"),
            (Op::List(ListOp::Pairs), [x]) => format!("{x}.pairs"),
            (Op::List(ListOp::IsUnique), [x]) => format!("{x}.is_unique"),
            (Op::List(ListOp::Distinct), [_]) => format!("(in {}).members", a0[0]),
            (Op::List(ListOp::Contains), [_, _]) => paren(format!("{} is in {}", a0[1], a0[0])),
            (Op::List(ListOp::ToMap), [_]) => format!("{{ self[k for [k, v] in {}]: v }}", a0[0]),
            // (no name with two values: the names of the pairs, each pair once, are each once)
            (Op::List(ListOp::UniqueKeys), [x]) => format!("[k for [k, _] in {x}.distinct].is_unique"),
            (Op::List(ListOp::Range), [_, _]) => format!("({}..{})", a0[0], a0[1]),
            (Op::List(ListOp::Slice), [x, _, _]) => format!("{x}[{}..{}]", a0[1], a0[2]),
            (Op::Format, [_, ..]) => format!(
                "format[{{ text: {}, with: [{}] }}]",
                a0[0],
                a0[1..].join(", ")
            ),
            // the operators the term writer writes itself, given the wrong number of inputs
            _ => "…".into(),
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
            } else if let Some(n) = w.ev.sym_names.get(&t) {
                // a name of the file read as a value: that input
                ("input".into(), n.clone(), vec![])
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
            let (line, statement) = match w.ev.origin_of(t) {
                Some((st, file)) => {
                    let text = w.ev.file_text(file, w.src);
                    (
                        ast::line(st.span),
                        span_text(&text, st.span).unwrap_or_default(),
                    )
                }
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
    let fresh = sv.fresh(&ev.made);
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
        let v = ev.field(&fresh, &f, span)?;
        if ev.is_computation(&v, span) {
            continue;
        }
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
        let Ok(V::Struct(s2)) = ev.field(sv, &f, Span::call_site()) else {
            continue;
        };
        if ev.is_computation(&V::Struct(s2.clone()), Span::call_site()) {
            continue;
        }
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
    fn writer_value(&self, path: &str) -> Result<(V, Option<TermId>), Error> {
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
    pub fn what_is_left(&self, path: &str) -> Result<String, Error> {
        // what is left is what Rust is left with: the value narrowed by its inputs, each field
        // nobody narrows one value given later (`Ev::choosing`, OPEN_QUESTIONS 95)
        self.ev.borrow_mut().choosing += 1;
        let r = self.what_is_left_given(path);
        self.ev.borrow_mut().choosing -= 1;
        r
    }

    fn what_is_left_given(&self, path: &str) -> Result<String, Error> {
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
            params: HashMap::new(),
            written: 0,
            lazy_paths: None,
        };
        // every term that is a path of fields of the value is written as that path (asked of
        // each term as it is written: the evaluator may have made millions)
        if let Some(i) = inst {
            w.lazy_paths = Some((i, syms.clone()));
        }
        let name = path.replace('.', "_");
        let body = match &v {
            // the struct being run: given fields as written, computed ones as what is left
            V::Struct(sv) if !w.is_known(&v, 0) => {
                let sv = sv.clone();
                let mut parts = Vec::new();
                for f in sorted_fields(sv.fields()) {
                    let x = w.ev.field(&sv, &f, w.span).map_err(err_text)?;
                    if w.ev.is_computation(&x, w.span) {
                        continue;
                    }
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
                        // written in the file of the piece that says it (an included
                        // file's struct is cut from that file's text)
                        field_statements_in(&sv, &f)
                            .first()
                            .and_then(|(st, file)| {
                                span_text(&w.ev.file_text(*file, &self.source), st.right.span)
                            })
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
        if w.written > WRITTEN_MAX {
            return Err(Error::new(
                "E-UNSUPPORTED",
                Span::call_site(),
                format!("what is left of `{path}` is too long to write out: more than {WRITTEN_MAX} steps, each written where it is used (ask for one of its fields)"),
            ));
        }
        let mut out = String::new();
        for (n, t) in &w.consts {
            out.push_str(&format!("{n}: {t};\n\n"));
        }
        out.push_str(&format!("{name}: {body};\n"));
        Ok(out)
    }

    /// The steps left of the value at `path` (its fields not known), each with the statement
    /// it came from: what a node of the graph expands to (section 13).
    pub fn steps(&self, path: &str) -> Result<Vec<Step>, Error> {
        // what is left, read as `what_is_left` reads it: each field nobody narrows one value
        // given later (`Ev::choosing`, OPEN_QUESTIONS 95)
        self.ev.borrow_mut().choosing += 1;
        let r = self.steps_given(path);
        self.ev.borrow_mut().choosing -= 1;
        r
    }

    fn steps_given(&self, path: &str) -> Result<Vec<Step>, Error> {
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
                        if let Ok(y) = ev.field(sv, &f, Span::call_site()) {
                            if ev.is_computation(&y, Span::call_site()) {
                                continue;
                            }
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
            params: HashMap::new(),
            written: 0,
            lazy_paths: None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{ListOp, TextOp};

    /// Every step of the stores, with how many inputs it takes. The `match` has no `_`, so a
    /// new step does not build until it is listed here, and so written as language.
    fn every_op() -> Vec<(Op, usize)> {
        let all = [
            Op::Add,
            Op::Sub,
            Op::Mul,
            Op::Div,
            Op::Quot,
            Op::Rem,
            Op::Neg,
            Op::Abs,
            Op::Lt,
            Op::Le,
            Op::Eq,
            Op::Not,
            Op::IsWhole,
            Op::ToF64,
            Op::ToF32,
            Op::Len,
            Op::Has,
            Op::Index,
            Op::At,
            Op::MapAt,
            Op::Push,
            Op::Concat,
            Op::Assoc,
            Op::Keys,
            Op::TextLen,
            Op::Text(TextOp::Split),
            Op::Text(TextOp::Join),
            Op::Text(TextOp::Trim),
            Op::Text(TextOp::Upper),
            Op::Text(TextOp::Lower),
            Op::Text(TextOp::Replace),
            Op::Text(TextOp::Chars),
            Op::Text(TextOp::Matches),
            Op::List(ListOp::Sum),
            Op::List(ListOp::Product),
            Op::List(ListOp::Min),
            Op::List(ListOp::Max),
            Op::List(ListOp::Sort),
            Op::List(ListOp::Reversed),
            Op::List(ListOp::Distinct),
            Op::List(ListOp::Contains),
            Op::List(ListOp::ToMap),
            Op::List(ListOp::UniqueKeys),
            Op::List(ListOp::Enumerated),
            Op::List(ListOp::Pairs),
            Op::List(ListOp::IsUnique),
            Op::List(ListOp::Range),
            Op::List(ListOp::Slice),
            Op::Format,
        ];
        all.into_iter()
            .map(|op| {
                let n = match op {
                    Op::Neg
                    | Op::Abs
                    | Op::Not
                    | Op::IsWhole
                    | Op::ToF64
                    | Op::ToF32
                    | Op::Len
                    | Op::Keys
                    | Op::TextLen => 1,
                    Op::Add
                    | Op::Sub
                    | Op::Mul
                    | Op::Div
                    | Op::Quot
                    | Op::Rem
                    | Op::Lt
                    | Op::Le
                    | Op::Eq
                    | Op::Has
                    | Op::Index
                    | Op::At
                    | Op::MapAt
                    | Op::Push
                    | Op::Concat
                    | Op::Format => 2,
                    Op::Assoc => 3,
                    Op::Text(t) => match t {
                        TextOp::Trim | TextOp::Upper | TextOp::Lower | TextOp::Chars => 1,
                        TextOp::Split | TextOp::Join | TextOp::Matches => 2,
                        TextOp::Replace => 3,
                    },
                    Op::List(l) => match l {
                        ListOp::Sum
                        | ListOp::Product
                        | ListOp::Min
                        | ListOp::Max
                        | ListOp::Sort
                        | ListOp::Reversed
                        | ListOp::Distinct
                        | ListOp::ToMap
                        | ListOp::UniqueKeys
                        | ListOp::Enumerated
                        | ListOp::Pairs
                        | ListOp::IsUnique => 1,
                        ListOp::Contains | ListOp::Range => 2,
                        ListOp::Slice => 3,
                    },
                };
                (op, n)
            })
            .collect()
    }

    #[test]
    fn every_step_is_written_as_language() {
        let p = crate::Source::text("x: 1;").evaluate().unwrap();
        let mut ev = p.ev.borrow_mut();
        let inputs: Vec<TermId> = (0..3)
            .map(|i| {
                ev.cx
                    .const_term(Value::Str(std::rc::Rc::from(format!("a{i}").as_str())))
            })
            .collect();
        let mut w = Writer {
            ev: &mut ev,
            src: "",
            consts: vec![],
            paths: HashMap::new(),
            span: Span::call_site(),
            computes: HashMap::new(),
            params: HashMap::new(),
            written: 0,
            lazy_paths: None,
        };
        for (op, n) in every_op() {
            let t =
                w.ev.cx
                    .term(Term::Prim(op, inputs[..n].to_vec()), crate::types::any());
            let text = w.term(t, 0);
            assert!(!text.contains('…'), "{op:?} has no language form: {text}");
            for bad in ["(\"a0\", ", "Prim", "list(", "text("] {
                assert!(!text.contains(bad), "{op:?} is written {text}");
            }
        }
    }
}

/// Whether a value chosen as the program runs may be nothing: one of its choices is.
fn may_be_nothing(v: &V) -> bool {
    match v {
        V::Never | V::Guarded(..) => true,
        V::Choice(_, a, b) => may_be_nothing(a) || may_be_nothing(b),
        _ => false,
    }
}
