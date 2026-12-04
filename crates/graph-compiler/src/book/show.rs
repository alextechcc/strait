//! Writing a value as the language writes it (`show`, section 10), and writing the set a
//! value is known to be in.

use graph_syntax::book::name_text;
use super::eval::{err, Ev, R};
use super::val::*;
use crate::facts::V3;
use crate::value::{is_whole, Desc, Rat, Value};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use proc_macro2::Span;
use std::collections::BTreeSet;

/// An exact number as it is written: whole, a decimal that ends, or `n / d`.
pub fn fmt_rat(r: &Rat) -> String {
    if is_whole(r) {
        return r.numer().to_string();
    }
    let mut d = r.denom().clone();
    let (mut twos, mut fives) = (0u32, 0u32);
    let two = BigInt::from(2);
    let five = BigInt::from(5);
    while (&d % &two).is_zero() {
        d /= &two;
        twos += 1;
    }
    while (&d % &five).is_zero() {
        d /= &five;
        fives += 1;
    }
    if d.is_one() {
        let digits = twos.max(fives) as usize;
        let scaled = r * Rat::from_integer(num_traits::pow(BigInt::from(10), digits));
        let n = scaled.numer().abs();
        let s = format!("{:0>width$}", n.to_string(), width = digits + 1);
        let (int, frac) = s.split_at(s.len() - digits);
        let frac = frac.trim_end_matches('0');
        let sign = if r.is_negative() { "-" } else { "" };
        return format!("{sign}{int}.{frac}");
    }
    format!("{} / {}", r.numer(), r.denom())
}

/// A float as its `repr` writes it (`F64` in the prelude), for messages and the Rust
/// boundary, which have no evaluator to hand: the same text (`library_tests.rs` checks).
fn fmt_float(f: f64, kind: &str, suffix: &str, shown: String) -> String {
    if f.is_nan() {
        return format!("({kind}: {{ holds: NotANumber }})");
    }
    if f.is_infinite() {
        let which = if f > 0.0 { "Infinity" } else { "MinusInfinity" };
        return format!("({kind}: {{ holds: {which} }})");
    }
    // `-0f64` is the literal `-0`, which is 0
    if f == 0.0 && f.is_sign_negative() {
        return format!("-(0{suffix})");
    }
    format!("{shown}{suffix}")
}

/// A known scalar as the language writes it. A float is written as its `repr` writes it:
/// `2.5f64`.
pub fn fmt_value(v: &Value) -> String {
    match v {
        Value::Num(r) => fmt_rat(r),
        Value::F64(f) => fmt_float(*f, "F64", "f64", format!("{f}")),
        Value::F32(f) => fmt_float(*f as f64, "F32", "f32", format!("{f}")),
        Value::Str(s) => format!("{:?}", &**s),
        Value::Tag(t, None) => t.name.clone(),
        other => format!("{other}"),
    }
}

/// How a set of exact numbers is written: what it is narrowed from (`Int`, `Rational`), the
/// step as `% m == r` tests, and the intervals as bounds.
pub fn numset_text(ns: &super::numset::NumSet) -> String {
    use super::numset::Step;
    use std::ops::Bound::*;
    if ns.is_empty() {
        return "never".into();
    }
    let iv_text = |l: &std::ops::Bound<Rat>, h: &std::ops::Bound<Rat>| -> Vec<String> {
        let mut out = Vec::new();
        match l {
            Included(x) => out.push(format!(">= {}", fmt_rat(x))),
            Excluded(x) => out.push(format!("> {}", fmt_rat(x))),
            Unbounded => {}
        }
        match h {
            Included(x) => out.push(format!("<= {}", fmt_rat(x))),
            Excluded(x) => out.push(format!("< {}", fmt_rat(x))),
            Unbounded => {}
        }
        out
    };
    let mut parts: Vec<String> = Vec::new();
    match &ns.step {
        Step::All => parts.push("Rational".into()),
        s if *s == Step::whole() => parts.push("Int".into()),
        Step::Every { m, res } => {
            let below = ns.ivs.first().is_some_and(|iv| match &iv.0 {
                Unbounded => true,
                Included(x) | Excluded(x) => x.is_negative(),
            });
            let above = ns.ivs.last().is_some_and(|iv| match &iv.1 {
                Unbounded => true,
                Included(x) | Excluded(x) => x.is_positive(),
            });
            let mut alts = Vec::new();
            for r in res {
                if r.is_zero() {
                    alts.push(format!("% {} == 0", fmt_rat(m)));
                    continue;
                }
                if above {
                    alts.push(format!("% {} == {}", fmt_rat(m), fmt_rat(r)));
                }
                if below {
                    alts.push(format!("% {} == {}", fmt_rat(m), fmt_rat(&(r - m))));
                }
            }
            parts.push(if alts.len() == 1 {
                alts.pop().unwrap()
            } else {
                format!("({})", alts.join(" | "))
            });
        }
    }
    match ns.ivs.as_slice() {
        [(l, h)] => parts.extend(iv_text(l, h)),
        ivs => {
            let alts: Vec<String> = ivs
                .iter()
                .map(|(l, h)| {
                    let t = iv_text(l, h);
                    match (l, h) {
                        (Included(a), Included(b)) if a == b => format!("== {}", fmt_rat(a)),
                        _ => alt_text(t.join(": ")),
                    }
                })
                .collect();
            parts.push(format!("({})", alts.join(" | ")));
        }
    }
    parts.join(": ")
}

/// A set written as one alternative of `|`: in parentheses when it is a chain, since `:` is
/// looser than `|` (`(Int: > 5) | Deep`).
pub(crate) fn alt_text(t: String) -> String {
    let (mut depth, mut quoted, mut chain) = (0i32, false, false);
    let b = t.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'"' if i == 0 || b[i - 1] != b'\\' => quoted = !quoted,
            _ if quoted => {}
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b':' if depth == 0 => chain = true,
            _ => {}
        }
    }
    if chain {
        format!("({t})")
    } else {
        t
    }
}

/// The name a range of exact numbers has, or how it is written.
/// The set under the members made of it (`V::Res`): what the hover card asks of a set's kind.
pub(crate) fn bare(v: &V) -> &V {
    match v {
        V::Res(_, s) => bare(s),
        v => v,
    }
}

fn range_text(lo: &Option<Rat>, hi: &Option<Rat>, whole: bool) -> String {
    if let (Some(l), Some(h)) = (lo, hi) {
        if l == h {
            return fmt_rat(l);
        }
    }
    if whole {
        for (name, bits, signed) in [
            ("Int8", 8, true),
            ("Int16", 16, true),
            ("Int32", 32, true),
            ("Int64", 64, true),
            ("UInt8", 8, false),
            ("UInt16", 16, false),
            ("UInt32", 32, false),
            ("UInt64", 64, false),
        ] {
            let iv = crate::facts::sized_iv(bits, signed);
            if &iv.lo == lo && &iv.hi == hi {
                return name.to_string();
            }
        }
        if lo.is_none() && hi.is_none() {
            return "Int".into();
        }
        if lo.as_ref().is_some_and(|l| l.is_zero()) && hi.is_none() {
            return "Nat".into();
        }
        // a far end of a sized type's (not an unsigned one's 0): that type, narrowed at the
        // other end (`Int64: >= 0`, a length below 2^63), not the long number written out
        if let (Some(l), Some(h)) = (lo, hi) {
            for (name, bits, signed) in [("Int32", 32, true), ("Int64", 64, true), ("UInt32", 32, false), ("UInt64", 64, false)] {
                let iv = crate::facts::sized_iv(bits, signed);
                let (Some(a), Some(b)) = (&iv.lo, &iv.hi) else { continue };
                if b == h && a <= l {
                    return format!("{name}: >= {}", fmt_rat(l));
                }
                if signed && a == l && h <= b {
                    return format!("{name}: <= {}", fmt_rat(h));
                }
            }
        }
    } else if lo.is_none() && hi.is_none() {
        return "Rational".into();
    }
    let mut s = String::from(if whole { "Int" } else { "Rational" });
    if let Some(l) = lo {
        s.push_str(&format!(": >= {}", fmt_rat(l)));
    }
    if let Some(h) = hi {
        s.push_str(&format!(": <= {}", fmt_rat(h)));
    }
    s
}

pub fn desc_text(d: &Desc) -> String {
    match d {
        Desc::Range { lo, hi, whole } => range_text(lo, hi, *whole),
        Desc::F64 => "F64".into(),
        Desc::F32 => "F32".into(),
        Desc::Str => "Str".into(),
        Desc::Tags => "Id".into(),
        Desc::Any => "_".into(),
        Desc::Never => "never".into(),
        other => format!("{other}"),
    }
}

impl Ev {
    /// The value, where it is needed: known, and not empty (section 3).
    pub fn show_value(&mut self, v: &V, span: Span) -> R<String> {
        // a value that holds itself (`a: { b: a }`) would be written without end
        if self.show_depth > 1_000 {
            return err(
                "E-DEPTH",
                span,
                "this value is too deep to write out (does it hold itself?)",
            );
        }
        // a template that is a text is written as its text (`templates.rs`)
        if super::templates::text_template(v) {
            let t = self.template_text(v, span)?.unwrap_or(V::Never);
            return self.show_value(&t, span);
        }
        self.show_depth += 1;
        let r = self.deep(span, |ev| ev.show_value_inner(v, span));
        self.show_depth -= 1;
        r
    }

    fn show_value_inner(&mut self, v: &V, span: Span) -> R<String> {
        match v {
            // a float is written as its `repr` says (`F64` in the prelude)
            V::Val(x) if super::floats::value_fkind(x).is_some() => {
                match self.repr_text(v, span)? {
                    Some(t) => Ok(t),
                    None => Ok(fmt_value(x)),
                }
            }
            V::Val(x) => Ok(fmt_value(x)),
            // a set held as one value: written as it is written, `== Rational`
            V::Held(s) => Ok(format!("== {}", self.set_text(s, 1))),
            V::Never => err("E-NEVER", span, "this has no value: its set is empty"),
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(x) => self.show_value(&x, span),
                None => err("E-NEVER", span, "this value needs itself"),
            },
            V::Guarded(c, x) => {
                if self.cx.prove(*c) == V3::Yes {
                    self.show_value(x, span)
                } else {
                    err("E-NEVER", span, "this may have no value: its set may be empty")
                }
            }
            V::Struct(sv) => {
                // the conditions first: a struct whose condition fails has no value at all
                for (a, b, sp) in self.struct_conditions(sv)? {
                    match self.condition_fit(&a, &b, sp)? {
                        Fit::Yes => {}
                        Fit::No => return err("E-NEVER", sp, "this struct has no value: one of its conditions does not hold"),
                        _ => return err("E-MANY-VALUES", sp, "whether this struct's condition holds depends on what arrives while the program runs"),
                    }
                }
                let mut parts = Vec::new();
                // (and the entries its rules give at keys that can be listed, `close["("]: ")"`)
                let mut names = sv.fields();
                if sv.pieces.iter().any(|p| matches!(p, Piece::Rule(r) if !r.fields)) {
                    if let Ok(es) = self.entry_names(sv, span) {
                        names.extend(es);
                    }
                }
                let fields = sorted_fields(names);
                for f in fields {
                    let x = self.field(sv, &f, span)?;
                    let s = self.show_value(&x, span).map_err(|mut e| {
                        if e.code != "E-DEPTH" {
                            e.message = format!("field `{f}`: {}", e.message);
                        }
                        e
                    })?;
                    parts.push(format!("{}: {s}", name_text(&f)));
                }
                if parts.is_empty() {
                    Ok("{}".into())
                } else {
                    Ok(format!("{{ {} }}", parts.join(", ")))
                }
            }
            V::List(l) => {
                let mut parts = Vec::new();
                for x in &l.items {
                    parts.push(self.show_value(x, span)?);
                }
                if let Some(t) = &l.tail {
                    let rest = self.show_value(t, span)?;
                    let inner = rest.trim_start_matches('[').trim_end_matches(']');
                    if !inner.is_empty() {
                        parts.push(inner.to_string());
                    }
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            V::Gen(..) => match self.list_ends(v)? {
                Some(false) => super::lists::endless(span),
                _ => match self.list_items(v, span)? {
                    Some(xs) => self.show_value(&super::lists::list_of(xs), span),
                    None => err("E-MANY-VALUES", span, "this is a set of lists, not one list"),
                },
            },
            V::Res(..) | V::Choice(..) => {
                let why = self.not_one_value(v);
                err("E-MANY-VALUES", span, why)
            }
            V::Union(alts) => {
                // when the program runs every value used is one value (section 6)
                if let Some(why) = self.two_answers.get(&(std::rc::Rc::as_ptr(alts) as usize)) {
                    return err("E-NOT-ONE", span, format!("this is not one value: {why}"));
                }
                let alts = alts.clone();
                let texts: Vec<String> = alts.iter().map(|a| self.set_text(a, 1)).collect();
                err(
                    "E-MANY-VALUES",
                    span,
                    format!("this is a set of many values, not one value: it may be {}", texts.join(" or ")),
                )
            }
            _ => err("E-MANY-VALUES", span, "this is a set of many values, not one value"),
        }
    }

    /// The set a value is known to be in, as the language writes it.
    pub fn set_text(&mut self, v: &V, depth: u32) -> String {
        if depth > 6 {
            return "…".into();
        }
        // a template that is a text is the set of texts it is (`templates.rs`)
        if let Some(t) = self.template_text_quiet(v) {
            return self.set_text(&t, depth);
        }
        match v {
            V::Never => "never".into(),
            V::Any => "_".into(),
            V::Val(x) => fmt_value(x),
            V::Ty(d) => desc_text(d),
            V::Num(ns) => numset_text(ns),
            V::Sect(s) => s.text.clone(),
            V::Cmp(op, x) => format!("{} {}", op.text(), self.set_text(x, depth + 1)),
            V::Held(x) => format!("== {}", self.set_text(x, depth + 1)),
            // `s.fields`: the fields as entries, keyed by their names
            V::Fields(sv) => {
                let sv = sv.clone();
                let names = self.field_names(&sv, Span::call_site()).unwrap_or_default();
                let mut parts = Vec::new();
                for f in names {
                    self.lenient += 1;
                    let x = self.field(&sv, &f, Span::call_site());
                    self.lenient -= 1;
                    let t = match x {
                        Ok(x) => self.set_text(&x, depth + 1),
                        Err(e) if e.code == "E-NEVER" => "never".into(),
                        Err(_) => "_".into(),
                    };
                    let k = super::forc::field_name_value(&f);
                    parts.push(format!("self[{}]: {t}", self.set_text(&k, depth + 1)));
                }
                if parts.is_empty() {
                    "{}".into()
                } else {
                    format!("{{ {} }}", parts.join(", "))
                }
            }
            V::Res(_, s) => self.set_text(&s.clone(), depth),
            V::Lazy(i) => self.defs[*i].name.clone(),
            V::Gen(..) => match self.list_items(v, Span::call_site()) {
                Ok(Some(xs)) => self.set_text(&super::lists::list_of(xs), depth),
                // (a list whose members are not all at hand: some list)
                _ => "List".into(),
            },
            // the hover card's (`text_selves`): a regex only the compiler wrote (the texts a
            // template writes) as the texts it is, `f"<p>{Str}</p>"`, else `Str` (a set
            // too intricate to write so, all of whose members are texts)
            V::Regex(r) if self.text_selves.is_some() && !r.written.get() => super::textsets::readable(&r.src).unwrap_or_else(|| "Str".into()),
            V::Regex(r) => format!("r\"{}\"", r.src),
            V::Listed(l) => {
                let m = l.members.clone();
                self.set_text(&m, depth)
            }
            V::Map(m) => {
                let (k, v) = (m.key.clone(), m.value.clone());
                format!(
                    "a map of {} to {}",
                    self.set_text(&k, depth + 1),
                    self.set_text(&v, depth + 1)
                )
            }
            V::ListSet(ls) => {
                let ls = ls.clone();
                // a walk over every list: `[T; _]`, and `List` for any members
                if ls.source_name.as_deref() == Some("List") {
                    if matches!(ls.member, V::Any) {
                        return "List".into();
                    }
                    return format!("[{}; _]", self.set_text(&ls.member, depth + 1));
                }
                let src = match &ls.source_name {
                    Some(n) => n.clone(),
                    None => self.set_text(&ls.source, depth + 1),
                };
                format!(
                    "[{} for _ in {}]",
                    self.set_text(&ls.member, depth + 1),
                    src
                )
            }
            V::Seq(sq) => {
                let sq = sq.clone();
                let mut parts = Vec::new();
                for p in sq.parts.iter() {
                    parts.push(match p {
                        SeqPart::One(x) => self.set_text(x, depth + 1),
                        SeqPart::Many(x) => format!("..{}", self.set_text(x, depth + 1)),
                        SeqPart::Rep { group, count } => {
                            let g = self.set_text(group, depth + 1);
                            let g = g
                                .strip_prefix('[')
                                .and_then(|x| x.strip_suffix(']'))
                                .map(str::to_string)
                                .unwrap_or_else(|| format!("..{g}"));
                            let c = match count {
                                V::Ty(d)
                                    if matches!(&**d, Desc::Range { lo: Some(l), hi: None, whole: true } if l == &crate::value::rat(0)) =>
                                {
                                    "_".to_string()
                                }
                                other => self.set_text(other, depth + 1),
                            };
                            let r = format!("[{g}; {c}]");
                            if sq.parts.len() == 1 {
                                r
                            } else {
                                format!("..{r}")
                            }
                        }
                    });
                }
                if sq.parts.len() == 1 && matches!(sq.parts[0], SeqPart::Rep { .. }) {
                    return parts.pop().unwrap();
                }
                format!("[{}]", parts.join(", "))
            }
            V::Rec(fs) => {
                let parts: Vec<String> = fs
                    .iter()
                    .map(|(f, s)| format!("{}: {}", name_text(f), self.set_text(s, depth + 1)))
                    .collect();
                format!("{{ {} }}", parts.join(", "))
            }
            V::Inter(ps) => {
                let parts: Vec<String> = ps.iter().map(|p| self.set_text(p, depth + 1)).collect();
                parts.join(": ")
            }
            // a copy, at another of its steps, of a struct a view is opening (`view_selves`)
            V::Struct(sv)
                if !self.view_selves.is_empty()
                    && sv.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. }))
                    && super::inspect::same_kind(&self.view_selves, &sv.lit_keys()) =>
            {
                "Self".into()
            }
            V::Struct(_) if matches!(self.every_list(v), Ok(Some(_))) => "List".into(),
            V::Struct(sv) => {
                // the hover card's set: a struct of the kind of one it is written inside is
                // `Self` (a value that holds itself, an `EventHandler`'s `states`), and a
                // value of the program inside it is the program's name for it
                let keys = self.text_selves.as_ref().map(|_| sv.lit_keys());
                if let (Some(selves), Some(keys)) = (&self.text_selves, &keys) {
                    if super::inspect::same_kind(selves, keys) {
                        return "Self".into();
                    }
                    if depth > 0 {
                        if let Some(n) = self.program_value_named(sv) {
                            return n;
                        }
                    }
                }
                if let (Some(selves), Some(keys)) = (self.text_selves.as_mut(), keys) {
                    selves.push(keys);
                }
                let mut parts = Vec::new();
                for f in sorted_fields(sv.fields()) {
                    self.lenient += 1;
                    let x = self.field(sv, &f, Span::call_site());
                    self.lenient -= 1;
                    // (a field that cannot be worked out is in the set of every value; one with
                    // no value, in none)
                    let t = match x {
                        Ok(x) => self.set_text(&x, depth + 1),
                        Err(e) if e.code == "E-NEVER" => "never".into(),
                        Err(_) => "_".into(),
                    };
                    parts.push(format!("{}: {t}", name_text(&f)));
                }
                if let Some(selves) = self.text_selves.as_mut() {
                    selves.pop();
                }
                if parts.is_empty() {
                    "{}".into()
                } else {
                    format!("{{ {} }}", parts.join(", "))
                }
            }
            V::List(l) => {
                let mut parts: Vec<String> = l
                    .items
                    .iter()
                    .map(|x| self.set_text(x, depth + 1))
                    .collect();
                if let Some(t) = &l.tail {
                    parts.push(format!("..{}", self.set_text(t, depth + 1)));
                }
                format!("[{}]", parts.join(", "))
            }
            V::Union(_) | V::Choice(..) | V::Guarded(..) => {
                let mut leaves = Vec::new();
                collect_leaves(v, &mut leaves);
                // numbers of one kind: the smallest interval around them
                let mut lo: Option<Option<Rat>> = None;
                let mut hi: Option<Option<Rat>> = None;
                let mut whole = true;
                let mut all_exact = true;
                for l in &leaves {
                    let (a, b, w) = match l {
                        V::Val(Value::Num(r)) => (Some(Rat::clone(r)), Some(Rat::clone(r)), is_whole(r)),
                        V::Ty(d) => match &**d {
                            Desc::Range { lo, hi, whole } => (lo.clone(), hi.clone(), *whole),
                            _ => {
                                all_exact = false;
                                break;
                            }
                        },
                        _ => {
                            all_exact = false;
                            break;
                        }
                    };
                    whole &= w;
                    lo = Some(match lo {
                        None => a,
                        Some(x) => match (x, a) {
                            (Some(x), Some(a)) => Some(x.min(a)),
                            _ => None,
                        },
                    });
                    hi = Some(match hi {
                        None => b,
                        Some(x) => match (x, b) {
                            (Some(x), Some(b)) => Some(x.max(b)),
                            _ => None,
                        },
                    });
                }
                if all_exact && leaves.len() > 1 && leaves.iter().any(|l| matches!(l, V::Ty(_))) {
                    return range_text(&lo.flatten(), &hi.flatten(), whole);
                }
                let mut seen = BTreeSet::new();
                let mut parts = Vec::new();
                for l in &leaves {
                    let t = alt_text(self.set_text(l, depth + 1));
                    if seen.insert(t.clone()) {
                        parts.push(t);
                    }
                }
                parts.join(" | ")
            }
        }
    }
}

fn collect_leaves(v: &V, out: &mut Vec<V>) {
    match v {
        V::Union(xs) => xs.iter().for_each(|x| collect_leaves(x, out)),
        V::Choice(_, a, b) => {
            collect_leaves(a, out);
            collect_leaves(b, out);
        }
        V::Guarded(_, x) => collect_leaves(x, out),
        V::Res(_, s) => collect_leaves(s, out),
        V::Never => {}
        other => out.push(other.clone()),
    }
}

/// Names that are numbers first, in order, then the others in alphabetical order (section 10).
pub fn sorted_fields(fs: BTreeSet<String>) -> Vec<String> {
    // (a struct's entries after its fields, by key: `entries.rs`)
    if fs.iter().any(|n| graph_syntax::book::is_entry_member(n)) {
        return super::entries::walk_order(fs);
    }
    let mut v: Vec<String> = fs.into_iter().collect();
    v.sort_by(|a, b| match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        _ => a.cmp(b),
    });
    v
}
