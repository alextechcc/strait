//! Small helpers of the terms left for run time:
//! the length of a vector as a term, what a template captures, the interval of a range, and
//! which sized integer set a range is.

use crate::cx::*;
use crate::value::*;
use proc_macro2::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

impl Cx {
    /// The length of a vector, as a term: at least the members written, below 2^63.
    pub fn len_term(&mut self, t: TermId) -> TermId {
        // a list made by a `for` that keeps every member (`[f for x in xs]`) is as long as
        // the list it walks: its length is read there, and the list need not be made
        if let Term::Each(EachKind::Map, _, args) = &self.terms[t as usize] {
            let xs = args[0];
            if matches!(&*self.term_desc[xs as usize], Desc::VecT(..)) {
                return self.len_term(xs);
            }
        }
        let lo = match &*self.term_desc[t as usize] {
            Desc::VecT(ps, _) => ps.len() as i64,
            _ => 0,
        };
        self.term(
            Term::Prim(Op::Len, vec![t]),
            range(Some(rat(lo)), Some(pow2(63) - rat(1)), true),
        )
    }

    /// Maximal sub-terms of a template body that do not depend on its parameters.
    pub fn captured(&self, tpl: usize, body: TermId) -> Vec<TermId> {
        fn depends(cx: &Cx, tpl: usize, t: TermId, memo: &mut BTreeMap<TermId, bool>) -> bool {
            if let Some(b) = memo.get(&t) {
                return *b;
            }
            let b = match &cx.terms[t as usize] {
                Term::Param(p, _) => *p == tpl,
                Term::Call(p, a) if *p == tpl => {
                    a.iter().for_each(|x| {
                        depends(cx, tpl, *x, memo);
                    });
                    true
                }
                other => other
                    .children()
                    .into_iter()
                    .fold(false, |acc, x| depends(cx, tpl, x, memo) || acc),
            };
            memo.insert(t, b);
            b
        }
        let mut memo = BTreeMap::new();
        depends(self, tpl, body, &mut memo);
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut stack = vec![body];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            if !memo[&t] {
                if !matches!(self.terms[t as usize], Term::Const(_)) && !out.contains(&t) {
                    out.push(t);
                }
                continue;
            }
            stack.extend(self.terms[t as usize].children());
        }
        out.sort();
        out
    }

    /// The interval of exact numbers a range is, and whether they are whole.
    pub fn desc_iv(&mut self, d: &Rc<Desc>, span: Span) -> R<(crate::facts::Iv, bool)> {
        match &**d {
            Desc::Range { lo, hi, whole } => Ok((
                crate::facts::Iv {
                    lo: lo.clone(),
                    hi: hi.clone(),
                },
                *whole,
            )),
            _ => err(
                "E-UNBOUNDED",
                span,
                format!("`{d}` is not a range of exact numbers"),
            ),
        }
    }

    /// Which of `Int8` … `UInt64` a set is (its bits and whether it is signed).
    pub fn sized_of(&self, d: &Rc<Desc>) -> Option<(u32, bool)> {
        let name = &self.sized.iter().find(|s| &s.1 == d)?.0;
        let signed = name.starts_with("Int");
        let bits = name
            .trim_start_matches("UInt")
            .trim_start_matches("Int")
            .parse()
            .ok()?;
        Some((bits, signed))
    }
}
