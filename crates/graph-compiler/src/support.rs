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
        let mut made = t;
        while let Term::Cast(y) = self.terms[made as usize] {
            made = y;
        }
        if let Term::Each(EachKind::Map, _, args) = &self.terms[made as usize] {
            let xs = args[0];
            if matches!(&*self.term_desc[xs as usize], Desc::VecT(..)) {
                return self.len_term(xs);
            }
        }
        // the members last to first: as long as the list reversed
        if let Term::Prim(Op::List(ListOp::Reversed), a) = &self.terms[made as usize] {
            let xs = a[0];
            if matches!(&*self.term_desc[xs as usize], Desc::VecT(..)) {
                return self.len_term(xs);
            }
        }
        // a part of a list at positions proven in it, `xs[from..to]`: as long as the
        // positions it spans
        if let Term::Prim(Op::List(ListOp::Slice), a) = self.terms[made as usize].clone() {
            return self.term(Term::Prim(Op::Sub, vec![a[2], a[1]]), range(Some(rat(0)), Some(pow2(63) - rat(1)), true));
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

    /// Whether a vector is a part of a list at positions proven in it (`xs[from..to]`, seen
    /// at any set).
    pub fn is_slice(&self, t: TermId) -> bool {
        let mut made = t;
        while let Term::Cast(y) = self.terms[made as usize] {
            made = y;
        }
        matches!(self.terms[made as usize], Term::Prim(Op::List(ListOp::Slice), _))
    }

    /// The member of a vector at a position proven to be there, as a term. A list made by a
    /// `for` that keeps every member (`[f for x in xs]`) has at each position its body for
    /// the member of the list it walks there: it is read there, and the list need not be
    /// made (`menu.values[0]` is the value of the first pair). Only for a body that walks
    /// nothing and calls nothing (no template of its own reads the member).
    pub fn index_term(&mut self, t: TermId, i: TermId, d: Rc<Desc>) -> TermId {
        // (the same list seen at another set is the same list)
        let mut made = t;
        while let Term::Cast(y) = self.terms[made as usize] {
            made = y;
        }
        if let Term::Each(EachKind::Map, tpl, args) = self.terms[made as usize].clone() {
            let xs = args[0];
            if let (Some(body), true) = (
                self.templates[tpl].body,
                matches!(&*self.term_desc[xs as usize], Desc::VecT(..)),
            ) {
                if self.walks_nothing(body) {
                    let ed = self.templates[tpl].params[0].clone();
                    let x = self.index_term(xs, i, ed);
                    let mut memo = BTreeMap::new();
                    let m = self.with_param(body, tpl, x, &mut memo);
                    return if self.term_desc[m as usize] == d { m } else { self.term(Term::Cast(m), d) };
                }
            }
        }
        self.term(Term::Prim(Op::Index, vec![t, i]), d)
    }

    /// The member of a vector at a known position a `match` proved there (`Term::Field`
    /// of a number), as a term: as `index_term`, a member of a list made by a `for` is the
    /// `for`'s body for the member of the list it walks there.
    pub fn position_term(&mut self, t: TermId, k: &Value, d: Rc<Desc>) -> TermId {
        let mut made = t;
        while let Term::Cast(y) = self.terms[made as usize] {
            made = y;
        }
        if let Term::Each(EachKind::Map, tpl, args) = self.terms[made as usize].clone() {
            let xs = args[0];
            if let (Some(body), true) = (
                self.templates[tpl].body,
                matches!(&*self.term_desc[xs as usize], Desc::VecT(..)),
            ) {
                if self.walks_nothing(body) {
                    let ed = self.templates[tpl].params[0].clone();
                    let x = self.position_term(xs, k, ed);
                    let mut memo = BTreeMap::new();
                    let m = self.with_param(body, tpl, x, &mut memo);
                    return if self.term_desc[m as usize] == d { m } else { self.term(Term::Cast(m), d) };
                }
            }
        }
        self.term(Term::Field(t, k.clone()), d)
    }

    /// Whether a term is a list made by a `for` that keeps every member of a list (seen at
    /// any set).
    pub fn made_by_map(&self, t: TermId) -> bool {
        let mut made = t;
        while let Term::Cast(y) = self.terms[made as usize] {
            made = y;
        }
        matches!(&self.terms[made as usize], Term::Each(EachKind::Map, _, args)
            if matches!(&*self.term_desc[args[0] as usize], Desc::VecT(..)))
    }

    /// Whether a term walks no list and works out no template.
    fn walks_nothing(&self, t: TermId) -> bool {
        let mut stack = vec![t];
        while let Some(x) = stack.pop() {
            match &self.terms[x as usize] {
                Term::Each(..) | Term::Call(..) => return false,
                term => stack.extend(term.children()),
            }
        }
        true
    }

    /// The term with template `tpl`'s member (its parameter 0) as `x`.
    fn with_param(&mut self, t: TermId, tpl: usize, x: TermId, memo: &mut BTreeMap<TermId, TermId>) -> TermId {
        if let Some(m) = memo.get(&t) {
            return *m;
        }
        let term = self.terms[t as usize].clone();
        let out = match term {
            Term::Param(p, 0) if p == tpl => x,
            _ => {
                let kids = term.children();
                let nk: Vec<TermId> = kids.iter().map(|k| self.with_param(*k, tpl, x, memo)).collect();
                if nk == kids {
                    t
                } else {
                    let d = self.term_desc[t as usize].clone();
                    self.term(term.with_children(&nk), d)
                }
            }
        };
        memo.insert(t, out);
        out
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

    /// How many keys back an ask a template makes of its own answers is (a rule that reads its
    /// own members, `fib[n - 2]`: 2): `at`, the key asked, is the template's one given less a
    /// whole number above 0. `None` for an ask at any other key.
    pub fn asked_back(&self, tpl: usize, at: TermId) -> Option<i128> {
        use num_traits::ToPrimitive;
        let strip = |mut t: TermId| {
            while let Term::Cast(x) = self.terms[t as usize] {
                t = x;
            }
            t
        };
        let given = |t: TermId| matches!(self.terms[strip(t) as usize], Term::Param(y, 0) if y == tpl);
        let whole = |t: TermId| match &self.terms[strip(t) as usize] {
            Term::Const(Value::Num(r)) if r.is_integer() => r.to_integer().to_i128(),
            _ => None,
        };
        // (a list key's tail: its `rest`, the list one member shorter, is one key back, its keys
        // counted by their lengths; `rest.rest` and `xs[2..]` two)
        let tail = |t: TermId| -> Option<i128> {
            let (mut t, mut back) = (strip(t), 0i128);
            loop {
                if given(t) {
                    return Some(back);
                }
                match &self.terms[t as usize] {
                    Term::Field(x, Value::Kw(f)) if &**f == "rest" => {
                        back += 1;
                        t = strip(*x);
                    }
                    Term::Prim(Op::List(crate::value::ListOp::Slice), a) if a.len() == 3 => {
                        // (to the list's end: its `len`, or its `len` less nothing)
                        let end = match &self.terms[strip(a[2]) as usize] {
                            Term::Prim(Op::Len, l) => l.len() == 1 && strip(l[0]) == strip(a[0]),
                            Term::Prim(Op::Sub, s) if s.len() == 2 && whole(s[1]) == Some(0) => {
                                matches!(&self.terms[strip(s[0]) as usize], Term::Prim(Op::Len, l) if l.len() == 1 && strip(l[0]) == strip(a[0]))
                            }
                            _ => false,
                        };
                        if !end {
                            return None;
                        }
                        back += whole(a[1])?;
                        t = strip(a[0]);
                    }
                    _ => return None,
                }
            }
        };
        let back = match &self.terms[strip(at) as usize] {
            Term::Field(..) | Term::Prim(Op::List(_), _) => tail(at),
            Term::Prim(Op::Sub, a) if a.len() == 2 && given(a[0]) => whole(a[1]),
            Term::Prim(Op::Add, a) if a.len() == 2 && given(a[0]) => whole(a[1]).map(|c| -c),
            Term::Prim(Op::Add, a) if a.len() == 2 && given(a[1]) => whole(a[0]).map(|c| -c),
            _ => None,
        };
        back.filter(|c| *c > 0)
    }

    /// How the work of a template that asks for its own answers asks for them: how many keys
    /// back each ask a few keys back is (`asked_back`), and whether it asks any other way (at
    /// another key, with more givens, or from a walk).
    pub fn asks_back(&self, tpl: usize) -> (Vec<i128>, bool) {
        let (mut back, mut other) = (Vec::new(), false);
        let mut seen = std::collections::HashSet::new();
        let mut stack: Vec<TermId> = self.templates[tpl].body.into_iter().collect();
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            match &self.terms[t as usize] {
                Term::Call(y, args) if *y == tpl => match (args.len(), args.first().and_then(|a| self.asked_back(tpl, *a))) {
                    (1, Some(c)) => back.push(c),
                    _ => other = true,
                },
                Term::Each(_, y, _) if *y == tpl => other = true,
                Term::Each(_, y, _) => {
                    // (a walk whose work asks for this template's answers)
                    let mut inner = vec![*y];
                    let mut seen_t = std::collections::HashSet::new();
                    while let Some(u) = inner.pop() {
                        if !seen_t.insert(u) {
                            continue;
                        }
                        let mut st: Vec<TermId> = self.templates[u].body.into_iter().collect();
                        let mut seen_u = std::collections::HashSet::new();
                        while let Some(x) = st.pop() {
                            if !seen_u.insert(x) {
                                continue;
                            }
                            match &self.terms[x as usize] {
                                Term::Call(z, _) if *z == tpl => other = true,
                                Term::Each(_, z, _) | Term::Call(z, _) => inner.push(*z),
                                _ => {}
                            }
                            st.extend(self.terms[x as usize].children());
                        }
                    }
                }
                _ => {}
            }
            stack.extend(self.terms[t as usize].children());
        }
        back.sort_unstable();
        back.dedup();
        (back, other)
    }

    /// The least of a set of whole numbers that holds every whole number from it on, up to its
    /// greatest if it has one (`Nat`: 0; `UInt8`: 0), and 0 for every list of some members
    /// (`[F64; _]`, its keys counted by their lengths); `None` for any other set.
    pub fn whole_from(d: &Desc) -> Option<i128> {
        use num_traits::ToPrimitive;
        match d {
            // (a set of lists with any members after the ones it names: its keys counted by
            // their lengths, every length from that of `[]` on)
            Desc::VecT(fixed, Some(_)) if fixed.is_empty() => Some(0),
            Desc::Range { lo: Some(l), whole: true, .. } if l.is_integer() => l.to_integer().to_i128(),
            _ => None,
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
