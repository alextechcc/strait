//! Known values and the descriptors of the residual layer's terms.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use proc_macro2::Span;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::rc::Rc;

pub type Rat = BigRational;
pub type TermId = u32;

/// The most whole numbers kept made (`small_num`).
const SMALL_NUMS: usize = 1 << 16;

thread_local! {
    /// The whole numbers from 0 below `SMALL_NUMS`, each made once when first needed: a
    /// count, a length or a position is made at every step of a walk, and a `Rat` is three
    /// allocations (an `Rc` and two `BigInt`s). The same number either way: only where it is
    /// kept differs.
    static SMALL: RefCell<Vec<Option<Rc<Rat>>>> = const { RefCell::new(Vec::new()) };
}

/// The whole number `n` as a shared `Rat`, when it is one of those kept (`SMALL_NUMS`).
pub fn small_num(n: i128) -> Option<Rc<Rat>> {
    if n < 0 || n >= SMALL_NUMS as i128 {
        return None;
    }
    let i = n as usize;
    SMALL.with(|t| {
        let mut t = t.borrow_mut();
        if t.len() <= i {
            t.resize((i + 1).next_power_of_two().max(256), None);
        }
        Some(t[i].get_or_insert_with(|| Rc::new(rat(n as i64))).clone())
    })
}

pub fn rat(n: i64) -> Rat {
    Rat::from_integer(BigInt::from(n))
}
pub fn rat_big(n: BigInt) -> Rat {
    Rat::from_integer(n)
}
pub fn pow2(bits: u32) -> Rat {
    rat_big(BigInt::one() << bits)
}
pub fn is_whole(r: &Rat) -> bool {
    r.denom().is_one()
}

pub struct TagDef {
    pub id: usize,
    pub name: String,
    /// Payload type; `None` for a payload-less tag.
    pub payload: RefCell<Option<Rc<Desc>>>,
    pub has_payload: bool,
    pub failure: bool,
    /// Declared in the unit (a Rust type is generated for it), as opposed to the prelude.
    pub user: bool,
    pub impls: RefCell<HashMap<String, Value>>,
    pub span: Span,
}

impl TagDef {
    /// Whether it is `true` or `false`, the two tags `Cx::new` makes first: a Bool is not made
    /// by the expression `id`, so it is not in `Id`.
    pub fn is_bool(&self) -> bool {
        self.id < 2
    }

    /// Its Rust name, as a variant of an `enum`: its name when that is one word (`OnClick`,
    /// `None`), else its path in one word, each part capitalised (`shopping → rows → 0` is
    /// `ShoppingRows0`, `k → "b"` is `KB`), as a programmer would name it.
    pub fn rust_name(&self) -> String {
        let word = |s: &str| {
            !s.is_empty()
                && s.chars().all(|c| c.is_alphanumeric() || c == '_')
                && !s.starts_with(|c: char| c.is_ascii_digit())
        };
        if word(&self.name) {
            return self.name.clone();
        }
        let mut out = String::new();
        for part in self.name.split(" → ") {
            let kept: String = part.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
            let mut cs = kept.chars();
            if let Some(c) = cs.next() {
                out.extend(c.to_uppercase());
                out.push_str(cs.as_str());
            }
        }
        if !word(&out) {
            out.insert_str(0, "Id");
        }
        out
    }
}

impl fmt::Debug for TagDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[derive(Debug)]
pub struct ExternTy {
    pub id: usize,
    pub name: String,
    /// Rust path as written, or the bare name.
    pub path: String,
    pub tokens: proc_macro2::TokenStream,
}

/// What the library does with texts as the program runs (book section 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextOp {
    Split,
    Join,
    Trim,
    Upper,
    Lower,
    Replace,
    Chars,
    /// Whether the whole text matches a regex (the second input, a constant).
    Matches,
}

/// What the library does with lists as the program runs, beyond what the language says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListOp {
    /// The members added up, from the last: the library's `sum`, `first + rest.sum`.
    Sum,
    /// The members multiplied together, from the last: `product`.
    Product,
    /// The first of the least members of a list known not to be empty, by `<=`: `min`.
    Min,
    /// The first of the greatest members of a list known not to be empty, by `>=`: `max`.
    Max,
    Sort,
    /// The members last to first: the library's `reversed`.
    Reversed,
    /// The distinct members of a list, in the order they first come (a set made with `in`).
    Distinct,
    /// Whether a list has a member equal to a value.
    Contains,
    /// The map of a list of `[name, value]` pairs.
    ToMap,
    /// Whether no name of a list of `[name, value]` pairs comes with two different values.
    UniqueKeys,
    /// Whether no two members of a list are equal (`==`): the library's `is_unique`.
    IsUnique,
    /// Each member with its position, `[[0, a], [1, b], …]`.
    Enumerated,
    /// Each member with the one after it, `[[a, b], [b, c], …]`.
    Pairs,
    /// `from..to` with `to` not known when compiling: the whole numbers from one to before
    /// the other.
    Range,
    /// `xs[from..to]` with positions not known when compiling, proven in the list (the
    /// middle of `[first, ..middle, last]`, section 4).
    Slice,
}

#[derive(Clone)]
pub enum Value {
    Num(Rc<Rat>),
    F64(f64),
    F32(f32),
    Str(Rc<str>),
    Kw(Rc<str>),
    Map(Rc<BTreeMap<Value, Value>>),
    Tag(Rc<TagDef>, Option<Rc<Value>>),
    Site(u32),
}

pub struct MapTy {
    /// Known keys to (required, type).
    pub entries: BTreeMap<Value, (bool, Rc<Desc>)>,
    pub pairs: Vec<(Rc<Desc>, Rc<Desc>)>,
    pub closed: bool,
}

pub enum Desc {
    Rational,
    F64,
    F32,
    Str,
    /// Every value the expression `id` makes: the set `Id` (book, "Identity").
    /// Not the Bools.
    Tags,
    Keyword,
    Any,
    Never,
    Site,
    /// An interval of exact numbers; the compiler's own normal form for number ranges.
    Range {
        lo: Option<Rat>,
        hi: Option<Rat>,
        whole: bool,
    },
    Tag(Rc<TagDef>, Option<Rc<Desc>>),
    Extern(Rc<ExternTy>),
    Single(Value),
    Union(Vec<Rc<Desc>>),
    MapT(MapTy),
    VecT(Vec<Rc<Desc>>, Option<Rc<Desc>>),
    /// `[T; n]` given by Rust as a whole: a Rust array of `n` members of one type, read by
    /// position (section 12). The language sees the list `[T, T, …]`.
    Array(Rc<Desc>, usize),
}

// ---------------------------------------------------------------- constructors and helpers

impl Value {
    pub fn int(n: i64) -> Value {
        Value::Num(small_num(n as i128).unwrap_or_else(|| std::rc::Rc::new(rat(n))))
    }
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }
    pub fn kw(s: &str) -> Value {
        Value::Kw(Rc::from(s))
    }
    pub fn map(m: BTreeMap<Value, Value>) -> Value {
        Value::Map(Rc::new(m))
    }
    pub fn vector(vs: Vec<Value>) -> Value {
        Value::map(
            vs.into_iter()
                .enumerate()
                .map(|(i, v)| (Value::int(i as i64), v))
                .collect(),
        )
    }
    pub fn as_num(&self) -> Option<&Rat> {
        match self {
            Value::Num(r) => Some(r),
            _ => None,
        }
    }
    pub fn as_map(&self) -> Option<&BTreeMap<Value, Value>> {
        match self {
            Value::Map(m) => Some(m),
            _ => None,
        }
    }
    fn rank(&self) -> u8 {
        match self {
            Value::Num(_) => 0,
            Value::F32(_) => 1,
            Value::F64(_) => 2,
            Value::Str(_) => 3,
            Value::Kw(_) => 4,
            Value::Map(_) => 6,
            Value::Tag(..) => 7,
            Value::Site(_) => 9,
        }
    }
}

/// If the map's keys are exactly 0..n-1, its values in order.
pub fn as_vector<V>(m: &BTreeMap<Value, V>) -> Option<Vec<&V>> {
    let mut out = Vec::with_capacity(m.len());
    for (i, (k, v)) in m.iter().enumerate() {
        match k {
            Value::Num(r) if is_whole(r) && r.numer().to_usize() == Some(i) => out.push(v),
            _ => return None,
        }
    }
    Some(out)
}

fn total_f64(a: f64, b: f64) -> Ordering {
    a.total_cmp(&b)
}

/// The order of values, total over all of them.
impl Ord for Value {
    fn cmp(&self, o: &Value) -> Ordering {
        match (self, o) {
            (Value::Num(a), Value::Num(b)) => a.cmp(b),
            (Value::F64(a), Value::F64(b)) => total_f64(*a, *b),
            (Value::F32(a), Value::F32(b)) => a.total_cmp(b),
            (Value::Str(a), Value::Str(b)) => a.cmp(b),
            (Value::Kw(a), Value::Kw(b)) => a.cmp(b),
            (Value::Map(a), Value::Map(b)) => a.iter().cmp(b.iter()),
            (Value::Tag(a, pa), Value::Tag(b, pb)) => a
                .name
                .cmp(&b.name)
                .then(a.id.cmp(&b.id))
                .then_with(|| pa.cmp(pb)),
            (Value::Site(a), Value::Site(b)) => a.cmp(b),
            _ => self.rank().cmp(&o.rank()),
        }
    }
}
impl PartialOrd for Value {
    fn partial_cmp(&self, o: &Value) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Value {
    fn eq(&self, o: &Value) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Value {}
/// Agrees with the order above: equal values hash alike (a map by its length only).
impl std::hash::Hash for Value {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.rank().hash(h);
        match self {
            Value::Num(r) => r.hash(h),
            Value::F64(x) => x.to_bits().hash(h),
            Value::F32(x) => x.to_bits().hash(h),
            Value::Str(t) | Value::Kw(t) => t.hash(h),
            Value::Map(m) => m.len().hash(h),
            Value::Tag(k, _) => k.id.hash(h),
            Value::Site(n) => n.hash(h),
        }
    }
}

/// A structural order on abstract values.

impl Desc {
    fn rank(&self) -> u8 {
        match self {
            Desc::Rational => 0,
            Desc::F64 => 1,
            Desc::F32 => 2,
            Desc::Str => 3,
            Desc::Keyword => 4,
            Desc::Tags => 5,
            Desc::Any => 7,
            Desc::Never => 8,
            Desc::Site => 9,
            Desc::Range { .. } => 10,
            Desc::Tag(..) => 11,
            Desc::Extern(_) => 12,
            Desc::Single(_) => 13,
            Desc::Union(_) => 14,
            Desc::MapT(_) => 16,
            Desc::VecT(..) => 17,
            Desc::Array(..) => 18,
        }
    }
}

/// A fixed order on descriptors; equality is sameness of normal forms.
impl Ord for Desc {
    fn cmp(&self, o: &Desc) -> Ordering {
        if std::ptr::eq(self, o) {
            return Ordering::Equal;
        }
        match (self, o) {
            (
                Desc::Range {
                    lo: a,
                    hi: b,
                    whole: w,
                },
                Desc::Range {
                    lo: c,
                    hi: d,
                    whole: x,
                },
            ) => a.cmp(c).then_with(|| b.cmp(d)).then(w.cmp(x)),
            (Desc::Tag(a, pa), Desc::Tag(b, pb)) => a.id.cmp(&b.id).then_with(|| pa.cmp(pb)),
            (Desc::Extern(a), Desc::Extern(b)) => a.id.cmp(&b.id),
            (Desc::Single(a), Desc::Single(b)) => a.cmp(b),
            (Desc::Union(a), Desc::Union(b)) => a.cmp(b),
            (Desc::MapT(a), Desc::MapT(b)) => a
                .closed
                .cmp(&b.closed)
                .then_with(|| a.entries.iter().cmp(b.entries.iter()))
                .then_with(|| a.pairs.cmp(&b.pairs)),
            (Desc::VecT(a, r), Desc::VecT(b, s)) => a.cmp(b).then_with(|| r.cmp(s)),
            (Desc::Array(a, n), Desc::Array(b, m)) => a.cmp(b).then_with(|| n.cmp(m)),
            _ => self.rank().cmp(&o.rank()),
        }
    }
}
impl PartialOrd for Desc {
    fn partial_cmp(&self, o: &Desc) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Desc {
    fn eq(&self, o: &Desc) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Desc {}

/// Normal form of a union.
pub fn union_of(members: Vec<Rc<Desc>>) -> Rc<Desc> {
    let mut flat: Vec<Rc<Desc>> = Vec::new();
    fn push(flat: &mut Vec<Rc<Desc>>, d: &Rc<Desc>) {
        match &**d {
            Desc::Union(ms) => ms.iter().for_each(|m| push(flat, m)),
            Desc::Never => {}
            _ => flat.push(d.clone()),
        }
    }
    for m in &members {
        push(&mut flat, m);
    }
    if flat.iter().any(|d| matches!(**d, Desc::Any)) {
        return Rc::new(Desc::Any);
    }
    flat.sort();
    flat.dedup();
    match flat.len() {
        0 => Rc::new(Desc::Never),
        1 => flat.pop().unwrap(),
        _ => Rc::new(Desc::Union(flat)),
    }
}

/// `Single(v)`, normalized: a payload-less tag value is `Tag(K)`.
pub fn single(v: Value) -> Rc<Desc> {
    match &v {
        Value::Tag(k, None) => Rc::new(Desc::Tag(k.clone(), None)),
        Value::Tag(k, Some(p)) => Rc::new(Desc::Tag(k.clone(), Some(single((**p).clone())))),
        _ => Rc::new(Desc::Single(v)),
    }
}

pub fn range(lo: Option<Rat>, hi: Option<Rat>, whole: bool) -> Rc<Desc> {
    Rc::new(Desc::Range { lo, hi, whole })
}

// ---------------------------------------------------------------- display

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Num(r) => {
                if is_whole(r) {
                    write!(f, "{}", r.numer())
                } else {
                    write!(f, "{}/{}", r.numer(), r.denom())
                }
            }
            Value::F64(x) => write!(f, "{x:?}f64"),
            Value::F32(x) => write!(f, "{x:?}f32"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::Kw(k) => write!(f, ".{k}"),
            Value::Map(m) => {
                if let Some(vs) = as_vector(m) {
                    write!(f, "[")?;
                    for (i, v) in vs.iter().enumerate() {
                        if i > 0 {
                            write!(f, " ")?;
                        }
                        write!(f, "{v}")?;
                    }
                    write!(f, "]")
                } else {
                    write!(f, "{{")?;
                    for (i, (k, v)) in m.iter().enumerate() {
                        if i > 0 {
                            write!(f, " ")?;
                        }
                        write!(f, "{k} {v}")?;
                    }
                    write!(f, "}}")
                }
            }
            Value::Tag(k, None) => write!(f, "{}", k.name),
            Value::Tag(k, Some(p)) => write!(f, "{}({})", k.name, p),
            Value::Site(_) => write!(f, "<site>"),
        }
    }
}

impl fmt::Display for Desc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Desc::Rational => write!(f, "Rational"),
            Desc::F64 => write!(f, "F64"),
            Desc::F32 => write!(f, "F32"),
            Desc::Str => write!(f, "Str"),
            Desc::Keyword => write!(f, "Keyword"),
            Desc::Tags => write!(f, "Id"),
            Desc::Any => write!(f, "any"),
            Desc::Never => write!(f, "never"),
            Desc::Site => write!(f, "Site"),
            Desc::Range { lo, hi, whole } => {
                let s = |b: &Option<Rat>| b.as_ref().map(|r| Value::Num(std::rc::Rc::new(r.clone())).to_string());
                write!(
                    f,
                    "{} in [{}, {}]",
                    if *whole { "Int" } else { "Rational" },
                    s(lo).unwrap_or("-inf".into()),
                    s(hi).unwrap_or("+inf".into())
                )
            }
            Desc::Tag(k, None) => write!(f, "{}", k.name),
            Desc::Tag(k, Some(p)) => write!(f, "{}({})", k.name, p),
            Desc::Extern(e) => write!(f, "{}", e.name),
            Desc::Single(v) => write!(f, "={v}"),
            Desc::Union(ms) => {
                for (i, m) in ms.iter().enumerate() {
                    if i > 0 {
                        write!(f, " | ")?;
                    }
                    write!(f, "{m}")?;
                }
                Ok(())
            }
            Desc::MapT(m) => {
                write!(f, "{{")?;
                let mut first = true;
                for (k, (req, d)) in &m.entries {
                    if !first {
                        write!(f, " ")?;
                    }
                    first = false;
                    write!(f, "{k}{} {d}", if *req { "" } else { "?" })?;
                }
                for (k, v) in &m.pairs {
                    if !first {
                        write!(f, " ")?;
                    }
                    first = false;
                    write!(f, "{k} {v}")?;
                }
                write!(f, "}}")
            }
            Desc::VecT(ps, rest) => {
                write!(f, "[")?;
                for (i, p) in ps.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{p}")?;
                }
                if let Some(r) = rest {
                    write!(f, "{}..{r}", if ps.is_empty() { "" } else { " " })?;
                }
                write!(f, "]")
            }
            Desc::Array(e, n) => write!(f, "[{e}; {n}]"),
        }
    }
}

pub fn rat_floor(r: &Rat) -> Rat {
    // (a whole number is its own floor: `num-rational` divides it by 1)
    if r.is_integer() {
        return r.clone();
    }
    r.floor()
}
pub fn rat_ceil(r: &Rat) -> Rat {
    if r.is_integer() {
        return r.clone();
    }
    r.ceil()
}
pub fn rat_trunc(r: &Rat) -> Rat {
    r.trunc()
}
/// Round half away from zero.
pub fn rat_round(r: &Rat) -> Rat {
    let half = Rat::new(BigInt::one(), BigInt::from(2));
    if r.is_negative() {
        (r - half).ceil()
    } else {
        (r + half).floor()
    }
}

/// Round an exact number to the nearest `f64`, ties to even.
pub fn rat_to_f64(r: &Rat) -> f64 {
    if r.is_zero() {
        return 0.0;
    }
    let neg = r.is_negative();
    let n: BigInt = r.numer().abs();
    let d: BigInt = r.denom().clone();
    // q = floor(n * 2^shift / d) has 56 or 57 significant bits
    let shift: i64 = 56 + d.bits() as i64 - n.bits() as i64;
    let (num, den) = if shift >= 0 {
        (&n << (shift as usize), d)
    } else {
        (n.clone(), &d << ((-shift) as usize))
    };
    let q: BigInt = &num / &den;
    let sticky = !(&num % &den).is_zero();
    let bits = q.bits() as i64;
    let top = bits - 1 - shift; // the value lies in [2^top, 2^(top+1))
    if top > 1023 {
        return if neg {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let mut drop = bits - 53;
    if top < -1022 {
        drop += -1022 - top;
    }
    let mant: u64 = if drop >= bits + 1 {
        0
    } else {
        let m: BigInt = &q >> (drop as usize);
        let rem: BigInt = &q - (&m << (drop as usize));
        let half: BigInt = BigInt::one() << ((drop - 1) as usize);
        let mut m = m.to_u64().unwrap();
        if rem > half || (rem == half && (sticky || m & 1 == 1)) {
            m += 1;
        }
        m
    };
    let mut x = mant as f64;
    let mut k = drop - shift;
    while k > 0 {
        let s = k.min(900);
        x *= 2f64.powi(s as i32);
        k -= s;
    }
    while k < 0 {
        let s = (-k).min(900);
        x /= 2f64.powi(s as i32);
        k += s;
    }
    if neg {
        -x
    } else {
        x
    }
}

pub fn rat_to_f32(r: &Rat) -> f32 {
    // Double rounding is avoided by rounding from the exact decimal expansion when the
    // f64 result sits on an f32 rounding boundary; in every other case f64 -> f32 is exact rounding.
    let d = rat_to_f64(r);
    let f = d as f32;
    if !f.is_finite() || f64_to_rat(d).map(|x| &x == r).unwrap_or(false) {
        return f;
    }
    // d was inexact: compare r against the midpoint between f's neighbours to fix ties.
    let fr = f64_to_rat(f as f64).unwrap();
    let (lo, hi) = if &fr <= r {
        (f, f.next_up())
    } else {
        (f.next_down(), f)
    };
    if !lo.is_finite() || !hi.is_finite() {
        return f;
    }
    let lr = f64_to_rat(lo as f64).unwrap();
    let hr = f64_to_rat(hi as f64).unwrap();
    let mid = (&lr + &hr) / rat(2);
    match r.cmp(&mid) {
        Ordering::Less => lo,
        Ordering::Greater => hi,
        Ordering::Equal => {
            if lo.to_bits() & 1 == 0 {
                lo
            } else {
                hi
            }
        }
    }
}

pub fn f64_to_rat(f: f64) -> Option<Rat> {
    Rat::from_float(f)
}
