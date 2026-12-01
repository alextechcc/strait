//! Texts as Rust strings, their `chars` as views (DESIGN_TYPES §7, decided E).
//!
//! The 2026-11-28 primitives exception extends to texts: the evaluator holds a text as a
//! Rust `str` (shared, `Rc<str>`), and may use Rust's own operations on it where they give
//! exactly what the written definitions in `graphlang.graph` give. The written definitions
//! stay the meaning; `library_tests.rs` checks the two agree, over many texts, non-ASCII
//! ones among them (`texts_agree_with_the_written_definitions`).
//!
//! - **`text.chars` is a view**: the text and two positions (`GenKind::Chars`), not a list
//!   of one text per char. Its `rest`, a part `cs[a..b]` and a list pattern
//!   `[c: r"[0-9]", ..rest]` move a position and copy nothing; its `len` is the distance
//!   between the two. A member is a one-char text, kept once per char (`char_text`). A char
//!   is a Unicode scalar value, as Rust's `char` (book, "What a value already has").
//! - **`split`, `join`, `replace`, `starts_with`, `ends_with`, `contains`** of known texts
//!   are Rust's `str::split`, `concat`/`join`, `str::replace`, `starts_with`, `ends_with`
//!   and `contains` (`library.rs`, `provided_answer`), as they already were for texts that
//!   arrive while the program runs. `join` of a view of chars by `""` is the part of the
//!   text it views, and the text made remembers where it came from (`spelt_from`).
//! - **A regex asked about the texts a view spells as it grows** (`p is Word` for `p` each
//!   longer prefix of the rest of a text) steps the regex's automaton from where the shorter
//!   text left it, a char at a time, rather than reading each text from its start
//!   (`fits_text_stepped`). This is cheaper work, not another answer: the automaton is the
//!   regex's own, and every text is still asked about whole.
//!
//! `Ev::texts_as_written` turns all of this off: `chars` is then a list of one text per char
//! and the six structs are worked out from their written definitions, which is what the
//! agreement tests compare against.

use super::val::*;
use crate::value::Value;
use regex_automata::dfa::Automaton;
use regex_automata::util::primitives::StateID;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

/// The chars of a text from a position on, up to `end`: the members of a `GenKind::Chars`
/// (`V::Gen(g, from)` is the view from `from`).
pub struct CharsV {
    /// The text viewed.
    pub text: Rc<str>,
    /// Where each char starts in `text`, in bytes; `None` when every char is one byte
    /// (ASCII), where the char at `k` starts at `k`. Shared by every view of the text.
    pub starts: Option<Rc<[u32]>>,
    /// How many chars of `text` the view reaches to (`cs[..5]` of a longer text ends at 5).
    pub end: usize,
}

impl CharsV {
    /// Where the char at position `k` starts in `text` (or its end, at `k == chars`).
    pub fn byte(&self, k: usize) -> usize {
        match &self.starts {
            None => k,
            Some(s) => s.get(k).map_or(self.text.len(), |b| *b as usize),
        }
    }
    /// The char at position `k`, when the view reaches it.
    pub fn char_at(&self, k: usize) -> Option<char> {
        if k >= self.end {
            return None;
        }
        self.text[self.byte(k)..].chars().next()
    }
    /// The same text seen up to position `end`.
    pub fn up_to(&self, end: usize) -> CharsV {
        CharsV {
            text: self.text.clone(),
            starts: self.starts.clone(),
            end: end.min(self.end),
        }
    }
}

thread_local! {
    /// Each one-char text, made once (a text of one char is held as that char: a member of
    /// a view of chars is this text, and reading it allocates nothing).
    static CHAR_TEXTS: RefCell<super::val::FastMap<char, Rc<str>>> = RefCell::new(Default::default());
    static ASCII_TEXTS: Vec<Rc<str>> = (0u8..128).map(|b| Rc::from((b as char).to_string().as_str())).collect();
}

/// The one-char text `c` (`V::Val(Value::Str)`), the same `Rc` each time.
pub fn char_text(c: char) -> V {
    let s = if c.is_ascii() {
        ASCII_TEXTS.with(|t| t[c as usize].clone())
    } else {
        CHAR_TEXTS.with(|m| {
            m.borrow_mut()
                .entry(c)
                .or_insert_with(|| Rc::from(c.to_string().as_str()))
                .clone()
        })
    };
    V::Val(Value::Str(s))
}

/// `text.chars`: a view of every char of the text.
pub fn chars_view(text: Rc<str>) -> V {
    let starts = if text.is_ascii() {
        None
    } else {
        Some(text.char_indices().map(|(b, _)| b as u32).collect::<Rc<[u32]>>())
    };
    let end = match &starts {
        None => text.len(),
        Some(s) => s.len(),
    };
    V::Gen(super::lists::new_gen(GenKind::Chars(CharsV { text, starts, end })), 0)
}

/// A view of chars, from position `from`: the view and its position, for a list that is one.
pub fn as_chars(v: &V) -> Option<(&CharsV, usize)> {
    match v {
        V::Gen(g, from) => match &g.kind {
            GenKind::Chars(c) => Some((c, *from)),
            _ => None,
        },
        _ => None,
    }
}

/// `cs[a..b]` of the view `c` seen from `from` (`b` past the end is the end, as `slice`
/// takes a part of any list): a view of the same text.
pub fn chars_part(c: &CharsV, from: usize, a: usize, b: Option<usize>) -> V {
    let lo = (from + a).min(c.end);
    let hi = b.map_or(c.end, |b| (from + b).min(c.end)).max(lo);
    V::Gen(super::lists::new_gen(GenKind::Chars(c.up_to(hi))), lo)
}

/// The text a view of chars spells: the part of the text it views (`join` of it by `""`),
/// remembered as made from that part (`spelt_from`).
pub fn spelt(c: &CharsV, from: usize) -> V {
    let (lo, hi) = (c.byte(from.min(c.end)), c.byte(c.end));
    if lo == 0 && hi == c.text.len() {
        return V::Val(Value::Str(c.text.clone()));
    }
    let made: Rc<str> = Rc::from(&c.text[lo..hi]);
    SPELT.with(|m| {
        let mut m = m.borrow_mut();
        if m.map.len() >= m.prune_at {
            m.map.retain(|_, s| s.made.strong_count() > 0 && s.base.strong_count() > 0);
            m.prune_at = (m.map.len() * 2).max(1 << 12);
        }
        m.map.insert(
            Rc::as_ptr(&made) as *const u8 as usize,
            Spelt {
                made: Rc::downgrade(&made),
                base: Rc::downgrade(&c.text),
                lo,
            },
        );
    });
    V::Val(Value::Str(made))
}

/// Where a text made by `spelt` came from: a text alive still, and the byte it starts at
/// there.
struct Spelt {
    made: Weak<str>,
    base: Weak<str>,
    lo: usize,
}

#[derive(Default)]
struct SpeltMap {
    map: super::val::FastMap<usize, Spelt>,
    prune_at: usize,
}

thread_local! {
    static SPELT: RefCell<SpeltMap> = RefCell::new(SpeltMap { map: Default::default(), prune_at: 1 << 12 });
}

/// The text `s` was spelt from, and where in it `s` starts, when `s` is a part of a longer
/// text made by `spelt` and both are alive.
fn spelt_from(s: &Rc<str>) -> Option<(Rc<str>, usize)> {
    SPELT.with(|m| {
        let m = m.borrow();
        let e = m.map.get(&(Rc::as_ptr(s) as *const u8 as usize))?;
        let made = e.made.upgrade()?;
        if !Rc::ptr_eq(&made, s) {
            return None;
        }
        Some((e.base.upgrade()?, e.lo))
    })
}

/// Where an automaton was left after the bytes of a text from `lo` to `hi`.
struct Stepped {
    base: Weak<str>,
    hi: usize,
    state: StateID,
}

thread_local! {
    /// By automaton, text and start: how far it was stepped, and the state it reached.
    static STEPPED: RefCell<super::val::FastMap<(usize, usize, usize), Stepped>> = RefCell::new(Default::default());
}

/// Whether the text `s` is in the regex `src` (matched whole), when `s` is a part of a text
/// made by `spelt` and the regex has an automaton: worked out by stepping the automaton on
/// from where it was left for a shorter part from the same start (or from the start), a char
/// at a time. `None` when it cannot be worked out so (the regex is then asked as usual).
pub fn fits_text_stepped(src: &str, s: &Rc<str>) -> Option<bool> {
    let (base, lo) = spelt_from(s)?;
    let hi = lo + s.len();
    let dfa = super::regex::whole_dfa(src)?;
    let key = (Rc::as_ptr(&dfa) as usize, Rc::as_ptr(&base) as *const u8 as usize, lo);
    let (mut at, mut state) = STEPPED.with(|m| {
        let m = m.borrow();
        match m.get(&key) {
            Some(st) if st.hi <= hi && st.base.upgrade().is_some_and(|b| Rc::ptr_eq(&b, &base)) => {
                Some((st.hi, st.state))
            }
            _ => None,
        }
    })
    .or_else(|| {
        let cfg = regex_automata::util::start::Config::new().anchored(regex_automata::Anchored::Yes);
        dfa.start_state(&cfg).ok().map(|s| (lo, s))
    })?;
    let bytes = base.as_bytes();
    while at < hi && !dfa.is_dead_state(state) {
        state = dfa.next_state(state, bytes[at]);
        at += 1;
    }
    // kept for the next, longer text from this start (a dead state stays dead: every longer
    // text from here is out too, so it is kept where it died)
    STEPPED.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 1 << 16 {
            m.retain(|_, st| st.base.strong_count() > 0);
            if m.len() > 1 << 15 {
                m.clear();
            }
        }
        m.insert(key, Stepped { base: Rc::downgrade(&base), hi: at, state });
    });
    Some(!dfa.is_dead_state(state) && dfa.is_match_state(dfa.next_eoi_state(state)))
}
