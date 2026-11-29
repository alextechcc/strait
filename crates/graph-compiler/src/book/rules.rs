//! Rules: a `for` in braces over a set of names that cannot be listed (book section 7,
//! "Rules").
//!
//! `{ k: T for k in S }` with `S` a set of texts that cannot be listed (`Str`, a regex
//! `r"…"`, either narrowed: `Str: != "x"`) writes no field. It says what any field with such a name is: wherever a struct
//! that holds the rule has a field whose name is in `S`, that field is also a `T` (worked out
//! with `k` the field's name). So
//!
//! - `:` narrows the fields that are there (`Deep: { a: 6, b: { c: 7 } }`), and an empty
//!   one is reported with the rule that emptied it;
//! - `is` and `match` test the fields that are there (`sets.rs`, `fits_rules`);
//! - a name nobody gave, read under a rule, is what the rule says such a field is: not known
//!   yet; a rule that says `never` says there is no such field (the prelude's `Closed`).
//!
//! The rule is kept as a piece of the struct (`Piece::Rule`): nothing is walked.

use super::eval::{err, Ev, R};
use super::val::*;
use crate::value::Value;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

impl Ev {
    /// `{ e for p in s, … }` where `s` is a set of names that cannot be listed: the rule it
    /// says, as a struct with no field written. `None` when `s` is something a `for` walks.
    pub(crate) fn struct_rule(&mut self, f: &ast::For, env: &Env, span: Span) -> R<Option<V>> {
        let ast::Clause { list, pattern, .. } = &f.clauses[0];
        let src = self.eval(list, env)?;
        let src = match src {
            V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
            other => other,
        };
        if !names_that_cannot_be_listed(&src) {
            return Ok(None);
        }
        let say = "a `for` in braces over a set that cannot be listed writes no field: it says \
                   what any field with such a name is, written `{ k: T for k in S }`";
        if f.clauses.len() > 1 {
            return err("E-RULE", span, format!("{say}, with one `in` part"));
        }
        let ast::PatternKind::Name(k) = &pattern.kind else {
            return err("E-RULE", pattern.span, format!("{say}: `k` is a name"));
        };
        let ast::ExprKind::List { items, rest: None } = &f.body.kind else {
            return err("E-RULE", f.body.span, format!("{say}: the field `k: T`"));
        };
        let first_is_k = items.len() == 2
            && matches!(&items[0].kind, ast::ExprKind::Name(n) if n.name == k.name);
        if !first_is_k {
            return err(
                "E-RULE",
                f.body.span,
                format!("{say}: the field's name is the name walked, `{}: T`", k.name),
            );
        }
        // the definition the rule is written in, for errors: the statement whose right
        // side holds it
        let inside = |outer: Span| {
            let (a, b) = (outer.start(), outer.end());
            let (x, y) = (span.start(), span.end());
            (a.line, a.column) <= (x.line, x.column) && (y.line, y.column) <= (b.line, b.column)
        };
        let owner = self
            .defs
            .iter()
            .find(|d| {
                d.sources.iter().any(|s| match s {
                    super::eval::Source::Stmt(st) => inside(st.right.span),
                    _ => false,
                })
            })
            .map(|d| d.name.clone());
        let rule = Rc::new(RuleV {
            names: src,
            name: k.name.clone(),
            value: AstRef(&items[1] as *const ast::Expr),
            env: env.clone(),
            span,
            owner,
            whole: None,
        });
        Ok(Some(V::Struct(StructV::new(
            vec![Piece::Rule(rule)],
            None,
            &self.made,
        ))))
    }

    /// What the rule says a field named `f` is, when `f` is one of its names.
    /// `this` is the struct the field is read from: the value the definition's name means
    /// (`RuleV::whole`).
    pub(crate) fn rule_value(
        &mut self,
        r: &Rc<RuleV>,
        f: &str,
        this: Option<&Rc<StructV>>,
        span: Span,
    ) -> R<Option<V>> {
        let name = super::forc::field_name_value(f);
        // a field name is a text; one written as a number is a position
        let as_text = V::Val(Value::Str(Rc::from(f)));
        let fit = match self.fits(&as_text, &r.names, span)? {
            Fit::Yes => Fit::Yes,
            // a position is a number, which a set of texts says nothing of
            _ if !matches!(name, V::Val(Value::Str(_))) => Fit::No,
            _ => self.fits(&name, &r.names, span)?,
        };
        if fit != Fit::Yes {
            return Ok(None);
        }
        let mut m = std::collections::HashMap::new();
        m.insert(r.name.clone(), as_text);
        let env = match (&r.whole, this) {
            (Some(group), Some(this)) => push(
                &r.env,
                Frame::Struct {
                    group: group.clone(),
                    this: this.clone(),
                },
            ),
            _ => r.env.clone(),
        };
        let env2 = push(&env, Frame::Local(m));
        let v = self.eval(r.value.get(), &env2)?;
        Ok(Some(v))
    }

    /// What the rules of a struct say a field named `f` is, when one of them is about it; a
    /// value not known yet in that set.
    pub(crate) fn rules_for(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<Option<V>> {
        let mut acc: Option<V> = None;
        for p in sv.pieces.clone() {
            if let Piece::Rule(r) = p {
                if let Some(t) = self.rule_value(&r, f, Some(sv), span)? {
                    acc = Some(match acc {
                        None => t,
                        Some(a) => self.meet(a, t, span)?,
                    });
                }
            }
        }
        Ok(acc)
    }

    /// Notes that the rule `r` left the field `f` of `sv` empty, where it had `before`: the
    /// error that names the field names the rule. `none` when what the rule says of `f` is
    /// `never`: that there is no member of that name.
    pub(crate) fn note_rule_refusal(&mut self, sv: &Rc<StructV>, f: &str, before: &V, r: &Rc<RuleV>, none: bool) {
        let _ = sv;
        let key = (Rc::as_ptr(r) as usize, f.to_string());
        if self.rule_refusals.contains_key(&key) {
            return;
        }
        let was = match before {
            V::Any => None,
            _ => {
                let saved = self.lenient;
                self.lenient += 1;
                let t = self.show_value(before, Span::call_site()).ok();
                self.lenient = saved;
                t.filter(|t| t.len() <= 60)
            }
        };
        let in_prelude = super::eval::in_library(&r.env);
        let (rule, which) = match &r.owner {
            Some(n) if in_prelude => (format!("`{n}`"), format!("`{n}` (prelude)")),
            Some(n) => (format!("`{n}`"), format!("`{n}` (line {})", r.span.start().line)),
            None => (
                format!("the rule on line {}", r.span.start().line),
                format!("the rule on line {}", r.span.start().line),
            ),
        };
        let names = match &r.names {
            V::Ty(d) if matches!(**d, crate::value::Desc::Str) => "every member".to_string(),
            V::Regex(x) if x.src == f => format!("every member named `{f}`"),
            V::Regex(x) => format!("every member whose name is in `r\"{}\"`", x.src),
            other => {
                let t = self.set_text(&other.clone(), 0);
                format!("every member whose name is in `{t}`")
            }
        };
        let what = super::eval::quoted(r.value.get());
        self.rule_refusals.insert(
            key,
            RuleRefusal {
                rule,
                says: match none {
                    true => format!("{which} says there is no member named `{f}`"),
                    false => format!("{which} says {names} is in the set {what}"),
                },
                what,
                was,
                none,
            },
        );
    }
}

/// What a rule that left a field empty is said with (`note_rule_refusal`): the rule, by
/// name (`` `Deep` ``) where it has one; what it says; the set it needs the field in; and
/// the value the field had without it, when that is one value.
#[derive(Clone)]
pub(crate) struct RuleRefusal {
    pub rule: String,
    pub says: String,
    pub what: String,
    pub was: Option<String>,
    /// What the rule says of the field is `never`: no member has that name.
    pub none: bool,
}

/// The rule of a struct that is a rule and nothing else (no field written), when it is one.
pub(crate) fn rule_only(sv: &StructV) -> Option<Rc<RuleV>> {
    match sv.pieces.as_slice() {
        [Piece::Rule(r)] => Some(r.clone()),
        _ => None,
    }
}

impl Ev {
    /// The names and the values of the map a struct that is only a rule is, when its names
    /// arrive: the rule's names, and what it says of any of them (worked out with `k` any of
    /// its names). `None` when what it says mentions a struct (a rule that mentions itself).
    pub(crate) fn rule_map_sets(&mut self, sv: &Rc<StructV>) -> R<Option<(V, V)>> {
        let Some(r) = rule_only(sv) else { return Ok(None) };
        let mut m = std::collections::HashMap::new();
        m.insert(r.name.clone(), r.names.clone());
        let env2 = push(&r.env, Frame::Local(m));
        let v = self.eval(r.value.get(), &env2)?;
        let v = match v {
            V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
            other => other,
        };
        fn plain(v: &V) -> bool {
            match v {
                V::Struct(_) | V::Lazy(_) | V::Map(_) => false,
                V::Union(xs) | V::Inter(xs) => xs.iter().all(plain),
                _ => true,
            }
        }
        if !plain(&v) {
            return Ok(None);
        }
        Ok(Some((r.names.clone(), v)))
    }
}

/// Whether `v` is a set of names a rule is about: texts, not a list of them and not one that
/// can be listed (`Str`, a regex, `Str: r"…"`), narrowed by anything that leaves texts
/// with no end (`Str: != "x": != "y"`, every text but these; `Str: .len > 3`).
fn names_that_cannot_be_listed(v: &V) -> bool {
    fn texts(v: &V) -> bool {
        match v {
            V::Ty(d) => matches!(**d, crate::value::Desc::Str),
            V::Regex(_) => true,
            V::Inter(xs) => xs.iter().any(texts),
            _ => false,
        }
    }
    // what may narrow a set of texts that cannot be listed and leave one: a comparison with
    // a text other than `==` (which leaves one text), or a test with its subject left out
    fn narrows(v: &V) -> bool {
        match v {
            V::Cmp(op, x) => {
                !matches!(op, ast::Compare::Eq) && matches!(&**x, V::Val(Value::Str(_)))
            }
            V::Sect(_) => true,
            V::Inter(xs) => xs.iter().all(|x| texts(x) || narrows(x)),
            _ => false,
        }
    }
    match v {
        V::Inter(xs) => texts(v) && xs.iter().all(|x| texts(x) || narrows(x)),
        _ => texts(v),
    }
}
