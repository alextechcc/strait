//! Members a statement gives every value of a set (OPEN_QUESTIONS 149): a pattern may begin the
//! path on a statement's left, and the names it makes stand for each value of its set, as a
//! rule key's do. `(s: {}).self: s;`, in the prelude, reads "for each struct `s`, its `self`
//! is `s`": every struct has a member `self`, the struct itself.
//!
//! Such a member is a field like any other, for every value the pattern fits:
//!
//! - read from outside, `p.self` (`owner_member`, asked where a struct says nothing of the
//!   field itself, and met with what it says where it does);
//! - walked: `[k for [k, _] in p]` lists it (`walked_fields`), and so does a walk of a set
//!   (`[k for [k, _] in {}]` is `["self"]`: what every struct has);
//! - a name in the braces of every struct the set holds, whichever struct that is: a member
//!   given to every struct (`every`) is a name in any braces, and `^self` is the struct one
//!   out (`Ev::meaning`).
//!
//! A member that is the struct itself (`itself`: the statement's value is the pattern's own
//! name) is the struct, so what braces say of it they say of the struct: `self: X` in braces
//! narrows the struct by `X`, a piece of it read in the braces' scope (`make_struct`), and
//! `self[k: …]: …` gives the struct a rule over its own keys.
//!
//! Nothing here knows a name: the members, which of them every struct has and which are the
//! struct itself are read from the statements.

use super::eval::{Ev, R};
use super::val::*;
use crate::value::Value;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

/// A statement whose path begins with a pattern, `(p: S).a.b: value`.
pub struct OwnerRule {
    pub stmt: Rc<ast::Statement>,
    /// `p: S`.
    pub pattern: ast::Pattern,
    /// The name the pattern gives the whole value, when it is a name narrowed by a set (`s` of
    /// `s: {}`), or the name alone.
    pub name: Option<String>,
    /// The fields after the pattern: the first is the member given, those after it its
    /// fields (`a`, then `b`).
    pub path: Vec<String>,
    /// The scope the statement is written in.
    pub env: Env,
    /// Whether the pattern fits every struct (its set holds every struct and its name says
    /// nothing more), so it is asked of no struct.
    pub every: bool,
}

/// The statements whose path begins with a pattern, and what follows from them.
#[derive(Default)]
pub struct Owners {
    /// Each statement, with the scope it is written in, until `settle_owners` reads them.
    pub pending: Vec<(Rc<ast::Statement>, Env)>,
    pub rules: Vec<Rc<OwnerRule>>,
    /// The first field of each rule's path: the names that may be members so given.
    pub names: BTreeSet<String>,
    /// The members every struct has: names in the braces of every struct.
    pub every: BTreeSet<String>,
    /// The same, kept once (set with `every`).
    pub every_syms: Vec<Sym>,
    /// Of those, the members that are the struct itself.
    pub itself: BTreeSet<String>,
    /// The rules being asked of a struct (`owner_binds`), by the rule and the struct: a rule
    /// asked again while it is asked of the same struct does not give its member there.
    asking: Vec<(usize, usize)>,
}

impl Owners {
    /// Whether `name` is a member every struct has, a name in every struct's braces.
    pub fn every_has(&self, name: &str) -> bool {
        !self.every.is_empty() && self.every.contains(name)
    }
    /// `every_has`, of a name kept once.
    #[inline]
    pub fn every_has_sym(&self, name: Sym) -> bool {
        !self.every.is_empty() && self.every_syms.contains(&name)
    }
}

impl Ev {
    /// Reads the statements whose path begins with a pattern: each one's pattern, whether it
    /// fits every struct, and which members are the struct itself. Done once, after every
    /// file is loaded and before anything is worked out.
    pub(crate) fn settle_owners(&mut self) -> R<()> {
        let pending = std::mem::take(&mut self.owners.pending);
        for (stmt, env) in pending {
            let Some((pattern, fields)) = stmt.owner_path() else { continue };
            let path: Vec<String> = fields.iter().map(|n| n.name.to_string()).collect();
            let (name, set) = match &pattern.kind {
                ast::PatternKind::Within { pattern: inner, set } => match &inner.kind {
                    ast::PatternKind::Name(n) => (Some(n.name.to_string()), Some(set.clone())),
                    ast::PatternKind::Any => (None, Some(set.clone())),
                    _ => (None, None),
                },
                _ => (None, None),
            };
            // (braces that say nothing, `{}`, are every struct: decided where they are written,
            // with nothing worked out before the program is; a pattern over any other set is
            // asked of each struct, `owner_binds`)
            let every = matches!(&set, Some(s) if matches!(&s.kind, ast::ExprKind::Struct { entries } if entries.is_empty()));
            let itself = every
                && path.len() == 1
                && matches!(&stmt.right.kind, ast::ExprKind::Name(n) if name.as_deref().is_some_and(|x| n.name == x));
            self.owners.names.insert(path[0].clone());
            if every {
                self.owners.every.insert(path[0].clone());
                self.owners.every_syms.push(Sym::new(&path[0]));
            }
            if itself {
                self.owners.itself.insert(path[0].clone());
            }
            self.owners.rules.push(Rc::new(OwnerRule { stmt, pattern, name, path, env, every }));
        }
        super::strict::set_every_struct(&self.owners.every);
        Ok(())
    }

    /// The member `f` the statements whose path begins with a pattern give `sv`, when one of
    /// them is about `f` and its pattern fits `sv`: what the statement says, worked out with the
    /// pattern's names standing for `sv` (and, for a longer path, a struct that has the rest of
    /// the path). Two such statements about one member meet.
    pub(crate) fn owner_member(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<Option<V>> {
        self.owner_member_at(&V::Struct(sv.clone()), Rc::as_ptr(sv) as usize, f, span)
    }

    /// The member `f` such statements give a value that is no struct (a text, a number, a
    /// list), as they give a struct's: `(t: Str).lines: …;` gives every text its `lines`. A
    /// pattern over every struct (`(s: {}).self`) is about structs, so it gives nothing here.
    pub(crate) fn owner_member_of_value(&mut self, v: &V, f: &str, span: Span) -> R<Option<V>> {
        if !self.owners.names.contains(f) || matches!(v, V::Struct(_)) {
            return Ok(None);
        }
        // (a map is a struct whose names arrive while the program runs: what every struct has,
        // it has)
        if let V::Map(m) = v {
            return self.owner_member_at(v, Rc::as_ptr(m) as usize, f, span);
        }
        // (where the value is kept, while its pattern is asked: a text's characters)
        let at = match v {
            V::Val(Value::Str(s)) => s.as_ptr() as usize,
            other => other as *const V as usize,
        };
        self.owner_member_at(v, at, f, span)
    }

    fn owner_member_at(&mut self, whole: &V, at: usize, f: &str, span: Span) -> R<Option<V>> {
        if !self.owners.names.contains(f) {
            return Ok(None);
        }
        let mut acc: Option<V> = None;
        for (i, r) in self.owners.rules.clone().into_iter().enumerate() {
            if r.path[0] != f {
                continue;
            }
            // (a value that may be one of many, some of them structs: the structs of it, as a
            // field narrowed by `{}` is)
            let mut whole = whole.clone();
            if r.every && !matches!(whole, V::Struct(_) | V::Map(_)) {
                if matches!(whole, V::Val(_) | V::List(_) | V::Gen(..)) {
                    continue;
                }
                let set = self.pat_set(&r.pattern, &r.env)?;
                whole = self.meet(whole, set, span)?;
                if !matches!(whole, V::Struct(_)) {
                    continue;
                }
            }
            let whole = &whole;
            let Some(m) = self.owner_binds(i, &r, whole, at, span)? else { continue };
            let env = push(&r.env, Frame::Local(m));
            let mut v = self.eval(&r.stmt.right, &env)?;
            for g in r.path[1..].iter().rev() {
                v = V::Struct(StructV::new(vec![Piece::Given { name: graph_syntax::book::Sym::new(&g), val: v }], None, &self.made));
            }
            acc = Some(match acc {
                None => v,
                Some(a) => self.meet(a, v, span)?,
            });
        }
        Ok(acc)
    }

    /// The names the rule's pattern makes for `whole` (kept at `at`), when it fits `whole`.
    fn owner_binds(&mut self, i: usize, r: &OwnerRule, whole: &V, at: usize, span: Span) -> R<Option<Locals>> {
        let mut m = Locals::default();
        if r.every {
            if let Some(n) = &r.name {
                m.insert(graph_syntax::book::Sym::new(&n), whole.clone());
            }
            return Ok(Some(m));
        }
        let key = (i, at);
        if self.owners.asking.contains(&key) {
            return Ok(None);
        }
        self.owners.asking.push(key);
        let mut out = Vec::new();
        let fit = self.walk(whole, &r.pattern, &r.env, &mut out, true);
        self.owners.asking.retain(|k| *k != key);
        let _ = span;
        if fit? != Fit::Yes {
            return Ok(None);
        }
        for (n, v) in out {
            m.insert(n, v);
        }
        Ok(Some(m))
    }

    /// Whether a statement whose path begins with a pattern gives `sv` the member `f`.
    pub(crate) fn owner_gives(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<bool> {
        if !self.owners.names.contains(f) {
            return Ok(false);
        }
        if self.owners.every.contains(f) {
            return Ok(true);
        }
        for (i, r) in self.owners.rules.clone().into_iter().enumerate() {
            if r.path[0] == f && self.owner_binds(i, &r, &V::Struct(sv.clone()), Rc::as_ptr(sv) as usize, span)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The members the statements whose path begins with a pattern give `sv`, by name.
    pub(crate) fn owner_names(&mut self, sv: &Rc<StructV>, span: Span) -> R<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        for (i, r) in self.owners.rules.clone().into_iter().enumerate() {
            if out.contains(&r.path[0]) {
                continue;
            }
            if r.every || self.owner_binds(i, &r, &V::Struct(sv.clone()), Rc::as_ptr(sv) as usize, span)?.is_some() {
                out.insert(r.path[0].clone());
            }
        }
        Ok(out)
    }

    /// The names a walk of `sv` gives: its fields, and the members such statements give it.
    pub(crate) fn walked_fields(&mut self, sv: &Rc<StructV>, span: Span) -> R<std::collections::BTreeSet<String>> {
        let mut fs = sv.fields();
        if !self.owners.rules.is_empty() {
            fs.extend(self.owner_names(sv, span)?);
        }
        Ok(fs)
    }
}
