//! What a descriptor says: the kind of number, the tags it can be, its closed set of values.

use crate::cx::*;
use crate::value::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumKind {
    Exact,
    F64,
    F32,
}

pub fn num_kind(d: &Desc) -> Option<NumKind> {
    match d {
        Desc::Rational | Desc::Range { .. } => Some(NumKind::Exact),
        Desc::F64 => Some(NumKind::F64),
        Desc::F32 => Some(NumKind::F32),
        Desc::Single(Value::Num(_)) => Some(NumKind::Exact),
        Desc::Single(Value::F64(_)) => Some(NumKind::F64),
        Desc::Single(Value::F32(_)) => Some(NumKind::F32),
        Desc::Union(ms) => {
            let k = num_kind(&ms[0])?;
            ms.iter().all(|m| num_kind(m) == Some(k)).then_some(k)
        }
        _ => None,
    }
}

pub fn value_tag(v: &Value) -> Option<TagKey> {
    Some(match v {
        Value::Num(_) => TagKey::Rational,
        Value::F64(_) => TagKey::F64,
        Value::F32(_) => TagKey::F32,
        Value::Str(_) => TagKey::Str,
        Value::Kw(_) => TagKey::Keyword,
        Value::Map(_) => TagKey::Map,
        Value::Tag(k, _) => TagKey::User(k.id),
        Value::Site(_) => TagKey::Site,
    })
}

/// A set of tags, kept in order with no repeats: most sets of tags are one tag, so it is held
/// on the stack while it is short (`tag_set` is asked at each comparison the prover meets).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagSet(smallvec::SmallVec<[TagKey; 4]>);

impl TagSet {
    pub fn one(k: TagKey) -> TagSet {
        TagSet(smallvec::smallvec![k])
    }
    pub fn insert(&mut self, k: TagKey) {
        if let Err(i) = self.0.binary_search(&k) {
            self.0.insert(i, k);
        }
    }
    pub fn contains(&self, k: &TagKey) -> bool {
        self.0.binary_search(k).is_ok()
    }
    pub fn is_disjoint(&self, o: &TagSet) -> bool {
        !self.0.iter().any(|k| o.contains(k))
    }
    pub fn iter(&self) -> std::slice::Iter<'_, TagKey> {
        self.0.iter()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl IntoIterator for TagSet {
    type Item = TagKey;
    type IntoIter = smallvec::IntoIter<[TagKey; 4]>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// The tags a member of `d` can have; `None` when any tag is possible.
pub fn tag_set(d: &Desc) -> Option<TagSet> {
    let one = |k| Some(TagSet::one(k));
    match d {
        Desc::Rational | Desc::Range { .. } => one(TagKey::Rational),
        Desc::F64 => one(TagKey::F64),
        Desc::F32 => one(TagKey::F32),
        Desc::Str => one(TagKey::Str),
        Desc::Keyword => one(TagKey::Keyword),
        // the ids `id` makes are not listed: any of them
        Desc::Tags => None,
        Desc::Site => one(TagKey::Site),
        Desc::Any => None,
        Desc::Never => Some(TagSet::default()),
        Desc::Tag(k, _) => one(TagKey::User(k.id)),
        Desc::Extern(e) => one(TagKey::Extern(e.id)),
        Desc::Single(v) => one(value_tag(v)?),
        Desc::Union(ms) => {
            let mut s = TagSet::default();
            for m in ms {
                for k in tag_set(m)? {
                    s.insert(k);
                }
            }
            Some(s)
        }
        Desc::MapT(_) | Desc::VecT(..) | Desc::Array(..) => one(TagKey::Map),
    }
}

/// The one value of a type that has exactly one.
pub fn singleton_value(d: &Desc) -> Option<Value> {
    match d {
        Desc::Single(v) => Some(v.clone()),
        Desc::Tag(k, None) => Some(Value::Tag(k.clone(), None)),
        Desc::Tag(k, Some(p)) => Some(Value::Tag(k.clone(), Some(Rc::new(singleton_value(p)?)))),
        _ => None,
    }
}

/// The members of a closed set of known compound values: a union such as `=km | =mile`.
/// Sets of numbers, of booleans and of payload-less tags have representations of their own.
pub fn alt_values(d: &Desc) -> Option<Vec<Value>> {
    let Desc::Union(ms) = d else { return None };
    let vals: Option<Vec<Value>> = ms.iter().map(|m| singleton_value(m)).collect();
    let vals = vals?;
    if vals
        .iter()
        .all(|v| matches!(v, Value::Tag(_, Some(_)) | Value::Map(_)) || static_only(v))
    {
        Some(vals)
    } else {
        None
    }
}

/// Whether a value has no form of its own at run time: every value of the book has one.
pub fn static_only(_v: &Value) -> bool {
    false
}

/// The members of a closed set.
pub fn alt_set(d: &Desc) -> Option<Vec<Value>> {
    match d {
        Desc::Single(v) if static_only(v) => Some(vec![v.clone()]),
        _ => alt_values(d),
    }
}

pub fn any() -> Rc<Desc> {
    // (one, shared: a symbol of no set in particular is made for every value not known)
    thread_local!(static ANY: Rc<Desc> = Rc::new(Desc::Any));
    ANY.with(|a| a.clone())
}

impl Cx {
    pub fn failure_desc(&self) -> Rc<Desc> {
        union_of(
            self.tags
                .iter()
                .filter(|t| t.failure)
                .map(|t| Rc::new(Desc::Tag(t.clone(), t.payload.borrow().clone())))
                .collect(),
        )
    }

    pub fn is_failure_desc(d: &Desc) -> bool {
        matches!(d, Desc::Tag(k, _) if k.failure)
    }

    /// A boolean term saying `t` lies in the range.
    pub fn range_test(
        &mut self,
        t: TermId,
        lo: &Option<Rat>,
        hi: &Option<Rat>,
        whole: bool,
    ) -> TermId {
        let b = self.d_bool.clone();
        let mut acc = self.const_bool(true);
        // a bound the value's own type already keeps (an `i32` is at most `i32::MAX`) is no
        // test; for a value that may be a number or something else (`Int32 | Str`), the
        // bounds of the numbers it may be (the test is only asked of a number)
        fn bounds(d: &Desc) -> Option<(Option<Rat>, Option<Rat>)> {
            match d {
                Desc::Range { lo, hi, .. } => Some((lo.clone(), hi.clone())),
                Desc::Single(Value::Num(n)) => Some((Some(num_rational::BigRational::clone(&n.clone())), Some(num_rational::BigRational::clone(&n.clone())))),
                _ => None,
            }
        }
        fn is_whole_set(d: &Desc) -> bool {
            match d {
                Desc::Range { whole, .. } => *whole,
                Desc::Single(Value::Num(n)) => crate::value::is_whole(n),
                _ => false,
            }
        }
        // the numbers a choice of a number and something else may be are all whole
        let whole = whole
            && !matches!(&*self.term_desc[t as usize], Desc::Union(ms)
                if ms.iter().filter(|m| num_kind(m).is_some()).all(|m| is_whole_set(m))
                    && ms.iter().any(|m| num_kind(m).is_some()));
        let (own_lo, own_hi) = match &*self.term_desc[t as usize].clone() {
            Desc::Union(ms) => {
                let nums: Vec<&Rc<Desc>> = ms
                    .iter()
                    .filter(|m| crate::types::num_kind(m).is_some())
                    .collect();
                let bs: Option<Vec<_>> = nums.iter().map(|m| bounds(m)).collect();
                match bs {
                    Some(bs) if !bs.is_empty() => {
                        let lo = bs.iter().try_fold(None::<Rat>, |acc, b| {
                            let l = b.0.clone()?;
                            Some(Some(match acc {
                                Some(a) if a < l => a,
                                _ => l,
                            }))
                        });
                        let hi = bs.iter().try_fold(None::<Rat>, |acc, b| {
                            let h = b.1.clone()?;
                            Some(Some(match acc {
                                Some(a) if a > h => a,
                                _ => h,
                            }))
                        });
                        (lo.flatten(), hi.flatten())
                    }
                    _ => (None, None),
                }
            }
            d => bounds(d).unwrap_or((None, None)),
        };
        let lo = &match (lo, &own_lo) {
            (Some(l), Some(o)) if l <= o => None,
            _ => lo.clone(),
        };
        let hi = &match (hi, &own_hi) {
            (Some(h), Some(o)) if h >= o => None,
            _ => hi.clone(),
        };
        if whole {
            let w = self.term(Term::Prim(Op::IsWhole, vec![t]), b.clone());
            acc = self.and_term(acc, w);
        }
        if let Some(l) = lo {
            let c = self.const_term(Value::Num(std::rc::Rc::new(l.clone())));
            let x = self.term(Term::Prim(Op::Le, vec![c, t]), b.clone());
            acc = self.and_term(acc, x);
        }
        if let Some(h) = hi {
            let c = self.const_term(Value::Num(std::rc::Rc::new(h.clone())));
            let x = self.term(Term::Prim(Op::Le, vec![t, c]), b.clone());
            acc = self.and_term(acc, x);
        }
        acc
    }
}
