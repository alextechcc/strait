//! From the residual program to the graph (spec section 14): representations (12.4, 15.5),
//! slots, guards, nodes and levels.

use crate::cx::*;
use crate::eval::Tri;
use crate::facts::V3;
use crate::types::{num_kind, NumKind};
use crate::value::*;
use crate::GraphExport;
use proc_macro2::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
    I128,
    U8,
    U16,
    U32,
    U64,
}

impl IntTy {
    pub fn name(self) -> &'static str {
        match self {
            IntTy::I8 => "i8",
            IntTy::I16 => "i16",
            IntTy::I32 => "i32",
            IntTy::I64 => "i64",
            IntTy::I128 => "i128",
            IntTy::U8 => "u8",
            IntTy::U16 => "u16",
            IntTy::U32 => "u32",
            IntTy::U64 => "u64",
        }
    }
    /// A signed type that holds every value of this one.
    pub fn compute(self) -> IntTy {
        match self {
            IntTy::U8 => IntTy::I16,
            IntTy::U16 => IntTy::I32,
            IntTy::U32 => IntTy::I64,
            IntTy::U64 => IntTy::I128,
            s => s,
        }
    }
    pub fn from_sized(bits: u32, signed: bool) -> IntTy {
        match (bits, signed) {
            (8, true) => IntTy::I8,
            (16, true) => IntTy::I16,
            (32, true) => IntTy::I32,
            (64, true) => IntTy::I64,
            (128, true) => IntTy::I128,
            (8, false) => IntTy::U8,
            (16, false) => IntTy::U16,
            (32, false) => IntTy::U32,
            _ => IntTy::U64,
        }
    }
    pub fn sized_name(self) -> &'static str {
        match self {
            IntTy::I8 => "Int8",
            IntTy::I16 => "Int16",
            IntTy::I32 => "Int32",
            IntTy::I64 => "Int64",
            IntTy::I128 => "Int128",
            IntTy::U8 => "UInt8",
            IntTy::U16 => "UInt16",
            IntTy::U32 => "UInt32",
            IntTy::U64 => "UInt64",
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Repr {
    Int(IntTy),
    F64,
    F32,
    Bool,
    Str,
    Site,
    /// A payload-less tag.
    Unit(usize),
    /// A user tag with a payload: a generated struct.
    Tag(usize),
    Mismatch,
    /// A missing key, of the given representation.
    Missing(Box<Repr>),
    Tuple(Vec<Repr>),
    /// A type declared as a map with open fields: a generated struct with those fields.
    Record(usize),
    Vector(Box<Repr>),
    Map(Box<Repr>, Box<Repr>),
    Option(Box<Repr>),
    Result(Box<Repr>, Box<Repr>),
    Sourced(Box<Repr>),
    Enum(usize),
    /// A closed set of known values: a generated field-less enum.
    Alts(usize),
    Extern(usize),
    Never,
}

fn int_for(lo: &Rat, hi: &Rat) -> Option<IntTy> {
    for (bits, ty) in [(32, IntTy::I32), (64, IntTy::I64), (128, IntTy::I128)] {
        if *lo >= -pow2(bits - 1) && *hi <= pow2(bits - 1) - rat(1) {
            return Some(ty);
        }
    }
    None
}

impl Cx {
    pub fn is_failure_repr(&self, r: &Repr) -> bool {
        match r {
            Repr::Mismatch | Repr::Missing(_) => true,
            Repr::Unit(k) | Repr::Tag(k) => self.tags[*k].failure,
            _ => false,
        }
    }

    /// The Rust representation of a type (spec 12.4 and 15.5).
    pub fn repr_of(&mut self, d: &Rc<Desc>, span: Span) -> R<Repr> {
        if let Some(k) = num_kind(d) {
            return match k {
                NumKind::F64 => Ok(Repr::F64),
                NumKind::F32 => Ok(Repr::F32),
                NumKind::Exact => {
                    if let Some((bits, signed)) = self.sized_of(d) {
                        return Ok(Repr::Int(IntTy::from_sized(bits, signed)));
                    }
                    let (iv, whole) = match &**d {
                        Desc::Union(ms) => {
                            let mut acc: Option<(crate::facts::Iv, bool)> = None;
                            for m in ms {
                                let (i, w) = self.desc_iv(m, span)?;
                                acc = Some(match acc {
                                    None => (i, w),
                                    Some((a, aw)) => (a.hull(&i), aw && w),
                                });
                            }
                            acc.unwrap()
                        }
                        _ => self.desc_iv(d, span)?,
                    };
                    match (&iv.lo, &iv.hi, whole) {
                        (Some(l), Some(h), true) => int_for(l, h).map(Repr::Int).ok_or(()),
                        _ => Err(()),
                    }
                    .or_else(|_| {
                        err("E-UNBOUNDED", span, format!("a run-time exact number must be proven whole and within 128 bits; this one has type `{d}`. Say a sized set such as `Int32` for it, narrow it with `match`, or use `wrap` or `saturate`"))
                    })
                }
            };
        }
        if *d == self.d_bool {
            return Ok(Repr::Bool);
        }
        // a declared type whose fields all have Rust types is a struct of its own
        if let Desc::Refine(base, Value::Fn(c)) = &**d {
            if let (Some(name), Desc::MapT(mt)) = (c.def.name.as_deref().and_then(|n| n.strip_prefix("__type_")), &**base) {
                let plain = mt.closed && mt.pairs.is_empty() && !mt.entries.is_empty() && mt.entries.iter().all(|(k, e)| e.0 && matches!(k, Value::Kw(_)));
                if plain {
                    if let Some(i) = self.records.iter().position(|r| r.desc == *d) {
                        return Ok(Repr::Record(i));
                    }
                    self.quiet += 1;
                    let ok = mt.entries.values().all(|e| self.repr_of(&e.1, span).is_ok());
                    self.quiet -= 1;
                    if ok {
                        let fields = mt.entries.iter().map(|(k, e)| (if let Value::Kw(n) = k { n.to_string() } else { String::new() }, e.1.clone())).collect();
                        self.records.push(RecordDef { name: name.to_string(), desc: d.clone(), base: base.clone(), fields });
                        return Ok(Repr::Record(self.records.len() - 1));
                    }
                }
            }
        }
        match &**d {
            Desc::Str | Desc::Single(Value::Str(_)) => Ok(Repr::Str),
            // a choice among known texts is text
            Desc::Union(ms) if ms.iter().all(|m| matches!(**m, Desc::Str | Desc::Single(Value::Str(_)))) => Ok(Repr::Str),
            Desc::Site | Desc::Single(Value::Site(_)) => Ok(Repr::Site),
            Desc::Never => Ok(Repr::Never),
            Desc::Extern(e) => Ok(Repr::Extern(e.id)),
            Desc::Tag(k, None) => Ok(if k.id == self.t_true.id || k.id == self.t_false.id { Repr::Bool } else { Repr::Unit(k.id) }),
            Desc::Tag(k, Some(p)) => {
                if k.id == self.t_some.id {
                    Ok(Repr::Option(Box::new(self.repr_of(p, span)?)))
                } else if k.id == self.t_mismatch.id {
                    Ok(Repr::Mismatch)
                } else if k.id == self.t_missing.id {
                    Ok(Repr::Missing(Box::new(self.repr_of(p, span)?)))
                } else {
                    self.tag_fields(k.id, span)?;
                    Ok(Repr::Tag(k.id))
                }
            }
            Desc::VecT(ps, None) => {
                let mut rs = Vec::new();
                for p in ps {
                    rs.push(self.repr_of(p, span)?);
                }
                Ok(Repr::Tuple(rs))
            }
            Desc::VecT(ps, Some(rest)) => {
                let e = union_of(ps.iter().chain([rest]).cloned().collect());
                Ok(Repr::Vector(Box::new(self.repr_of(&e, span)?)))
            }
            Desc::MapT(mt) if mt.closed && mt.pairs.is_empty() && mt.entries.values().all(|e| e.0) => {
                let mut rs = Vec::new();
                for (_, (_, p)) in &mt.entries {
                    rs.push(self.repr_of(p, span)?);
                }
                Ok(Repr::Tuple(rs))
            }
            Desc::MapT(mt) if mt.entries.is_empty() && mt.pairs.len() == 1 => {
                let (k, v) = (self.repr_of(&mt.pairs[0].0, span)?, self.repr_of(&mt.pairs[0].1, span)?);
                if matches!(k, Repr::F64 | Repr::F32) {
                    self.lint("float_key", span, "a float is used as a map key");
                    return err("E-PORT-TYPE", span, "a map keyed by floats has no Rust type in this implementation");
                }
                Ok(Repr::Map(Box::new(k), Box::new(v)))
            }
            // a choice among known places is a place
            Desc::Union(ms) if ms.iter().all(|m| matches!(**m, Desc::Site | Desc::Single(Value::Site(_)))) => Ok(Repr::Site),
            _ if crate::types::alt_set(d).is_some() => {
                let vals = crate::types::alt_set(d).unwrap();
                // the named set that is this one, or else the smallest that contains it
                let mut best: Option<(usize, usize)> = None;
                for (i, e) in self.alt_enums.iter().enumerate() {
                    if e.desc == *d {
                        best = Some((i, 0));
                        break;
                    }
                    if vals.iter().all(|v| e.alts.iter().any(|a| &a.1 == v)) && best.is_none_or(|b| e.alts.len() < b.1) {
                        best = Some((i, e.alts.len()));
                    }
                }
                match best {
                    Some((i, _)) => Ok(Repr::Alts(i)),
                    None if !self.anon_sets => err("E-PORT-TYPE", span, format!("the closed set `{d}` has no Rust type; bind it to a name at unit level")),
                    None => {
                        // a set nobody named: an enum of its own, with numbered variants
                        let mut h = std::collections::hash_map::DefaultHasher::new();
                        std::hash::Hash::hash(&format!("{:?}", Span::call_site()), &mut h);
                        let name = format!("__Set{}_{:x}", self.alt_enums.len(), std::hash::Hasher::finish(&h) & 0xffff_ffff);
                        let alts = vals.iter().enumerate().map(|(i, v)| (format!("V{i}"), v.clone())).collect::<Vec<_>>();
                        let alt_spans = vec![Span::call_site(); alts.len()];
                        self.alt_enums.push(AltEnum { name, span: Span::call_site(), desc: d.clone(), alts, alt_spans });
                        Ok(Repr::Alts(self.alt_enums.len() - 1))
                    }
                }
            }
            Desc::Union(ms) => {
                let is_tag = |m: &Rc<Desc>, id: usize| matches!(&**m, Desc::Tag(k, _) if k.id == id);
                if let Some(i) = ms.iter().position(|m| is_tag(m, self.t_pending.id)) {
                    let mut rest = ms.clone();
                    rest.remove(i);
                    let r = self.repr_of(&union_of(rest), span)?;
                    return Ok(Repr::Sourced(Box::new(r)));
                }
                if ms.len() == 2 && ms.iter().any(|m| is_tag(m, self.t_none.id)) {
                    if let Some(Desc::Tag(_, Some(p))) = ms.iter().find(|m| is_tag(m, self.t_some.id)).map(|m| &**m) {
                        return Ok(Repr::Option(Box::new(self.repr_of(p, span)?)));
                    }
                }
                // the same failure from several places is one failure
                let mut fails: Vec<Rc<Desc>> = Vec::new();
                for m in ms.iter().filter(|m| Cx::is_failure_desc(m)) {
                    let Desc::Tag(k, p) = &**m else { continue };
                    match fails.iter().position(|f| matches!(&**f, Desc::Tag(l, _) if l.id == k.id)) {
                        Some(i) => {
                            if let (Desc::Tag(_, Some(q)), Some(p)) = (&*fails[i].clone(), p) {
                                fails[i] = Rc::new(Desc::Tag(k.clone(), Some(union_of(vec![q.clone(), p.clone()]))));
                            }
                        }
                        None => fails.push(m.clone()),
                    }
                }
                if fails.len() == 1 && ms.iter().any(|m| !Cx::is_failure_desc(m)) {
                    let rest: Vec<_> = ms.iter().filter(|m| !Cx::is_failure_desc(m)).cloned().collect();
                    let (t, f) = (self.repr_of(&union_of(rest), span)?, self.repr_of(&fails[0], span)?);
                    return Ok(Repr::Result(Box::new(t), Box::new(f)));
                }
                // a union of tags bound to a name at unit level: the smallest that contains it
                let mut best: Option<(usize, usize)> = None;
                for (i, (_, nd)) in self.named_unions.iter().enumerate() {
                    if let Desc::Union(nms) = &**nd {
                        let covers = ms.iter().all(|m| match &**m {
                            Desc::Tag(k, _) => nms.iter().any(|n| matches!(&**n, Desc::Tag(l, _) if l.id == k.id)),
                            _ => false,
                        });
                        if covers && best.is_none_or(|b| nms.len() < b.1) {
                            best = Some((i, nms.len()));
                        }
                    }
                }
                match best {
                    Some((i, _)) => Ok(Repr::Enum(i)),
                    None => err("E-PORT-TYPE", span, format!("the type `{d}` has no Rust type; bind a union of tags to a name at unit level, or tag the value")),
                }
            }
            Desc::Refine(b, _) => self.repr_of(b, span),
            Desc::Fn | Desc::FnT { .. } | Desc::Type | Desc::Opaque(_) => err("E-NOT-STRUCTURED", span, "a set, or a struct with fields not yet known, cannot exist when the program runs unless it is one of a closed set of them"),
            _ => err("E-PORT-TYPE", span, format!("the type `{d}` has no Rust type")),
        }
    }

    /// The fields of the struct generated for a user tag: (name, type); a `None` name is a tuple struct.
    pub fn tag_fields(&mut self, id: usize, span: Span) -> R<Vec<(Option<String>, Repr)>> {
        let k = self.tags[id].clone();
        let Some(p) = k.payload.borrow().clone() else { return Ok(vec![]) };
        match &*p {
            Desc::MapT(mt) if mt.entries.keys().all(|key| matches!(key, Value::Kw(_))) && mt.entries.values().all(|e| e.0) => {
                let mut out = Vec::new();
                for (key, (_, d)) in &mt.entries {
                    let Value::Kw(n) = key else { unreachable!() };
                    out.push((Some(n.to_string()), self.repr_of(d, span)?));
                }
                Ok(out)
            }
            _ => Ok(vec![(None, self.repr_of(&p, span)?)]),
        }
    }

    /// The type whose members are exactly the values of a Rust representation.
    pub fn natural(&mut self, r: &Repr, span: Span) -> R<Rc<Desc>> {
        Ok(match r {
            Repr::Int(t) => self.sized.iter().find(|s| s.0 == t.sized_name()).unwrap().1.clone(),
            Repr::F64 => Rc::new(Desc::F64),
            Repr::F32 => Rc::new(Desc::F32),
            Repr::Bool => self.d_bool.clone(),
            Repr::Str => Rc::new(Desc::Str),
            Repr::Site => Rc::new(Desc::Site),
            Repr::Unit(k) => Rc::new(Desc::Tag(self.tags[*k].clone(), None)),
            Repr::Tag(k) => {
                let fields = self.tag_fields(*k, span)?;
                let p = if fields.len() == 1 && fields[0].0.is_none() {
                    self.natural(&fields[0].1, span)?
                } else {
                    let mut entries = BTreeMap::new();
                    for (n, fr) in &fields {
                        entries.insert(Value::kw(n.as_ref().unwrap()), (true, self.natural(fr, span)?));
                    }
                    Rc::new(Desc::MapT(MapTy { entries, pairs: vec![], closed: true }))
                };
                Rc::new(Desc::Tag(self.tags[*k].clone(), Some(p)))
            }
            Repr::Mismatch => Rc::new(Desc::Tag(self.t_mismatch.clone(), Some(Rc::new(Desc::Site)))),
            Repr::Missing(k) => {
                let n = self.natural(k, span)?;
                Rc::new(Desc::Tag(self.t_missing.clone(), Some(n)))
            }
            Repr::Record(i) => self.records[*i].base.clone(),
            Repr::Tuple(rs) => {
                let mut ps = Vec::new();
                for x in rs {
                    ps.push(self.natural(x, span)?);
                }
                Rc::new(Desc::VecT(ps, None))
            }
            Repr::Vector(e) => Rc::new(Desc::VecT(vec![], Some(self.natural(e, span)?))),
            Repr::Map(k, v) => {
                let pair = (self.natural(k, span)?, self.natural(v, span)?);
                Rc::new(Desc::MapT(MapTy { entries: BTreeMap::new(), pairs: vec![pair], closed: true }))
            }
            Repr::Option(e) => {
                let n = self.natural(e, span)?;
                union_of(vec![Rc::new(Desc::Tag(self.t_some.clone(), Some(n))), Rc::new(Desc::Tag(self.t_none.clone(), None))])
            }
            Repr::Result(a, b) => union_of(vec![self.natural(a, span)?, self.natural(b, span)?]),
            Repr::Sourced(a) => union_of(vec![self.natural(a, span)?, Rc::new(Desc::Tag(self.t_pending.clone(), None))]),
            Repr::Enum(i) => self.named_unions[*i].1.clone(),
            Repr::Alts(i) => self.alt_enums[*i].desc.clone(),
            Repr::Extern(i) => Rc::new(Desc::Extern(self.extern_tys[*i].clone())),
            Repr::Never => Rc::new(Desc::Never),
        })
    }
}

/// A template whose body tests a Rust value against `ty`, if its Rust type has members
/// outside `ty` (spec 15.5).
fn door_for(cx: &mut Cx, ty: &Rc<Desc>, span: Span, name: &str) -> R<Option<usize>> {
    let repr = cx.repr_of(ty, span).map_err(|e| match e {
        Stop::Diag(d) => Stop::Diag(Diag { code: "E-PORT-TYPE", msg: format!("the port `{name}`: {}", d.msg), span }),
        o => o,
    })?;
    let mut nat = cx.natural(&repr, span)?;
    // a record keeps its keys: what Rust can hand over is the record with each field at
    // its natural type
    let mut base = ty;
    while let Desc::Refine(b, _) = &**base {
        base = b;
    }
    if let Desc::MapT(mt) = &**base {
        if mt.closed && mt.pairs.is_empty() && mt.entries.values().all(|e| e.0) {
            let mut entries = BTreeMap::new();
            for (k, (_, fd)) in &mt.entries {
                let fr = cx.repr_of(fd, span)?;
                entries.insert(k.clone(), (true, cx.natural(&fr, span)?));
            }
            nat = Rc::new(Desc::MapT(MapTy { entries, pairs: vec![], closed: true }));
        }
    }
    if cx.include(&nat, ty, span)? == V3::Yes {
        return Ok(None);
    }
    let tpl = cx.templates.len();
    cx.templates.push(Template { name: format!("door_{name}"), params: vec![nat.clone()], body: None, result: cx.d_bool.clone(), captured: vec![] });
    let p = cx.term(Term::Param(tpl, 0), nat.clone());
    let av = cx.mk_res(p, nat, span)?;
    let m = cx.mark();
    cx.building.push(tpl);
    let r = cx.test_member(&av, ty, span);
    cx.building.pop();
    cx.reset(m);
    match r?.0 {
        Tri::Yes => Ok(None),
        Tri::No => err("E-PORT-TYPE", span, format!("no value of the port's Rust type is a member of `{ty}`")),
        Tri::Test(t) => {
            cx.templates[tpl].body = Some(t);
            Ok(Some(tpl))
        }
    }
}

/// Tests at the door for every port of an export.
pub fn door_tests(cx: &mut Cx, ge: &mut GraphExport) -> R<()> {
    for i in 0..cx.ports.len() {
        let (kind, ty, span, name) = (cx.ports[i].kind, cx.ports[i].ty.clone(), cx.ports[i].span, cx.ports[i].name.clone());
        match (kind, &*ty) {
            (PortKind::Source, _) => {
                let (kd, vd) = cx.ports[i].source.clone().unwrap();
                let (k, v) = (door_for(cx, &kd, span, &name)?, door_for(cx, &vd, span, &name)?);
                if k.is_some() || v.is_some() {
                    ge.source_doors.push((i, k, v));
                }
            }
            (PortKind::Events, Desc::VecT(_, Some(e))) => {
                if let Some(t) = door_for(cx, e, span, &name)? {
                    ge.doors.push((i, t));
                }
            }
            (PortKind::Kept, _) => {
                if door_for(cx, &ty, span, &name)?.is_some() {
                    return err("E-PORT-TYPE", span, "the type of a kept port must be one its Rust type guarantees");
                }
            }
            _ => {
                if let Some(t) = door_for(cx, &ty, span, &name)? {
                    ge.doors.push((i, t));
                }
            }
        }
    }
    Ok(())
}

/// A guard in disjunctive normal form over (condition term, required truth).
pub type Guard = Vec<BTreeSet<(TermId, bool)>>;

pub fn guard_true() -> Guard {
    vec![BTreeSet::new()]
}
pub fn guard_is_true(g: &Guard) -> bool {
    g.iter().any(|c| c.is_empty())
}

/// The condition "term `c` is `truth`" as a guard, with `not`, `&&` and `||` taken apart so
/// that a guard only ever reads conditions that were themselves evaluated strictly.
fn guard_lit(cx: &Cx, c: TermId, truth: bool) -> Guard {
    if let Some(k) = cx.term_const_bool(c) {
        return if k == truth { guard_true() } else { vec![] };
    }
    match &cx.terms[c as usize] {
        Term::Prim(Op::Not, a) => guard_lit(cx, a[0], !truth),
        Term::Select(a, b, f) if cx.term_const_bool(*f) == Some(false) => {
            if truth {
                guard_product(&guard_lit(cx, *a, true), &guard_lit(cx, *b, true))
            } else {
                guard_or(&guard_lit(cx, *a, false), &guard_product(&guard_lit(cx, *a, true), &guard_lit(cx, *b, false)))
            }
        }
        Term::Select(a, t, b) if cx.term_const_bool(*t) == Some(true) => {
            if truth {
                guard_or(&guard_lit(cx, *a, true), &guard_product(&guard_lit(cx, *a, false), &guard_lit(cx, *b, true)))
            } else {
                guard_product(&guard_lit(cx, *a, false), &guard_lit(cx, *b, false))
            }
        }
        _ => vec![[(c, truth)].into_iter().collect()],
    }
}

fn guard_product(a: &Guard, b: &Guard) -> Guard {
    let mut out: Guard = vec![];
    for x in a {
        for y in b {
            if x.iter().any(|(c, t)| y.contains(&(*c, !*t))) {
                continue;
            }
            let conj: BTreeSet<_> = x.union(y).cloned().collect();
            out = guard_or(&out, &vec![conj]);
        }
    }
    out
}

fn guard_or(a: &Guard, b: &Guard) -> Guard {
    let mut out: Guard = a.clone();
    for c in b {
        if !out.contains(c) {
            out.push(c.clone());
        }
    }
    loop {
        let mut changed = false;
        // absorption
        let snapshot = out.clone();
        out.retain(|c| !snapshot.iter().any(|d| d != c && d.is_subset(c)));
        // X∧c ∨ X∧¬c = X
        'outer: for i in 0..out.len() {
            for j in i + 1..out.len() {
                if out[i].len() == out[j].len() {
                    let diff: Vec<_> = out[i].symmetric_difference(&out[j]).cloned().collect();
                    if diff.len() == 2 && diff[0].0 == diff[1].0 {
                        let mut merged = out[i].clone();
                        merged.remove(&diff[0]);
                        merged.remove(&diff[1]);
                        out.remove(j);
                        out[i] = merged;
                        changed = true;
                        break 'outer;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    out
}

pub struct Plan {
    /// Slotted terms in evaluation order (ascending level).
    pub order: Vec<TermId>,
    pub slots: BTreeSet<TermId>,
    pub guards: BTreeMap<TermId, Guard>,
    pub reads_ports: BTreeMap<TermId, BTreeSet<usize>>,
    pub reads_slots: BTreeMap<TermId, BTreeSet<TermId>>,
    pub level: BTreeMap<TermId, u32>,
    /// A node would have to read a condition that depends on the node itself.
    pub cyclic: bool,
}

/// Projections and leaves: reading them is not a computation worth a slot.
pub fn is_trivial(cx: &Cx, t: TermId) -> bool {
    match &cx.terms[t as usize] {
        Term::Port(_) | Term::Param(..) | Term::Const(_) | Term::Sym(_) | Term::Trap(_) => true,
        // a value built from constants alone is a constant
        Term::MkTag(_, p) => is_trivial(cx, *p) && !matches!(cx.terms[*p as usize], Term::Port(_) | Term::Param(..)),
        Term::MkRecord(es) => es.iter().all(|e| is_trivial(cx, e.1) && !matches!(cx.terms[e.1 as usize], Term::Port(_) | Term::Param(..))),
        _ => false,
    }
}

/// Prune, give slots, compute guards, readers and levels (spec 14.3, 14.4).
pub fn plan(cx: &Cx, roots: &[TermId], leaves: &BTreeSet<TermId>) -> Plan {
    // reachable terms, children first
    let mut post = Vec::new();
    let mut seen = BTreeSet::new();
    fn dfs(cx: &Cx, t: TermId, leaves: &BTreeSet<TermId>, seen: &mut BTreeSet<TermId>, post: &mut Vec<TermId>) {
        if !seen.insert(t) {
            return;
        }
        if !leaves.contains(&t) {
            for c in cx.terms[t as usize].children() {
                dfs(cx, c, leaves, seen, post);
            }
        }
        post.push(t);
    }
    for r in roots {
        dfs(cx, *r, leaves, &mut seen, &mut post);
    }
    let mut uses: BTreeMap<TermId, usize> = BTreeMap::new();
    let mut guards: BTreeMap<TermId, Guard> = BTreeMap::new();
    for r in roots {
        guards.insert(*r, guard_true());
    }
    for t in post.iter().rev() {
        if leaves.contains(t) {
            continue;
        }
        let g = guards.get(t).cloned().unwrap_or_default();
        let term = &cx.terms[*t as usize];
        for (pos, c) in term.children().into_iter().enumerate() {
            *uses.entry(c).or_default() += 1;
            let cg = match (term, pos) {
                (Term::Select(cond, ..), 1) => guard_product(&g, &guard_lit(cx, *cond, true)),
                (Term::Select(cond, ..), 2) => guard_product(&g, &guard_lit(cx, *cond, false)),
                _ => g.clone(),
            };
            let merged = guard_or(guards.get(&c).unwrap_or(&vec![]), &cg);
            guards.insert(c, merged);
        }
    }
    let mut slots: BTreeSet<TermId> = roots.iter().copied().collect();
    for t in &post {
        if leaves.contains(t) || is_trivial(cx, *t) {
            continue;
        }
        let forced = matches!(cx.terms[*t as usize], Term::Extern(..) | Term::Call(..) | Term::Each(..) | Term::SourceGet(..)) || cx.memo_slots.contains(t);
        if forced || uses.get(t).copied().unwrap_or(0) > 1 {
            slots.insert(*t);
        }
    }
    // the conditions a slot's guard reads need values of their own
    loop {
        let mut add = Vec::new();
        for s in &slots {
            for conj in guards.get(s).into_iter().flatten() {
                for (c, _) in conj {
                    if !slots.contains(c) && !is_trivial(cx, *c) && !leaves.contains(c) {
                        add.push(*c);
                    }
                }
            }
        }
        if add.is_empty() {
            break;
        }
        slots.extend(add);
    }
    // what each node reads
    let mut reads_ports = BTreeMap::new();
    let mut reads_slots: BTreeMap<TermId, BTreeSet<TermId>> = BTreeMap::new();
    for s in &slots {
        let mut ports = BTreeSet::new();
        let mut rs = BTreeSet::new();
        let mut stack: Vec<TermId> = Vec::new();
        if !leaves.contains(s) {
            stack.extend(cx.terms[*s as usize].children());
        }
        if let Term::Port(i) = &cx.terms[*s as usize] {
            ports.insert(*i);
        }
        for conj in guards.get(s).into_iter().flatten() {
            stack.extend(conj.iter().map(|c| c.0));
        }
        let mut visited = BTreeSet::new();
        while let Some(t) = stack.pop() {
            if !visited.insert(t) {
                continue;
            }
            if slots.contains(&t) {
                rs.insert(t);
                continue;
            }
            if leaves.contains(&t) {
                continue;
            }
            if let Term::Port(i) = &cx.terms[t as usize] {
                ports.insert(*i);
            }
            stack.extend(cx.terms[t as usize].children());
        }
        reads_ports.insert(*s, ports);
        reads_slots.insert(*s, rs);
    }
    let mut level: BTreeMap<TermId, u32> = BTreeMap::new();
    fn lv(t: TermId, rs: &BTreeMap<TermId, BTreeSet<TermId>>, level: &mut BTreeMap<TermId, u32>, busy: &mut BTreeSet<TermId>, cyclic: &mut bool) -> u32 {
        if let Some(l) = level.get(&t) {
            return *l;
        }
        if !busy.insert(t) {
            *cyclic = true;
            if std::env::var_os("GRAPH_DEBUG").is_some() {
                eprintln!("cycle at {t}; busy = {busy:?}");
            }
            return 0;
        }
        let l = rs[&t].iter().map(|r| lv(*r, rs, level, busy, cyclic) + 1).max().unwrap_or(0);
        busy.remove(&t);
        level.insert(t, l);
        l
    }
    let mut cyclic = false;
    for s in &slots {
        lv(*s, &reads_slots, &mut level, &mut BTreeSet::new(), &mut cyclic);
    }
    if cyclic && std::env::var_os("GRAPH_DEBUG").is_some() {
        for s in &slots {
            eprintln!("slot {s}: {:?}\n   guard {:?}\n   reads {:?}", cx.terms[*s as usize], guards.get(s), reads_slots[s]);
        }
    }
    let mut order: Vec<TermId> = slots.iter().copied().collect();
    order.sort_by_key(|t| (level[t], *t));
    Plan { order, slots, guards, reads_ports, reads_slots, level, cyclic }
}
