//! Maps whose field names arrive while the program runs (book section 10, "Values that may
//! be missing, maps and sets").
//!
//! `rates[k for [k, v] in incoming]: v` with `incoming` from Rust is a map or the tag
//! `NotUnique`, decided as the program runs. The map is kept as a run-time term of the
//! runtime's `Map` (`Desc::MapT`): only the names that arrive are in it. Fields known when
//! compiling (`{ unit: "km" }: rates`) are not stored; they are kept beside the term.
//!
//! The run-time steps (terms of the residual layer) this module leaves:
//!
//! - `Prim(List(ToMap), [pairs])`: the map of a list of `[name, value]` pairs (each pair a
//!   two-member list, `MkRecord` with keys 0 and 1 when built here), `Desc::MapT`;
//! - `Prim(List(UniqueKeys), [pairs])`: a Bool, whether no name comes with two values;
//! - `Prim(Has, [map, name])`, `Prim(MapAt, [map, name])` (read only where `Has` holds),
//!   `Prim(Keys, [map])`, `Prim(Len, [map])`, `Prim(Assoc, [map, name, value])` (the known
//!   fields put into the map where the whole map is needed);
//! - for a map matched against a struct set (`r: Rates`): `Has` of each name, and the test
//!   of each value read with `MapAt`; inside the arm, `r`'s fields are those `MapAt` terms
//!   (one per name, shared).
//!
//! Where everything a step needs is known, no step is left: it is worked out here.

use super::eval::{err, guard, unsupported, Ev, R};
use super::val::*;
use crate::cx::{Op, Term};
use crate::value::{Desc, ListOp, MapTy, TermId, Value};
use proc_macro2::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A map whose names arrive while the program runs.
pub struct MapV {
    /// The run-time map of the names that arrive.
    pub term: TermId,
    /// The set its names are in.
    pub key: V,
    /// The set its values are in.
    pub value: V,
    /// Fields known when compiling, not stored.
    pub known: Vec<(String, V)>,
}

impl Ev {
    pub(crate) fn map_desc_of(&mut self, key: &V, value: &V) -> Rc<Desc> {
        self.map_desc(key, value)
    }

    fn map_desc(&mut self, key: &V, value: &V) -> Rc<Desc> {
        let (kd, vd) = (self.to_desc(key), self.to_desc(value));
        Rc::new(Desc::MapT(MapTy {
            entries: BTreeMap::new(),
            pairs: vec![(kd, vd)],
            closed: true,
        }))
    }

    /// `{ k: v for … }` when the pairs arrive while the program runs: the map, or
    /// `NotUnique` when a name comes with two values.
    pub fn map_of_pairs(&mut self, pairs: TermId, pair_set: &V, span: Span) -> R<V> {
        let (key, value) = match pair_set {
            V::List(l) if l.tail.is_none() && l.items.len() == 2 => {
                (l.items[0].clone(), l.items[1].clone())
            }
            _ => {
                return unsupported(
                    span,
                    "a map from members whose sets hold more than `[name, value]` pairs",
                )
            }
        };
        if !(self.includes(&key, &V::Ty(Rc::new(Desc::Str)))?
            || self.includes(
                &key,
                &V::Ty(crate::value::range(Some(crate::value::rat(0)), None, true)),
            )?)
        {
            return err(
                "E-NOT-PAIR",
                span,
                "the names of a map are texts or whole numbers from 0",
            );
        }
        let md = self.map_desc(&key, &value);
        let m = self
            .cx
            .term(Term::Prim(Op::List(ListOp::ToMap), vec![pairs]), md);
        let b = self.cx.d_bool.clone();
        let unique = self
            .cx
            .term(Term::Prim(Op::List(ListOp::UniqueKeys), vec![pairs]), b);
        let map = V::Map(Rc::new(MapV {
            term: m,
            key,
            value,
            known: vec![],
        }));
        let nu = V::Val(self.library_tag("NotUnique").expect("a library tag"));
        Ok(self.choice(unique, map, nu))
    }

    /// The whole map as one run-time term: the names that arrived, with the known fields
    /// put in.
    pub fn map_term(&mut self, m: &MapV) -> Option<TermId> {
        let mut t = m.term;
        let d = self.cx.term_desc[t as usize].clone();
        for (f, v) in &m.known {
            let k = self.cx.const_term(Value::Str(Rc::from(f.as_str())));
            let x = self.term_of(v)?;
            t = self
                .cx
                .term(Term::Prim(Op::Assoc, vec![t, k, x]), d.clone());
        }
        Some(t)
    }

    /// The names of a map, as the program runs: a list of texts.
    fn map_keys(&mut self, m: &Rc<MapV>, span: Span) -> R<V> {
        {
            {
                let Some(t) = self.map_term(m) else {
                    return unsupported(span, "the keys of this map");
                };
                let kd = self.to_desc(&m.key);
                let d = Rc::new(Desc::VecT(vec![], Some(kd)));
                let t1 = self.cx.term(Term::Prim(Op::Keys, vec![t]), d);
                let source = match self.lib_by_name.get("List").copied() {
                    Some(i) => {
                        let v = self.name_value(i)?;
                        self.top_ref(v)
                    }
                    None => V::Any,
                };
                let key = if m.known.is_empty() {
                    m.key.clone()
                } else {
                    let mut alts = vec![m.key.clone()];
                    for (f, _) in &m.known {
                        alts.push(super::forc::field_name_value(f));
                    }
                    V::union(alts)
                };
                Ok(V::Res(
                    t1,
                    Rc::new(V::ListSet(Rc::new(ListSetV {
                        source,
                        member: key,
                        source_name: Some("List".into()),
                    }))),
                ))
            }
        }
    }

    /// The entries of a map whose names arrive while the program runs, as `[name, value]`
    /// pairs: what `for` walks of it, a run-time walk of the keys.
    pub fn map_pairs(&mut self, m: &Rc<MapV>, span: Span) -> R<V> {
                // `[name, value]` for each name: a run-time walk of the keys
                let keys = self.map_keys(m, span)?;
                let V::Res(kt, _) = keys else {
                    return unsupported(span, "the fields of this map");
                };
                let Some(mt) = self.map_term(m) else {
                    return unsupported(span, "the fields of this map");
                };
                let kd = self.to_desc(&m.key);
                let vd = self.to_desc(&m.value);
                let value = m.value.clone();
                let (tpl, _) = self.build_template(
                    "fields",
                    vec![kd.clone()],
                    None,
                    |ev, _tpl, ps| {
                        let at = ev
                            .cx
                            .term(Term::Prim(Op::MapAt, vec![mt, ps[0]]), vd.clone());
                        let k = V::Res(ps[0], Rc::new(V::Any));
                        let v = ev.view(at, value.clone())?;
                        Ok(super::lists::list_of(vec![k, v]))
                    },
                    span,
                )?;
                let rd = self.cx.templates[tpl].result.clone();
                let mut args = vec![kt];
                args.extend(self.cx.templates[tpl].captured.clone());
                let d = Rc::new(Desc::VecT(vec![], Some(rd)));
                let t = self
                    .cx
                    .term(Term::Each(crate::cx::EachKind::Map, tpl, args), d);
                let key = m.key.clone();
                let member = super::lists::list_of(vec![key, m.value.clone()]);
                let source = match self.lib_by_name.get("List").copied() {
                    Some(i) => {
                        let v = self.name_value(i)?;
                        self.top_ref(v)
                    }
                    None => V::Any,
                };
                Ok(V::Res(
                    t,
                    Rc::new(V::ListSet(Rc::new(ListSetV {
                        source,
                        member,
                        source_name: Some("List".into()),
                    }))),
                ))
            }


    /// A field of a map: a known field, or `fields` and `len`. Its other fields are not
    /// known: they are read with `get` (section 10).
    pub fn map_field(&mut self, m: &Rc<MapV>, name: &str, span: Span) -> R<V> {
        if let Some((_, v)) = m.known.iter().find(|(f, _)| f == name) {
            return Ok(v.clone());
        }
        match name {
            "len" => {
                let Some(t) = self.map_term(m) else {
                    return unsupported(span, "the len of this map");
                };
                let t1 = self.cx.len_term(t);
                let d = self.cx.term_desc[t1 as usize].clone();
                Ok(V::Res(t1, Rc::new(V::Ty(d))))
            }
            _ => err(
                "E-NO-FIELD",
                span,
                format!("a map's fields are a set of many names: read `{name}` with `get` (section 10)"),
            ),
        }
    }

    /// `m[k]` of a map whose keys arrive while the program runs (OPEN_QUESTIONS 159): the
    /// entry at `k`, or `None` where it has none, as the program runs.
    pub fn map_at(&mut self, from: &V, at: &V, span: Span) -> R<V> {
        let none = self.none_value();
        match from {
            V::Map(m) => {
                let rest = match self.term_of(at) {
                    Some(k) => {
                        let b = self.cx.d_bool.clone();
                        let has = self.cx.term(Term::Prim(Op::Has, vec![m.term, k]), b);
                        let vd = self.to_desc(&m.value);
                        let at_t = self.cx.term(Term::Prim(Op::MapAt, vec![m.term, k]), vd);
                        let v = self.view(at_t, m.value.clone())?;
                        self.choice(has, v, none)
                    }
                    None => V::union(vec![m.value.clone(), none]),
                };
                self.known_get(&m.known, at, rest, span)
            }
            other => self.index(other.clone(), at.clone(), span),
        }
    }

    /// `get` (section 10) of a name not known when compiling, or from a map whose names
    /// arrive while the program runs: the value, or `Missing`, as the program runs.
    pub fn map_get(&mut self, from: &V, at: &V, span: Span) -> R<V> {
        let missing = V::Val(self.library_tag("Missing").expect("a library tag"));
        match from {
            V::Guarded(c, x) => {
                let r = self.map_get(x, at, span)?;
                Ok(guard(*c, r))
            }
            V::Choice(c, a, b) => {
                let x = self.map_get(a, at, span)?;
                let y = self.map_get(b, at, span)?;
                Ok(self.choice(*c, x, y))
            }
            // a set of values: what `get` gives from each that is a struct (`from: {}`), so a
            // tag among them (`NotUnique`) gives nothing
            V::Union(alts) => {
                let mut out = Vec::new();
                for a in alts.iter() {
                    if matches!(a, V::Val(_)) {
                        continue;
                    }
                    out.push(self.map_get(a, at, span)?);
                }
                Ok(V::union(out))
            }
            V::Map(m) => {
                // the names that arrive
                let rest = match self.term_of(at) {
                    Some(k) => {
                        let b = self.cx.d_bool.clone();
                        let has = self.cx.term(Term::Prim(Op::Has, vec![m.term, k]), b);
                        let vd = self.to_desc(&m.value);
                        let at_t = self.cx.term(Term::Prim(Op::MapAt, vec![m.term, k]), vd);
                        let v = self.view(at_t, m.value.clone())?;
                        self.choice(has, v, missing)
                    }
                    // a name that is any of a set (a definition worked out for values not
                    // known): any value of the map, or `Missing`
                    None => {
                        let v = m.value.clone();
                        V::union(vec![v, missing.clone()])
                    }
                };
                // the known fields: worked out when compiling
                self.known_get(&m.known, at, rest, span)
            }
            V::Struct(sv) => {
                let sv = sv.clone();
                let mut known = Vec::new();
                for f in sv.fields() {
                    let v = self.field(&sv, &f, span)?;
                    known.push((f, v));
                }
                self.known_get(&known, at, missing, span)
            }
            // (said without writing the value out, which works out every field of a struct:
            // see `materialize`)
            _ => unsupported(span, "`get` from a value of this kind"),
        }
    }

    /// The value of the known field named `at`, or `otherwise`; a run-time choice when `at`
    /// is not known.
    fn known_get(&mut self, known: &[(String, V)], at: &V, otherwise: V, span: Span) -> R<V> {
        if let Some(name) = super::forc::field_name_of(at) {
            return Ok(match known.iter().find(|(f, _)| *f == name) {
                Some((_, v)) => v.clone(),
                None => otherwise,
            });
        }
        let mut acc = otherwise;
        for (f, v) in known.iter().rev() {
            let c = self.compare(
                graph_syntax::book::Compare::Eq,
                at.clone(),
                super::forc::field_name_value(f),
                span,
            )?;
            acc = match c.bool_val() {
                Some(true) => v.clone(),
                Some(false) => acc,
                None => match self.term_of(&c) {
                    Some(t) => self.choice(t, v.clone(), acc),
                    // a name that is any of a set: this field's value, or what is after it
                    None => V::union(vec![v.clone(), acc]),
                },
            };
        }
        Ok(acc)
    }

    /// `:` of a map whose names arrive and a struct.
    ///
    /// - A struct whose fields are all known values (`{ unit: "km" }: rates`): those are
    ///   fields of the map, not stored; a name that arrives and is one of them must give the
    ///   same value, or the result is `NotUnique` (section 10).
    /// - A struct set (`Rates`, `{ usd: F64 }`): the map has each of its names, with a
    ///   value in its set, as the program runs; the result is a struct whose fields are the
    ///   values read from the map.
    pub fn meet_map_struct(&mut self, m: &Rc<MapV>, sv: &Rc<StructV>, span: Span) -> R<V> {
        let fields = sv.fields();
        let mut known = Vec::new();
        let mut all_known = true;
        for f in &fields {
            self.lenient += 1;
            let v = self.field(sv, f, span);
            self.lenient -= 1;
            let v = v?;
            if !matches!(v, V::Val(_)) {
                all_known = false;
                break;
            }
            known.push((f.clone(), v));
        }
        if all_known {
            if fields.is_empty() {
                return Ok(V::Map(m.clone()));
            }
            // a map that is an input (a field of a struct, or a value not known yet, not one
            // made from pairs): given a struct of known values, that struct is the map, when
            // each of its names and values is in the map's sets
            if matches!(
                self.cx.terms[m.term as usize],
                Term::Field(..) | Term::Sym(_)
            ) {
                for (f, v) in &known {
                    let name = super::forc::field_name_value(f);
                    if self.fits(&name, &m.key, span)? == Fit::No
                        || self.fits(v, &m.value, span)? == Fit::No
                    {
                        return Ok(V::Never);
                    }
                }
                return Ok(V::Struct(sv.clone()));
            }
            let b = self.cx.d_bool.clone();
            let mut agree = self.cx.const_bool(true);
            for (f, v) in &known {
                if let Some((_, w)) = m.known.iter().find(|(g, _)| g == f) {
                    match self.known_same(v, w, span)? {
                        Some(true) => continue,
                        _ => return Ok(V::Val(self.library_tag("NotUnique").expect("a tag"))),
                    }
                }
                let k = self.cx.const_term(Value::Str(Rc::from(f.as_str())));
                let has = self
                    .cx
                    .term(Term::Prim(Op::Has, vec![m.term, k]), b.clone());
                let vd = self.to_desc(&m.value);
                let at = self.cx.term(Term::Prim(Op::MapAt, vec![m.term, k]), vd);
                let x = self.term_of(v).expect("a known value");
                let same = self.cx.term(Term::Prim(Op::Eq, vec![at, x]), b.clone());
                let notc = self.cx.not_term(has);
                let ok = self.cx.or_term(notc, same);
                agree = self.cx.and_term(agree, ok);
            }
            let mut all = m.known.clone();
            all.extend(known);
            let map = V::Map(Rc::new(MapV {
                term: m.term,
                key: m.key.clone(),
                value: m.value.clone(),
                known: all,
            }));
            let nu = V::Val(self.library_tag("NotUnique").expect("a library tag"));
            return Ok(self.choice(agree, map, nu));
        }
        // a struct set: the names must be there, each with a value in its set
        let probe = sv.fresh(&self.made);
        let mut wants = Vec::new();
        for f in &fields {
            let s = self.statements_for(sv, &probe, f)?;
            let s = self.top_ref(s);
            wants.push((f.clone(), s));
        }
        self.map_as_struct(m, sv, &wants, span)
    }

    /// The map seen as a struct with the named fields, each in its set: the result, guarded
    /// by the run-time test that every name is there with a value in its set.
    fn map_as_struct(
        &mut self,
        m: &Rc<MapV>,
        set: &Rc<StructV>,
        wants: &[(String, V)],
        span: Span,
    ) -> R<V> {
        let (c, given) = self.map_struct_test(m, wants, span)?;
        let mut pieces = set.pieces.clone();
        for (f, v) in given {
            pieces.push(Piece::Given { name: graph_syntax::book::Sym::from(f), val: v });
        }
        let view = V::Struct(StructV::new(pieces, None, &self.made));
        Ok(match c {
            Fit::Yes => view,
            Fit::No => V::Never,
            Fit::Test(t) => guard(t, view),
            Fit::Partly => view,
        })
    }

    /// Whether the map has each name with a value in its set, and the values read.
    pub fn map_struct_test(
        &mut self,
        m: &Rc<MapV>,
        wants: &[(String, V)],
        span: Span,
    ) -> R<(Fit, Vec<(String, V)>)> {
        let b = self.cx.d_bool.clone();
        let mut acc = Fit::Yes;
        let mut given = Vec::new();
        for (f, want) in wants {
            if let Some((_, v)) = m.known.iter().find(|(g, _)| g == f) {
                let r = self.fits(v, want, span)?;
                acc = self.fit_and(acc, r);
                given.push((f.clone(), v.clone()));
                continue;
            }
            let k = self.cx.const_term(Value::Str(Rc::from(f.as_str())));
            let has = self
                .cx
                .term(Term::Prim(Op::Has, vec![m.term, k]), b.clone());
            let vd = self.to_desc(&m.value);
            let at = self.cx.term(Term::Prim(Op::MapAt, vec![m.term, k]), vd);
            let v = self.view(at, m.value.clone())?;
            let fit_v = self.fits(&v, want, span)?;
            let hf = Fit::Test(has);
            let both = self.fit_and(hf, fit_v);
            acc = self.fit_and(acc, both);
            let nv = self.narrow(&v, want, span)?;
            given.push((f.clone(), nv));
        }
        Ok((acc, given))
    }

    /// Whether a map whose names arrive is in a set: a struct set or a struct pattern is a
    /// run-time test; it is not a number, a text, a list or a tag.
    pub fn fits_map(&mut self, m: &Rc<MapV>, s: &V, span: Span) -> R<Option<Fit>> {
        Ok(Some(match s {
            V::Struct(sv) => {
                let sv = sv.clone();
                let probe = sv.fresh(&self.made);
                let mut wants = Vec::new();
                for f in sv.fields() {
                    let w = self.statements_for(&sv, &probe, &f)?;
                    let w = self.top_ref(w);
                    wants.push((f, w));
                }
                self.map_struct_test(m, &wants, span)?.0
            }
            V::Rec(fs) => {
                let fs = (**fs).clone();
                self.map_struct_test(m, &fs, span)?.0
            }
            V::Map(m2) if Rc::ptr_eq(m, m2) => Fit::Yes,
            V::Val(_) | V::Ty(_) | V::Cmp(..) | V::List(_) | V::ListSet(_) | V::Regex(_) => Fit::No,
            _ => return Ok(None),
        }))
    }
}
