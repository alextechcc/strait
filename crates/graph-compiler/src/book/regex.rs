//! Regexes as sets of texts (book section 2: `r"[a-z]+"` is the texts the regex matches, the
//! whole text, in Rust's regex syntax) and `x is P` (section 5).
//!
//! A known text is tested when compiling. A text that arrives while the program runs gets a
//! run-time test (`Op::Text(TextOp::Matches)`, the runtime's `text::matches`).
//!
//! What the compiler sees about two sets of texts is decided exactly, with automata: each set
//! of texts (a regex, a text written out, `Str`, and unions of them) is a DFA over the bytes of
//! UTF-8 (`regex-automata`), and "nothing is in both" and "every member of one is in the
//! other" are questions about the reachable pairs of states of two DFAs. `Str` is the regex
//! `(?s).*`, which is every valid UTF-8 text and nothing else, so texts that are not UTF-8
//! never count.

use super::eval::{err, Ev, R};
use super::val::*;
use crate::cx::{Op, Term};
use crate::value::{Desc, TextOp, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use regex_automata::dfa::{dense, Automaton};
use regex_automata::util::primitives::StateID;
use regex_automata::util::start;
use regex_automata::Anchored;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A regex as a set of texts.
pub struct RegexV {
    /// As written between the quotes.
    pub src: String,
    /// Matching the whole text: compiled where a text is first asked about with it (a
    /// pattern the compiler writes, such as the texts that begin with a text, is mostly asked
    /// about by its automaton, or not at all).
    re: std::cell::OnceCell<regex::Regex>,
    /// `src` as a part of a longer pattern (`text_pattern`), written once.
    wrapped: std::cell::OnceCell<Rc<str>>,
    /// The text every member begins with, when the regex is every text that begins with it
    /// (`f"{p}{Str}"`, `template_set`): a known text is in it when it begins with that text.
    pub begins: std::cell::OnceCell<Rc<str>>,
    /// Whether a program or the library wrote it as a regex (`r"[a-z]+"`), not only the
    /// compiler (a template's texts): the hover card writes the one as written, the other as
    /// the texts it is (`textsets::readable`).
    pub written: std::cell::Cell<bool>,
}

impl RegexV {
    /// The regex matching the whole text.
    pub fn re(&self) -> &regex::Regex {
        self.re.get_or_init(|| regex::Regex::new(&format!("^(?:{})$", self.src)).expect("a regex checked or written by the compiler"))
    }
}

/// The most pairs of states looked at before the compiler gives up deciding.
const MAX_PAIRS: usize = 200_000;

/// A set of texts as a regex, when it is one the compiler can write so.
/// (Written once for a regex and for a union, which are asked about again and again: a kind
/// of token is checked against each text the lexer reads.)
pub(crate) fn text_pattern(v: &V) -> Option<Rc<str>> {
    thread_local! {
        /// The patterns of unions, by where the union is kept (each held, so that its place
        /// stays its own while it is here).
        static UNIONS: std::cell::RefCell<FastMap<usize, (V, Option<Rc<str>>)>> = std::cell::RefCell::new(FastMap::default());
    }
    match v {
        V::Regex(r) => Some(r.wrapped.get_or_init(|| Rc::from(format!("(?:{})", r.src))).clone()),
        // (a known text, escaped once: each kind of token is asked about each symbol)
        V::Val(Value::Str(s)) => {
            thread_local! {
                static ESCAPED: std::cell::RefCell<FastMap<Rc<str>, Rc<str>>> = std::cell::RefCell::new(FastMap::default());
            }
            ESCAPED.with(|m| {
                if let Some(p) = m.borrow().get(&**s) {
                    return Some(p.clone());
                }
                let p: Rc<str> = Rc::from(regex::escape(s));
                let mut m = m.borrow_mut();
                if m.len() > 1 << 16 {
                    m.clear();
                }
                m.insert(s.clone(), p.clone());
                Some(p)
            })
        }
        V::Ty(d) if matches!(**d, Desc::Str) => Some(Rc::from("(?s:.*)")),
        V::Res(_, s) => text_pattern(s),
        V::Listed(l) if !matches!(l.list, V::Res(..)) => text_pattern(&l.members),
        V::Union(xs) => {
            let at = Rc::as_ptr(xs) as *const u8 as usize;
            if let Some(p) = UNIONS.with(|m| m.borrow().get(&at).map(|(_, p)| p.clone())) {
                return p;
            }
            let parts: Option<Vec<Rc<str>>> = xs.iter().map(text_pattern).collect();
            let p: Option<Rc<str>> = parts.map(|ps| Rc::from(format!("(?:{})", ps.join("|"))));
            UNIONS.with(|m| {
                let mut m = m.borrow_mut();
                if m.len() > 4096 {
                    m.clear();
                }
                m.insert(at, (v.clone(), p.clone()));
            });
            p
        }
        _ => None,
    }
}

/// The texts beginning with a text (`RegexV::begins`) and one known text: whether nothing is
/// in both, and whether the first set is in the second, answered by the text's beginning.
fn begun_and_text(a: &V, b: &V) -> Option<(Rc<str>, Rc<str>)> {
    match (a, b) {
        (V::Regex(r), V::Val(Value::Str(s))) => Some((r.begins.get()?.clone(), s.clone())),
        _ => None,
    }
}

fn has_regex(v: &V) -> bool {
    match v {
        V::Regex(_) => true,
        V::Res(_, s) => has_regex(s),
        V::Union(xs) | V::Inter(xs) => xs.iter().any(has_regex),
        _ => false,
    }
}

thread_local! {
    /// The automata already built, by pattern: one is built once per pattern, not once per
    /// question asked about it.
    static DFAS: std::cell::RefCell<FastMap<String, Option<Rc<dense::DFA<Vec<u32>>>>>> =
        std::cell::RefCell::new(FastMap::default());
}

/// What `exists` is asked of two patterns: a text in both, or in the first and not the second.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Question {
    Both,
    OnlyFirst,
}

type Asked = (Rc<str>, Rc<str>, Question);

thread_local! {
    /// What `exists` answered, by the patterns and the question: the same patterns are asked
    /// about again and again (each time a value is checked against a set of texts).
    static ANSWERS: std::cell::RefCell<FastMap<Asked, Option<bool>>> = std::cell::RefCell::new(FastMap::default());
}

/// `answer` of `asked`, worked out once (`ANSWERS`).
fn answered(asked: Asked, answer: impl FnOnce(&Asked) -> Option<bool>) -> Option<bool> {
    if let Some(a) = ANSWERS.with(|m| m.borrow().get(&asked).copied()) {
        return a;
    }
    let a = answer(&asked);
    ANSWERS.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 1 << 16 {
            m.clear();
        }
        m.insert(asked, a);
    });
    a
}

/// The automaton of a regex as written between its quotes, matching the whole text (built
/// once per regex): what `texts.rs` steps a char at a time.
pub(crate) fn whole_dfa(src: &str) -> Option<Rc<dense::DFA<Vec<u32>>>> {
    dfa(src)
}

/// An anchored DFA matching the whole text (built once per pattern).
fn dfa(pat: &str) -> Option<Rc<dense::DFA<Vec<u32>>>> {
    if let Some(d) = DFAS.with(|m| m.borrow().get(pat).cloned()) {
        return d;
    }
    let d = build_dfa(pat).map(Rc::new);
    DFAS.with(|m| m.borrow_mut().insert(pat.to_string(), d.clone()));
    d
}

fn build_dfa(pat: &str) -> Option<dense::DFA<Vec<u32>>> {
    dense::Builder::new()
        .configure(
            dense::Config::new()
                .start_kind(regex_automata::dfa::StartKind::Anchored)
                .dfa_size_limit(Some(64 << 20))
                .determinize_size_limit(Some(64 << 20)),
        )
        .build(&format!("^(?:{pat})$"))
        .ok()
}

thread_local! {
    /// The regexes that are the texts beginning with a text written (`f"{p}{Str}"`, made by
    /// `template_set`), each as `text_pattern` writes it, with that text.
    static BEGUN: std::cell::RefCell<FastMap<String, Rc<str>>> = std::cell::RefCell::new(FastMap::default());
}

/// Notes that the regex `src` is the texts that begin with `prefix`.
pub(crate) fn note_begun(src: &str, prefix: &str) {
    BEGUN.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 1 << 16 {
            m.clear();
        }
        m.insert(format!("(?:{src})"), Rc::from(prefix));
    });
}

/// The text the texts of the pattern `p` begin with, when `p` is every text that begins with
/// one (`note_begun`).
fn begun(p: &str) -> Option<Rc<str>> {
    BEGUN.with(|m| m.borrow().get(p).cloned())
}

thread_local! {
    /// Of each state of an automaton (by the automaton's place and the state): whether some
    /// text from it is accepted, and whether every one is.
    static REACH: std::cell::RefCell<FastMap<(usize, StateID), (bool, bool)>> = std::cell::RefCell::new(FastMap::default());
}

/// Whether some text, and whether every text, is accepted from the state `s` of `d`: the
/// states reachable from it, looked through once.
fn reach(d: &Rc<dense::DFA<Vec<u32>>>, s: StateID) -> Option<(bool, bool)> {
    let key = (Rc::as_ptr(d) as usize, s);
    if let Some(r) = REACH.with(|m| m.borrow().get(&key).copied()) {
        return Some(r);
    }
    let acc = |x: StateID| d.is_match_state(d.next_eoi_state(x));
    let (mut some, mut every) = (false, true);
    let mut seen: FastSet<StateID> = FastSet::default();
    seen.insert(s);
    let mut todo = vec![s];
    let bytes = joint_classes(d, d);
    while let Some(x) = todo.pop() {
        if acc(x) {
            some = true;
        } else {
            every = false;
        }
        if some && !every {
            break;
        }
        if d.is_dead_state(x) {
            continue;
        }
        for &byte in &bytes {
            let y = d.next_state(x, byte);
            if seen.insert(y) {
                if seen.len() > MAX_PAIRS {
                    return None;
                }
                todo.push(y);
            }
        }
    }
    REACH.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 1 << 16 {
            m.clear();
        }
        m.insert(key, (some, every));
    });
    Some((some, every))
}

/// `exists` when `a` is the texts that begin with `prefix`: the automaton of `b` stepped over
/// `prefix`, and what is accepted from where it stops. A text of `a` is `prefix` and then any
/// text, so (in `a`, in `b`) is (true, whether `b` accepts it).
fn exists_begun(prefix: &str, b: &str, want: impl Fn(bool, bool) -> bool) -> Option<bool> {
    let db = dfa(b)?;
    let cfg = start::Config::new().anchored(Anchored::Yes);
    let mut s = db.start_state(&cfg).ok()?;
    for byte in prefix.bytes() {
        if db.is_dead_state(s) {
            break;
        }
        s = db.next_state(s, byte);
    }
    let (some, every) = reach(&db, s)?;
    Some((some && want(true, true)) || (!every && want(true, false)))
}

/// Whether some text is accepted as `want` asks of (in `a`, in `b`). `None` when the
/// automata are too large to look through.
fn exists(a: &str, b: &str, want: impl Fn(bool, bool) -> bool) -> Option<bool> {
    // the texts that begin with a text: one automaton, stepped (exactly the same answer)
    if let Some(p) = begun(a) {
        if begun(b).is_none() {
            return exists_begun(&p, b, want);
        }
    } else if let Some(q) = begun(b) {
        return exists_begun(&q, a, |x, y| want(y, x));
    }
    let (da, db) = (dfa(a)?, dfa(b)?);
    let cfg = start::Config::new().anchored(Anchored::Yes);
    let (sa, sb) = (da.start_state(&cfg).ok()?, db.start_state(&cfg).ok()?);
    let acc = |d: &dense::DFA<Vec<u32>>, s: StateID| d.is_match_state(d.next_eoi_state(s));
    let mut seen: FastSet<(StateID, StateID)> = FastSet::default();
    let mut todo = vec![(sa, sb)];
    seen.insert((sa, sb));
    let bytes = joint_classes(&da, &db);
    while let Some((x, y)) = todo.pop() {
        if want(acc(&da, x), acc(&db, y)) {
            return Some(true);
        }
        // a dead state accepts nothing from here on: stop when `want` then cannot hold
        let (dx, dy) = (da.is_dead_state(x), db.is_dead_state(y));
        if (dx && !want(false, true) && !want(false, false))
            || (dy && !want(true, false) && !want(false, false))
        {
            continue;
        }
        for &byte in &bytes {
            let p = (da.next_state(x, byte), db.next_state(y, byte));
            if seen.insert(p) {
                if seen.len() > MAX_PAIRS {
                    return None;
                }
                todo.push(p);
            }
        }
    }
    Some(false)
}

/// One byte of each class the two automata both tell apart (`ByteClasses`): two bytes of
/// the same class in each go to the same states, so stepping one of them is stepping both.
fn joint_classes(a: &dense::DFA<Vec<u32>>, b: &dense::DFA<Vec<u32>>) -> Vec<u8> {
    let (ca, cb) = (a.byte_classes(), b.byte_classes());
    let mut seen: FastSet<(u8, u8)> = FastSet::default();
    (0..=255u8).filter(|&x| seen.insert((ca.get(x), cb.get(x)))).collect()
}

/// Whether some text is in both patterns (`None`: the automata are too large to look through).
pub(crate) fn patterns_meet(a: &str, b: &str) -> Option<bool> {
    answered((Rc::from(a), Rc::from(b), Question::Both), |(p, q, _)| exists(p, q, |x, y| x && y))
}

/// The shortest text accepted by `a` and not by `b`, when there is one and the automata are
/// small enough to look through (found breadth first, so the text is a shortest one).
fn witness(a: &str, b: &str) -> Option<String> {
    let (da, db) = (dfa(a)?, dfa(b)?);
    let cfg = start::Config::new().anchored(Anchored::Yes);
    let (sa, sb) = (da.start_state(&cfg).ok()?, db.start_state(&cfg).ok()?);
    let acc = |d: &dense::DFA<Vec<u32>>, s: StateID| d.is_match_state(d.next_eoi_state(s));
    let mut from: HashMap<(StateID, StateID), ((StateID, StateID), u8)> = HashMap::new();
    let mut todo = std::collections::VecDeque::from([(sa, sb)]);
    let mut seen: HashSet<(StateID, StateID)> = HashSet::from([(sa, sb)]);
    while let Some((x, y)) = todo.pop_front() {
        if acc(&da, x) && !acc(&db, y) {
            let mut bytes = Vec::new();
            let mut at = (x, y);
            while let Some((prev, byte)) = from.get(&at) {
                bytes.push(*byte);
                at = *prev;
            }
            bytes.reverse();
            return String::from_utf8(bytes).ok();
        }
        if da.is_dead_state(x) {
            continue;
        }
        for byte in 0..=255u8 {
            let p = (da.next_state(x, byte), db.next_state(y, byte));
            if seen.insert(p) {
                if seen.len() > MAX_PAIRS {
                    return None;
                }
                from.insert(p, ((x, y), byte));
                todo.push_back(p);
            }
        }
    }
    None
}

impl Ev {
    /// `r"…"`: the regex, checked when compiling.
    pub fn regex_value(&mut self, src: &str, span: Span) -> R<V> {
        if let Some(v) = self.regex_cache.get(src) {
            return Ok(v.clone());
        }
        // (a pattern the compiler wrote, of texts written escaped: read as it is)
        if self.writing_pattern {
            let v = V::Regex(Rc::new(RegexV { src: src.to_string(), re: std::cell::OnceCell::new(), wrapped: std::cell::OnceCell::new(), begins: std::cell::OnceCell::new(), written: std::cell::Cell::new(false) }));
            self.regex_cache.insert(src.to_string(), v.clone());
            return Ok(v);
        }
        let re = match regex::Regex::new(&format!("^(?:{src})$")) {
            Ok(r) => r,
            Err(e) => {
                // the regex crate's own last line says what is wrong; its picture of the
                // pattern is of the pattern as anchored here, not as written
                let text = e.to_string();
                let why = text
                    .lines()
                    .rev()
                    .find_map(|l| l.strip_prefix("error: "))
                    .unwrap_or(text.as_str())
                    .to_string();
                return err("E-REGEX", span, format!("this regex does not read: {why}"));
            }
        };
        let v = V::Regex(Rc::new(RegexV {
            src: src.to_string(),
            re: std::cell::OnceCell::from(re),
            wrapped: std::cell::OnceCell::new(),
            begins: std::cell::OnceCell::new(),
            written: std::cell::Cell::new(false),
        }));
        self.regex_cache.insert(src.to_string(), v.clone());
        Ok(v)
    }

    /// Whether `v` is in the regex `r` (a bound on texts, section 2): asked only of
    /// something known to be a text.
    pub fn fits_regex(&mut self, v: &V, r: &Rc<RegexV>, span: Span) -> R<Fit> {
        match v {
            V::Val(Value::Str(s)) => {
                // a part of a longer text, asked about as it grows: the automaton stepped on
                // from where the shorter part left it (`texts.rs`)
                let stepped = if self.texts_as_written { None } else { super::texts::fits_text_stepped(&r.src, s) };
                let yes = match stepped {
                    Some(b) => b,
                    None => r.re().is_match(s),
                };
                Ok(if yes { Fit::Yes } else { Fit::No })
            }
            // a value known to be something else: a regex asks only about something known to
            // be a text (section 2), as a bound asks only about something with a `cmp`
            V::Val(_) | V::Struct(_) | V::List(_) | V::Gen(..) => err(
                "E-NOT-TEXT",
                span,
                "a regex asks only about something known to be a text: narrow this with a `match` first",
            ),
            V::Res(t, s) => {
                if text_pattern(s).is_none() && !self.includes(s, &V::Ty(Rc::new(Desc::Str)))? {
                    return err(
                        "E-NOT-TEXT",
                        span,
                        "a regex asks only about something known to be a text: narrow this with a `match` first",
                    );
                }
                let whole = V::Regex(r.clone());
                if self.includes(s, &whole)? {
                    return Ok(Fit::Yes);
                }
                if self.disjoint(s, &whole)? {
                    return Ok(Fit::No);
                }
                let pat = self.cx.const_term(Value::Str(Rc::from(r.src.as_str())));
                let b = self.cx.d_bool.clone();
                let c = self
                    .cx
                    .term(Term::Prim(Op::Text(TextOp::Matches), vec![*t, pat]), b);
                Ok(match self.cx.term_const_bool(c) {
                    Some(true) => Fit::Yes,
                    Some(false) => Fit::No,
                    None => Fit::Test(c),
                })
            }
            // a set of texts held as a set (a text with holes each a set, `f"{p}{Str}"`): in
            // the regex wholly, not at all, or in part, decided with automata
            V::Regex(_) | V::Ty(_) if text_pattern(v).is_some() => {
                let whole = V::Regex(r.clone());
                if self.includes(v, &whole)? {
                    return Ok(Fit::Yes);
                }
                if self.disjoint(v, &whole)? {
                    return Ok(Fit::No);
                }
                Ok(Fit::Partly)
            }
            _ => Ok(Fit::Partly),
        }
    }

    /// For two sets of texts at least one of which has a regex in it: whether the compiler
    /// sees that nothing is in both, decided with automata. `None` when these are not sets
    /// of texts it can write as regexes.
    pub fn regex_disjoint(&mut self, a: &V, b: &V) -> Option<bool> {
        if !has_regex(a) && !has_regex(b) {
            return None;
        }
        // (a known text and the texts that begin with a text: by its beginning)
        if let Some((p, s)) = begun_and_text(a, b).or_else(|| begun_and_text(b, a)) {
            return Some(!s.starts_with(&*p));
        }
        let (p, q) = (text_pattern(a)?, text_pattern(b)?);
        answered((p, q, Question::Both), |(p, q, _)| exists(p, q, |x, y| x && y)).map(|some| !some)
    }

    /// Whether every member of `s` is in `c`, for sets of texts with a regex in them.
    pub fn regex_includes(&mut self, s: &V, c: &V) -> Option<bool> {
        if !has_regex(s) && !has_regex(c) {
            return None;
        }
        // (the texts that begin with a text are more than one known text; one known text is
        // among them when it begins with it)
        if begun_and_text(s, c).is_some() {
            return Some(false);
        }
        if let Some((p, t)) = begun_and_text(c, s) {
            return Some(t.starts_with(&*p));
        }
        let (p, q) = (text_pattern(s)?, text_pattern(c)?);
        answered((p, q, Question::OnlyFirst), |(p, q, _)| exists(p, q, |x, y| x && !y)).map(|some| !some)
    }

    /// Whether the arms of a `match` cover every text the value could be, when the value is
    /// a text and the arms are sets of texts (section 5: "The arms must cover everything the
    /// value is known to be"): their union must match every member of the value's set.
    pub fn text_arms_cover(&mut self, sv: &V, arms: &[&ast::Arm], env: &Env) -> R<bool> {
        let subject = match sv {
            V::Res(_, s) => (**s).clone(),
            _ => return Ok(false),
        };
        let mut sets = Vec::new();
        for a in arms {
            let s = match &a.pattern.kind {
                ast::PatternKind::Test(e) => self.eval(e, env)?,
                ast::PatternKind::Name(n) if self.pattern_reads(&n.name, env)? => {
                    self.lookup(n, env)?
                }
                _ => return Ok(false),
            };
            sets.push(s);
        }
        let union = V::Union(Rc::new(sets));
        if !has_regex(&union) {
            return Ok(false);
        }
        Ok(self.regex_includes(&subject, &union) == Some(true))
    }

    /// A text the value could be that none of the arms matches, when the value is a text and
    /// the arms are sets of texts (for the message of a `match` that does not cover it).
    pub fn text_not_covered(&mut self, sv: &V, arms: &[&ast::Arm], env: &Env) -> R<Option<String>> {
        let subject = match sv {
            V::Res(_, s) => (**s).clone(),
            _ => return Ok(None),
        };
        let mut sets = Vec::new();
        for a in arms {
            let s = match &a.pattern.kind {
                ast::PatternKind::Test(e) => self.eval(e, env)?,
                ast::PatternKind::Name(n) if self.pattern_reads(&n.name, env)? => {
                    self.lookup(n, env)?
                }
                _ => return Ok(None),
            };
            sets.push(s);
        }
        let union = V::Union(Rc::new(sets));
        let (Some(p), Some(q)) = (text_pattern(&subject), text_pattern(&union)) else {
            return Ok(None);
        };
        Ok(witness(&p, &q))
    }

    /// `x is P` (section 5): `match x { P => true, _ => false }`.
    pub fn eval_is(
        &mut self,
        e: &ast::Expr,
        value: &ast::Expr,
        pattern: &ast::Pattern,
        env: &Env,
    ) -> R<V> {
        // a pattern that fits anything (`_`, or a name that makes a new name)
        let any = match &pattern.kind {
            ast::PatternKind::Any => true,
            ast::PatternKind::Name(n) => !self.pattern_reads(&n.name, env)?,
            _ => false,
        };
        if any {
            let v = self.eval(value, env)?;
            let v = self.need(v, value.span)?;
            return Ok(if v.is_never() {
                V::Never
            } else {
                V::Val(self.cx.bool_val(true))
            });
        }
        let key = e as *const ast::Expr as usize;
        let arms = match self.is_arms.get(&key) {
            Some(a) => a.clone(),
            None => {
                let mk = |b: bool, span: Span| ast::Expr {
                    kind: ast::ExprKind::Bool(b),
                    span,
                };
                let arms = Rc::new(vec![
                    ast::Arm {
                        pattern: pattern.clone(),
                        result: mk(true, e.span),
                        span: e.span,
                    },
                    ast::Arm {
                        pattern: ast::Pattern {
                            kind: ast::PatternKind::Any,
                            span: e.span,
                        },
                        result: mk(false, e.span),
                        span: e.span,
                    },
                ]);
                self.is_arms.insert(key, arms.clone());
                arms
            }
        };
        self.eval_match(value, &arms, env, e.span, false)
    }
}

/// The regexes read so far, by their text (each is compiled once).
pub type RegexCache = FastMap<String, V>;
