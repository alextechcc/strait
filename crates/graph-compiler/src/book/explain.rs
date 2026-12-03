//! What an error says about the values that decided it: an expression written again with the
//! values of its names put in their place (`lo <= hi` is `9 <= 2`, which is false), a value
//! written short, and what a set of the library is (`Int8` is `Int: Within: { lo: -128, hi: 127 }`).
//!
//! Nothing here decides anything: each piece is worked out again, without failing, the way
//! the program works it out, and only written down.

use super::eval::{quoted, Ev};
use super::val::*;
use graph_syntax::book as ast;
use proc_macro2::Span;

/// The longest a value is written in a message before it is cut short with `…`.
const SHORT: usize = 40;

/// `text` cut to `SHORT` characters.
pub(crate) fn short(text: &str) -> String {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > SHORT {
        let head: String = text.chars().take(SHORT - 1).collect();
        format!("{head}…")
    } else {
        text
    }
}

impl Ev {
    /// A value written short (`9`, `"wide"`, `{ lo: 9, hi: 2 }`), when it is one value that
    /// can be written; a value not known while compiling, or a set of many, gives `None`.
    pub(crate) fn short_value(&mut self, v: &V) -> Option<String> {
        if !v.is_value() || v.is_never() {
            return None;
        }
        if matches!(v, V::Res(..) | V::Choice(..) | V::Guarded(..)) {
            return None;
        }
        let saved = self.lenient;
        self.lenient += 1;
        let t = self.show_value(v, Span::call_site()).ok();
        self.lenient = saved;
        t.map(|t| short(&t))
    }

    /// What `e` works out to, seen from `env`, without failing.
    pub(crate) fn quiet_value(&mut self, e: &ast::Expr, env: &Env) -> Option<V> {
        let saved = self.lenient;
        let why = self.never_why.take();
        let reached = self.reached_never.take();
        self.lenient += 1;
        let v = self.eval(e, env).ok();
        self.lenient = saved;
        self.never_why = why;
        self.reached_never = reached;
        v
    }

    /// `e` written again with the value of each name and field read in it put in its place,
    /// where that is one value (`lo <= hi` with `lo` 9 and `hi` 2 is `9 <= 2`); `None` when no
    /// name in it has a value that can be written.
    pub(crate) fn with_values(&mut self, e: &ast::Expr, env: &Env) -> Option<String> {
        let mut changed = false;
        let t = self.put_values(e, env, &mut changed, true);
        changed.then_some(t)
    }

    fn put_values(&mut self, e: &ast::Expr, env: &Env, changed: &mut bool, top: bool) -> String {
        use ast::ExprKind as K;
        match &e.kind {
            K::Name(_) | K::Outer { .. } | K::Field { .. } | K::Index { .. } => {
                if let Some(v) = self.quiet_value(e, env) {
                    if let Some(t) = self.short_value(&v) {
                        if t != e.to_string() {
                            *changed = true;
                        }
                        return t;
                    }
                }
                plain(e)
            }
            K::Binary { op, left, right, .. } => {
                let l = self.put_values(left, env, changed, false);
                let r = self.put_values(right, env, changed, false);
                let t = format!("{l} {} {r}", op.text());
                if top {
                    t
                } else {
                    format!("({t})")
                }
            }
            K::Neg(x) => format!("-{}", self.put_values(x, env, changed, false)),
            K::Not(x) => format!("not {}", self.put_values(x, env, changed, false)),
            K::Bound { op, value, .. } => {
                format!("{} {}", op.text(), self.put_values(value, env, changed, false))
            }
            K::Section(x) => self.put_values(x, env, changed, top),
            K::Subject => String::new(),
            K::Is { value, pattern } => {
                let v = self.put_values(value, env, changed, false);
                let t = format!("{v} is {}", pattern_text(pattern));
                if top {
                    t
                } else {
                    format!("({t})")
                }
            }
            _ => plain(e),
        }
    }

    /// What `e` is, in pieces: as written, with the values of its names put in (when any
    /// has one), and what it works out to.
    pub(crate) fn explain_parts(&mut self, e: &ast::Expr, env: &Env) -> Option<(String, Option<String>, String)> {
        let v = self.quiet_value(e, env)?;
        let result = self.short_value(&v)?;
        let written = plain(e);
        let with = self.with_values(e, env).filter(|w| *w != result && *w != written);
        Some((written, with, result))
    }

    /// What `e` is, said with the values in it: "`lo <= hi` is `9 <= 2`, which is false", or
    /// "`lo <= hi` is false" when no name in it has a value to put in.
    pub(crate) fn explain(&mut self, e: &ast::Expr, env: &Env) -> Option<String> {
        let (written, with, result) = self.explain_parts(e, env)?;
        Some(match with {
            Some(w) => format!("`{written}` is `{w}`, which is {result}"),
            None if written == result => format!("`{written}`"),
            None => format!("`{written}` is {result}"),
        })
    }

    /// Why a condition `l: right` does not hold, said with its values: ": `used <= limit` is
    /// `12 <= 10`, which is false, but it needs to be in the set `true`". Empty when the
    /// values cannot be written.
    pub(crate) fn condition_why(&mut self, l: &ast::Expr, right: &ast::Expr, env: &Env) -> String {
        match self.explain(l, env) {
            Some(x) => format!(": {x}, but it needs to be in the set {}", quoted(right)),
            None => String::new(),
        }
    }

    /// Why two sides of `:` have nothing in common, with what each is: a value and a set it
    /// is not in ("`a + a` is `2000000000 + 2000000000`, which is 4000000000, and that is
    /// not in `Int32`"), or two sets; each set of the library the program names is said with
    /// its statement on a line of its own (a step of why).
    pub(crate) fn nothing_in_common(&mut self, left: &ast::Expr, right: &ast::Expr, a: &V, b: &V, env: &Env) -> String {
        let one = |ev: &mut Ev, v: &V| ev.short_value(v).is_some();
        // a value and the set it is not in: "`300` is not in `Int8`", "`a + a` is `2000000000
        // + 2000000000`, that is 4000000000, which is not in `Int32`"
        let value_not_in = |ev: &mut Ev, value: &ast::Expr, set: &ast::Expr| -> String {
            match ev.explain_parts(value, env) {
                Some((w, Some(with), r)) => format!("`{w}` is `{with}`, that is {r}, which is not in {}", quoted(set)),
                Some((w, None, r)) if w != r => format!("`{w}` is {r}, which is not in {}", quoted(set)),
                _ => format!("{} is not in {}", quoted(value), quoted(set)),
            }
        };
        let mut out = if one(self, b) && !one(self, a) {
            value_not_in(self, right, left)
        } else if one(self, a) && !one(self, b) {
            value_not_in(self, left, right)
        } else {
            format!("{} and {} have nothing in common", quoted(left), quoted(right))
        };
        for side in [left, right] {
            if let Some(g) = self.library_gloss(side) {
                out.push('\n');
                out.push_str(&g);
            }
        }
        out
    }

    /// Why the statements about one name (or field) leave it with nothing, each statement with
    /// what it works out to: one value and the statements it is not in ("`300` (line 2) is
    /// not in `Int8` (line 1)"), two values ("it is `3` (line 1) and also `4` (line 2)"), or
    /// sets with nothing in common. The steps of why follow on lines of their own, and a
    /// line `help: …` says what to write instead (`mod.rs`, `because_lines`).
    pub(crate) fn disagreeing_text(&mut self, parts: &[(std::rc::Rc<ast::Statement>, Option<V>)]) -> String {
        let at = |st: &ast::Statement| format!("{} (line {})", quoted(&st.right), st.span.start().line);
        let values: Vec<Option<String>> = parts
            .iter()
            .map(|(_, v)| v.as_ref().and_then(|v| self.short_value(v)))
            .collect();
        // the statements the message names, for what the library's sets among them are
        let mut named: Vec<usize> = (0..parts.len()).collect();
        let mut out = if values.iter().all(Option::is_some) && parts.len() >= 2 {
            let said: Vec<String> = parts.iter().map(|(st, _)| at(st)).collect();
            format!(
                "it is said to be {} and also {}, and nothing is both\nhelp: a name has one value: give the others names of their own",
                said[..said.len() - 1].join(", "),
                said[said.len() - 1]
            )
        } else if let Some(k) = values.iter().rposition(Option::is_some) {
            // the value, and the statements it is not in
            let v = parts[k].1.clone().unwrap();
            let mut not_in = Vec::new();
            let mut not_in_at = vec![k];
            for (j, (st, o)) in parts.iter().enumerate() {
                if j == k {
                    continue;
                }
                let Some(o) = o else { continue };
                let saved = self.lenient;
                self.lenient += 1;
                let m = self.meet(v.clone(), o.clone(), Span::call_site());
                self.lenient = saved;
                if matches!(m, Ok(x) if x.is_never()) {
                    not_in.push(at(st));
                    not_in_at.push(j);
                }
            }
            if not_in.is_empty() {
                let all: Vec<String> = parts.iter().map(|(st, _)| at(st)).collect();
                format!(
                    "its statements have nothing in common: {} and {}",
                    all[..all.len() - 1].join(", "),
                    all[all.len() - 1]
                )
            } else {
                named = not_in_at;
                format!("{} is not in {}", at(&parts[k].0), not_in.join(" or "))
            }
        } else {
            let all: Vec<String> = parts.iter().map(|(st, _)| at(st)).collect();
            format!(
                "its statements have nothing in common: {} and {}",
                all[..all.len() - 1].join(", "),
                all[all.len() - 1]
            )
        };
        let mut glosses: Vec<String> = Vec::new();
        for j in named {
            if let Some(g) = self.library_gloss(&parts[j].0.right) {
                if !glosses.contains(&g) {
                    glosses.push(g);
                }
            }
        }
        for g in glosses {
            out.push('\n');
            out.push_str(&g);
        }
        out
    }

    /// Why a name a pattern makes (`[limit, x]: [11, 2]`) has no value: the pattern does not
    /// fit what it takes apart, or gives the name a value its other statements leave out.
    pub(crate) fn pattern_why(
        &mut self,
        st: &ast::Statement,
        given: &V,
        fits: bool,
        sources: &[super::eval::Source],
        env: &Env,
    ) -> String {
        let line = st.span.start().line;
        let pat = match &st.left {
            ast::Left::Pattern(p) => format!("{p}"),
            other => format!("{other}"),
        };
        if !fits {
            let what = self.explain(&st.right, env).unwrap_or_else(|| quoted(&st.right));
            return format!("the pattern `{pat}` (line {line}) does not fit {what}");
        }
        let mut others = Vec::new();
        for o in sources {
            if let super::eval::Source::Stmt(o) = o {
                let v = self.quiet_value(&o.right, env);
                let one = v.as_ref().and_then(|v| self.short_value(v)).is_some();
                others.push(format!(
                    "{}{} (line {})",
                    if one { "" } else { "in " },
                    quoted(&o.right),
                    o.span.start().line
                ));
            }
        }
        match self.short_value(given) {
            Some(g) if !others.is_empty() => format!(
                "the pattern `{pat}` (line {line}) gives it `{g}`, which is not {}",
                others.join(" or ")
            ),
            _ => format!("the pattern `{pat}` (line {line}) gives it a value its other statements leave out"),
        }
    }

    /// `disagreeing_text` as the error about `who` (`` `k.w` ``), at `at`.
    pub(crate) fn disagreeing_statements(
        &mut self,
        who: &str,
        parts: &[(std::rc::Rc<ast::Statement>, Option<V>)],
        at: Span,
    ) -> super::Error {
        let why = self.disagreeing_text(parts);
        super::because_lines(super::Error::new("E-NEVER", at, format!("{who} has no value: {why}")))
    }

    /// What a set the library names is, for a name written in the program that means it
    /// (`Int8` is `Int: Within: { lo: -128, hi: 127 }`): its statement in the prelude. `None` for any
    /// other expression, or a name the program defines itself.
    pub(crate) fn library_gloss(&self, e: &ast::Expr) -> Option<String> {
        let ast::ExprKind::Name(n) = &e.kind else {
            return None;
        };
        let i = *self.by_name.get(n.name.as_str())?;
        let def = &self.defs[i];
        if !def.lib {
            return None;
        }
        let [super::eval::Source::Stmt(st)] = def.sources.as_slice() else {
            return None;
        };
        Some(format!("`{}` is {} (prelude)", n.name, quoted(&st.right)))
    }
}

/// An expression as written, without the outer parentheses the writer adds.
fn plain(e: &ast::Expr) -> String {
    let q = quoted(e);
    q.trim_start_matches('`').trim_end_matches('`').to_string()
}

/// A pattern as written, for `x is P`.
fn pattern_text(p: &ast::Pattern) -> String {
    format!("{}", p)
}

/// A set the compiler keeps as a description, written as the language writes it
/// (`Int: >= 0`, `Int`), for a message.
pub(crate) fn desc_text(d: &crate::value::Desc) -> String {
    use crate::value::{Desc, Value};
    match d {
        Desc::Range { lo, hi, whole } => {
            let mut parts = vec![if *whole { "Int".to_string() } else { "Rational".to_string() }];
            if let Some(l) = lo {
                parts.push(format!(">= {}", Value::Num(std::rc::Rc::new(l.clone()))));
            }
            if let Some(h) = hi {
                parts.push(format!("<= {}", Value::Num(std::rc::Rc::new(h.clone()))));
            }
            parts.join(": ")
        }
        other => other.to_string(),
    }
}
