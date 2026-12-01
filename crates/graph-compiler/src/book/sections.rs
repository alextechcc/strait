//! Tests with their subject left out (book: "Patterns"): `% 2 == 0`, `.len <= 80`,
//! `* 2 > 10`. Such a test is the set of values for which it is `true` with the value put
//! where its subject is.
//!
//! The compiler reasons about a stated list of shapes exactly (OPEN_QUESTIONS 51), and only
//! works the others out:
//!
//! - on exact numbers, `% m == r` with `m` and `r` known (a step of remainders), and the
//!   comparisons of the value with a known number, joined with `and` and `or`;
//! - on texts, `.len` compared with a known whole number (a length the texts' automata keep);
//! - anything else is worked out for a value that is known, at Rust's door for a value that
//!   arrives, and is "cannot tell" for the sets the compiler is asked about.
//!
//! The same recogniser reads a predicate over a named field (`valid_if: value % 1 == 0 and
//! value >= 0`): `recognise_num` takes what stands for the subject as a test of an
//! expression.

use super::eval::{Ev, R};
use super::numset::NumSet;
use super::val::*;
use crate::value::{Rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::HashMap;
use std::rc::Rc;

/// A test with its subject left out, as the evaluator keeps it.
pub struct SectV {
    /// The test, `Subject` at its left.
    pub body: AstRef<ast::Expr>,
    /// Where it is written: the names it reads.
    pub env: Env,
    /// The exact numbers it holds, when its shape is one the compiler reasons about.
    pub num: Option<NumSet>,
    /// The lengths of the texts it holds, when it is a bound on `.len`: at least, at most.
    pub text_len: Option<(u64, Option<u64>)>,
    /// As written.
    pub text: String,
}

/// The name a section's subject is kept under in its scope: not a name a program can write.
pub const SUBJECT: &str = "\u{0}subject";

/// The longest text length a bound is turned into an automaton for.
const MOST_LEN: u64 = 4096;

fn is_subject(e: &ast::Expr) -> bool {
    matches!(e.kind, ast::ExprKind::Subject)
}

/// How a test with its subject left out is written: its text with the subject left out.
pub fn section_text(e: &ast::Expr) -> String {
    use ast::ExprKind as K;
    match &e.kind {
        K::Subject => String::new(),
        K::Binary {
            op, left, right, ..
        } => {
            let o = match op {
                ast::BinOp::Add => "+",
                ast::BinOp::Sub => "-",
                ast::BinOp::Mul => "*",
                ast::BinOp::Div => "/",
                ast::BinOp::Rem => "%",
                ast::BinOp::Compare(c) => c.text(),
                ast::BinOp::And => "and",
                ast::BinOp::Or => "or",
                ast::BinOp::Both => "&",
                ast::BinOp::Either => "|",
                ast::BinOp::Otherwise => "??",
            };
            let l = section_text(left);
            if l.is_empty() {
                format!("{o} {}", section_text(right))
            } else {
                format!("{l} {o} {}", section_text(right))
            }
        }
        K::Field { base, name } => format!("{}.{}", section_text(base), name.name),
        _ => format!("{e}"),
    }
}

impl Ev {
    /// The set a test with its subject left out stands for.
    pub fn section_value(&mut self, body: &ast::Expr, env: &Env) -> R<V> {
        let num = self.recognise_num(body, &is_subject, env)?;
        let text_len = self.recognise_len(body, env)?;
        Ok(V::Sect(Rc::new(SectV {
            body: AstRef(body as *const ast::Expr),
            env: env.clone(),
            num,
            text_len,
            text: section_text(body),
        })))
    }

    /// A number known when compiling, when `e` works out to one.
    fn known_number(&mut self, e: &ast::Expr, env: &Env) -> R<Option<Rat>> {
        // what does not mention the subject is worked out where it is written
        let mut mentions = false;
        e.each(&mut |x| mentions |= is_subject(x));
        if mentions {
            return Ok(None);
        }
        self.lenient += 1;
        let v = self.eval(e, env);
        self.lenient -= 1;
        Ok(match v {
            Ok(V::Val(Value::Num(r))) => Some(num_rational::BigRational::clone(&r)),
            _ => None,
        })
    }

    /// The exact numbers a predicate over a subject holds, when its shape is in the list
    /// (module text): `subject op k`, `k op subject`, `subject % m == r`, and `and`/`or` of
    /// these. `None` when the predicate is not of these shapes.
    pub fn recognise_num(
        &mut self,
        e: &ast::Expr,
        subject: &dyn Fn(&ast::Expr) -> bool,
        env: &Env,
    ) -> R<Option<NumSet>> {
        use ast::ExprKind as K;
        let flip = |c: ast::Compare| match c {
            ast::Compare::Lt => ast::Compare::Gt,
            ast::Compare::Le => ast::Compare::Ge,
            ast::Compare::Gt => ast::Compare::Lt,
            ast::Compare::Ge => ast::Compare::Le,
            c => c,
        };
        Ok(match &e.kind {
            K::Binary {
                op: ast::BinOp::Compare(c),
                left,
                right,
                ..
            } => {
                if subject(left) {
                    self.known_number(right, env)?.map(|k| NumSet::compared(*c, k))
                } else if subject(right) {
                    self.known_number(left, env)?
                        .map(|k| NumSet::compared(flip(*c), k))
                } else if let (
                    ast::Compare::Eq,
                    K::Binary {
                        op: ast::BinOp::Rem,
                        left: x,
                        right: m,
                        ..
                    },
                ) = (c, &left.kind)
                {
                    if !subject(x) {
                        return Ok(None);
                    }
                    match (self.known_number(m, env)?, self.known_number(right, env)?) {
                        (Some(m), Some(r)) => Some(NumSet::remainder(&m, &r)),
                        _ => None,
                    }
                } else {
                    None
                }
            }
            K::Binary {
                op: op @ (ast::BinOp::And | ast::BinOp::Or),
                left,
                right,
                ..
            } => {
                let (Some(a), Some(b)) = (
                    self.recognise_num(left, subject, env)?,
                    self.recognise_num(right, subject, env)?,
                ) else {
                    return Ok(None);
                };
                if *op == ast::BinOp::And {
                    a.meet(&b)
                } else {
                    a.join(&b)
                }
            }
            _ => None,
        })
    }

    /// The lengths a bound on `.len` holds texts to, when the test is one.
    fn recognise_len(&mut self, e: &ast::Expr, env: &Env) -> R<Option<(u64, Option<u64>)>> {
        use ast::ExprKind as K;
        let K::Binary {
            op: ast::BinOp::Compare(c),
            left,
            right,
            ..
        } = &e.kind
        else {
            return Ok(None);
        };
        let K::Field { base, name } = &left.kind else {
            return Ok(None);
        };
        if !is_subject(base) || name.name != "len" {
            return Ok(None);
        }
        let Some(k) = self.known_number(right, env)? else {
            return Ok(None);
        };
        // the whole numbers from 0 the bound leaves
        let lens = NumSet::range(Some(Rat::from_integer(0.into())), None, true)
            .meet(&NumSet::compared(*c, k));
        let Some(lens) = lens else { return Ok(None) };
        if lens.ivs.len() != 1 {
            return Ok(None);
        }
        let (lo, hi, _) = lens.hull();
        let to_u = |r: Rat| r.to_integer().try_into().ok();
        let lo: u64 = match lo.map(to_u) {
            Some(Some(x)) => x,
            _ => return Ok(None),
        };
        let hi: Option<u64> = match hi {
            None => None,
            Some(h) => match to_u(h) {
                Some(x) => Some(x),
                None => return Ok(None),
            },
        };
        if lo > MOST_LEN || hi.is_some_and(|h| h > MOST_LEN) {
            return Ok(None);
        }
        Ok(Some((lo, hi)))
    }

    /// The texts of the lengths a `.len` bound keeps, as a regex set.
    pub fn len_regex(&mut self, lens: (u64, Option<u64>), span: Span) -> R<V> {
        let src = match lens.1 {
            Some(h) => format!("(?s:.){{{},{h}}}", lens.0),
            None => format!("(?s:.){{{},}}", lens.0),
        };
        self.regex_value(&src, span)
    }

    /// The test worked out with `v` as its subject: a Bool, known or not.
    pub fn section_test(&mut self, s: &SectV, v: &V) -> R<V> {
        let mut m = HashMap::new();
        m.insert(SUBJECT.to_string(), v.clone());
        let env = push(&s.env, Frame::Local(m));
        let body = s.body.get();
        self.lenient += 1;
        let r = self.eval(body, &env);
        self.lenient -= 1;
        r
    }

    /// Whether `v` is in the set of a test with its subject left out.
    pub fn fits_section(&mut self, v: &V, s: &Rc<SectV>, span: Span) -> R<Fit> {
        let _ = span;
        // a known number, against the exact numbers the test holds
        if let (V::Val(Value::Num(r)), Some(ns)) = (v, &s.num) {
            return Ok(if ns.contains(r) { Fit::Yes } else { Fit::No });
        }
        let r = match self.section_test(s, v) {
            Ok(r) => r,
            // a value the test cannot be asked of (a text has no `%`) is not in its set
            Err(e) if matches!(e.code, "E-NO-FIELD" | "E-NEVER" | "E-NOT-TEXT") => {
                return Ok(Fit::No)
            }
            Err(e) => return Err(e),
        };
        Ok(match r.bool_val() {
            Some(true) => Fit::Yes,
            Some(false) => Fit::No,
            None => match &r {
                V::Never => Fit::No,
                V::Res(t, _) => {
                    let t = *t;
                    match self.cx.term_const_bool(t) {
                        Some(true) => Fit::Yes,
                        Some(false) => Fit::No,
                        None => Fit::Test(t),
                    }
                }
                _ => Fit::Partly,
            },
        })
    }
}
