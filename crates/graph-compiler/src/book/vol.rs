//! One program kept for a whole run on events, its inputs growing (`events.rs`, `inputs.rs`).
//!
//! The event runtime first compiled the program again for each event, with the events so far:
//! every value was worked out again from nothing, each time. Now it keeps one evaluator, and
//! gives the program's inputs and topics longer values each time an event goes in: a new
//! **round**.
//!
//! A value the evaluator made is never changed: a struct's fields, worked out, stay what they
//! were (a value made in an earlier round is that round's value, whole). What a round changes
//! is the names that can follow from an input (`Vol::reset`: the program's things, its
//! topics, and the names whose definitions lead to them): each is worked out again, from
//! nothing, as a compile with those inputs would, the first time it is read in the round.
//! Every other name keeps its value: it never depended on an input. Reading an input or a
//! topic is reading "the log" below (`vol_read_root`).

//! What makes a round cheap is the evaluator's twins (`twins.rs`): a struct made again from
//! the same definition and given the same values is the struct made before, with every
//! field it has worked out. A row of a page whose words did not change is the row of the
//! round before, its HTML and its parts worked out already; a machine's state before the
//! newest event (`before`) is the state of the round before, its model worked out already.
//! A definition that mentions a name worked out again each round is the same definition only
//! within one round, so its key holds the round (`mentions_reset`): a struct of the round
//! before that read the log is never taken for one of this round.
//!
//! So a round gives every value the compile of the program with that log gives (the tests
//! compare the two), and what it works out is what the new event changed, plus the path to
//! it from the statements.
//!
//! **A walk of a list that only grew.** A receiver's `events_in` walks the whole log, which
//! grows each round. Each memo records whether its work read anything that follows from the
//! log (`StructV::read_log`, `Gen::read_log`). A `for` worked out whole keeps what it walked
//! and what it made of it (`walk_again`), by the `for` and the places of the structs around
//! it. The next walk there, when the structs around are the same values (the same statement
//! in another round is made of the same pieces), its members read nothing from the log, and
//! the list begins with what the last one walked, starts from those members: they are the
//! same values. So walking the log costs what it gained, not its length.
//!
//! **Letting go.** After each handed-in event the runtime lets go of what only saves work:
//! twins and walks not met for a few events, a thing's past but for what is read of it
//! (`events.rs`, `Keep`), and, by a collector (`vol_collect`), the memos of structs nothing
//! reaches (a memo's value can hold its struct again through a scope, a cycle never freed
//! otherwise). The collector follows no twin: a struct whose twin nothing else reaches
//! forgets it, and the caches of lists (a list's view, its rest, whether it fits a set) let
//! go of a list nothing reaches.
//!
//! **A value of an earlier round is that round's** (OPEN_QUESTIONS 132): a copy or a meet of it
//! takes the fields it does not change as they are (`Ev::settled_fields`), so its fields are
//! not worked out again from a later round's names. Then a finished struct's pieces are read in
//! their scopes again only where a copy may work a field out again, and the collector follows
//! only those (`Marks::scopes_read`): a page that keeps its last nodes as data no longer holds,
//! through the scopes they were made in, every round before. What it lets go of is never taken
//! as a twin, and a field of it that read the log is an error, not another value (`LET_GO`).

use super::eval::{DefState, Ev};
use super::val::*;
use graph_syntax::book as ast;
use std::collections::{BTreeSet, HashMap, HashSet};

/// A walk worked out whole (`walk_again`): the structs around it, what it walked, and what
/// it made of them.
pub struct Walked {
    pub around: Vec<std::rc::Rc<StructV>>,
    pub items: Vec<V>,
    pub made: Vec<SeqPart>,
    /// The handed-in event at which it was last walked again from (`Ev::round`).
    pub used: std::cell::Cell<u64>,
}

/// How deep `held_still` looks into the values a twin's fields hold.
const HELD_DEPTH: u32 = 6;

/// For how many rounds after the one it was made in a twin held weakly is kept in use by the
/// collector (`vol_collect_now`).
const WEAK_ROUNDS_KEPT: u64 = 8;

/// How many walks of one `for` in one place are kept.
const WALKS_KEPT: usize = 4;

#[derive(Default)]
pub struct Vol {
    /// The round now, from 1; 0 when no log is followed (an ordinary compile).
    pub round: u64,
    /// The topics (`inputs.rs`), whose values the runtime gives, sorted.
    pub roots: Vec<usize>,
    /// The names worked out again each round: the program's things, the topics, and those
    /// whose definitions lead to them, sorted.
    pub reset: Vec<usize>,
    /// Their spellings (a literal that mentions one is of its round: `mentions_reset`).
    pub reset_names: HashMap<String, Vec<usize>>,
    /// Which of them a literal's statements (but those a copy replaced) mention, by the
    /// literal and the fields left out.
    pub mentions: std::cell::RefCell<HashMap<(usize, Vec<String>), std::rc::Rc<Vec<usize>>>>,
    /// Values names held before they were worked out again in this round, kept alive until
    /// the next (a value of the round before is looked for among the twins of one made now,
    /// which needs it alive).
    pub graveyard: Vec<V>,
    /// How many struct values were alive after the last collection (`vol_collect`).
    pub alive_after: usize,
    /// For each memo being worked out, innermost last: whether it read anything that follows
    /// from the log, and whether it read the log itself.
    pub stack: Vec<(bool, bool)>,
    /// The last few walks worked out whole by each `for`, by the `for` and the places of the
    /// structs around it (`walk_again`).
    pub walks: HashMap<(usize, Vec<u64>), Vec<std::rc::Rc<Walked>>>,
    /// The keys of structs with no key of their own made this round (`twins.rs`,
    /// `shape_key`), by address (`None` while one is being made), and the structs, kept
    /// alive for the round so that an address stays theirs.
    pub shapes: HashMap<usize, Option<super::twins::VKey>>,
    pub shaped: Vec<std::rc::Rc<StructV>>,
    /// The names worked out again in a round, by the statements whose inputs grew in it
    /// (`vol_follows`).
    pub follows: HashMap<Vec<usize>, std::rc::Rc<Vec<usize>>>,
}

impl Ev {
    /// Whether a log is followed.
    #[inline]
    pub fn vol_on(&self) -> bool {
        self.vol.round != 0
    }

    /// Follows a run on events (`inputs.rs`): each round works out again the program's
    /// things (its statements that no other narrows), the topics, and the names whose
    /// definitions lead to them.
    pub fn vol_start(&mut self) {
        self.vol.round = 1;
        self.vol_reset_names();
    }

    /// The statement `i` is a topic: worked out again each round from now on.
    pub fn vol_add_root(&mut self, i: usize) {
        if self.vol.round == 0 {
            return;
        }
        if let Err(k) = self.vol.roots.binary_search(&i) {
            self.vol.roots.insert(k, i);
            self.vol_reset_names();
        }
    }

    fn vol_reset_names(&mut self) {
        let kinds = self.ins.as_ref().map(|i| i.kinds.clone()).unwrap_or_default();
        // (a thing is made where an `id` is written: a statement that writes none, such as a
        // definition of a page's part that nothing narrows, `Shown`, is no thing, and is
        // worked out again only when it leads to one)
        let mut seeds: Vec<usize> = (0..self.n_user)
            .filter(|&i| {
                !kinds.contains(&self.defs[i].name)
                    && self.defs[i].sources.iter().any(|s| {
                        let (super::eval::Source::Stmt(st) | super::eval::Source::Pat(st)) = s;
                        super::events::makes_id(st)
                    })
            })
            .collect();
        seeds.extend(self.vol.roots.iter().copied());
        let mut reset = self.names_leading_to(&seeds);
        reset.extend(seeds);
        reset.sort_unstable();
        reset.dedup();
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        for &i in reset.iter() {
            names.entry(self.defs[i].name.clone()).or_default().push(i);
        }
        self.vol.reset_names = names;
        self.vol.reset = reset;
        self.vol.mentions.borrow_mut().clear();
        self.vol.follows.clear();
    }

    /// Starts working out a memo.
    #[inline]
    pub fn vol_push(&mut self) {
        if self.vol.round != 0 {
            self.vol.stack.push((false, false));
        }
    }

    /// Ends working out a memo: whether it read anything that follows from the log (the memo
    /// around it then did too).
    #[inline]
    pub fn vol_pop(&mut self) -> bool {
        self.vol_pop2().0
    }

    /// `vol_pop`, and whether the memo's own work read the log itself (not through another
    /// memo).
    #[inline]
    pub fn vol_pop2(&mut self) -> (bool, bool) {
        if self.vol.round == 0 {
            return (false, false);
        }
        let (read, direct) = self.vol.stack.pop().unwrap_or((false, false));
        if read {
            self.vol_read();
        }
        (read, direct)
    }

    /// Ends working out something whose reads are no one else's.
    #[inline]
    pub fn vol_pop_alone(&mut self) {
        if self.vol.round != 0 {
            self.vol.stack.pop();
        }
    }

    /// The memo being worked out read something that follows from the log.
    #[inline]
    pub fn vol_read(&mut self) {
        if let Some(t) = self.vol.stack.last_mut() {
            t.0 = true;
        }
    }

    /// The memo being worked out read the log itself (`direct`), as a list worked out a
    /// member at a time whose member did (its reader is taken to have).
    #[inline]
    pub fn vol_read_root(&mut self) {
        if let Some(t) = self.vol.stack.last_mut() {
            *t = (true, true);
        }
    }

    /// The name `i` was read: the log, or a name worked out again each round.
    #[inline]
    pub fn vol_read_name(&mut self, i: usize) {
        if self.vol.round == 0 {
            return;
        }
        if self.vol.roots.binary_search(&i).is_ok() {
            self.vol_read_root();
        } else if self.vol.reset.binary_search(&i).is_ok() {
            self.vol_read();
        }
    }

    /// The names worked out again in a round whose grown inputs are of the statements
    /// `grown` (a thing's input is of the statement its id was made under, a topic of its
    /// own): those statements and the names whose definitions lead to them (`reset`, as for
    /// any round). Every other name is what a compile with the longer log gives it already,
    /// since nothing it is worked out from grew.
    fn vol_follows(&mut self, grown: &[usize]) -> std::rc::Rc<Vec<usize>> {
        let mut key = grown.to_vec();
        key.sort_unstable();
        key.dedup();
        if let Some(r) = self.vol.follows.get(&key) {
            return r.clone();
        }
        let mut names = self.names_leading_to(&key);
        names.extend(key.iter().copied());
        names.retain(|i| self.vol.reset.binary_search(i).is_ok());
        names.sort_unstable();
        names.dedup();
        let names = std::rc::Rc::new(names);
        self.vol.follows.insert(key, names.clone());
        names
    }

    /// The inputs grew: a new round, in which the names that follow from the statements
    /// `grown` are worked out again (`vol_follows`; all of `reset` when `None`).
    pub fn vol_new_round_from(&mut self, grown: Option<&[usize]>) {
        if self.vol.round == 0 {
            return;
        }
        if std::env::var("GRAPH_FIELD_PROFILE").is_ok_and(|v| v == "round") {
            let (total, top) = super::eval::field_profile_take(std::env::var("GRAPH_FIELD_TOP").ok().and_then(|v| v.parse().ok()).unwrap_or(16));
            eprintln!("ROUND {} (all {total}) {}", self.vol.round, top.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(" | "));
        }
        self.vol.round += 1;
        self.vol.graveyard.clear();
        self.vol.shapes.clear();
        self.vol.shaped.clear();
        let again: std::rc::Rc<Vec<usize>> = match grown {
            Some(g) => self.vol_follows(g),
            None => std::rc::Rc::new(self.vol.reset.clone()),
        };
        for &i in again.iter() {
            let old = std::mem::replace(&mut *self.defs[i].state.borrow_mut(), DefState::Todo);
            if let DefState::Done(v) = old {
                self.vol.graveyard.push(v);
            }
        }
        // (a pattern of the file is kept by its statement: those of the names above are
        // worked out again with them)
        self.pat_memo.clear();
    }

    /// The kept program put back as it was before a round that was cancelled (`cancel.rs`,
    /// `events.rs`, `App::put_back`, which gives the names their values and the inputs theirs):
    /// its topics, and the values kept alive for the round before. It goes on in a round of its
    /// own, so that no struct of the cancelled round, which read the longer inputs, is taken
    /// for one made from now on (`mentions_reset`).
    pub fn vol_put_back(&mut self, roots: Vec<usize>, graveyard: Vec<V>) {
        if self.vol.round == 0 {
            return;
        }
        self.vol.round += 1;
        self.vol.graveyard = graveyard;
        self.vol.shapes.clear();
        self.vol.shaped.clear();
        self.vol.stack.clear();
        if self.vol.roots != roots {
            self.vol.roots = roots;
            self.vol_reset_names();
        }
        self.pat_memo.clear();
    }

    /// The names (file's and library's) whose definitions mention, through the names they
    /// mention, one of the names `roots`. A name is counted as it is used: one a
    /// definition's own braces, arms or `for`s make is not a mention (a field of a struct it
    /// narrows still is: counting it only works more out again).
    fn names_leading_to(&self, roots: &[usize]) -> Vec<usize> {
        let mut mentions: Vec<HashSet<String>> = Vec::with_capacity(self.defs.len());
        for d in &self.defs {
            // the names it uses: a field of its own braces (`F64`'s `holds`) or a name an arm
            // or a `for` makes is no mention of the definition of that name
            let mut names = HashSet::new();
            for s in &d.sources {
                let (super::eval::Source::Stmt(st) | super::eval::Source::Pat(st)) = s;
                names.extend(super::strict::stmt_free_names(st));
            }
            mentions.push(names);
        }
        // (a library definition sees the library's names alone: a file's `s` or `start` is
        // no name of `Series` or `split_from`, whatever they spell. The library's `main`,
        // whose braces are read where the program's statements are, sees the program's. A
        // file's statement of a library definition's name narrows that definition: the two
        // lead together)
        let mut lib_leads: HashSet<String> = HashSet::new();
        let mut file_leads: HashSet<String> = HashSet::new();
        let lib_by_name = &self.lib_by_name;
        let leads_of = |lib: bool, lib_leads: &mut HashSet<String>, file_leads: &mut HashSet<String>, name: &str| {
            if lib {
                lib_leads.insert(name.to_string());
            } else {
                file_leads.insert(name.to_string());
                if lib_by_name.contains_key(name) {
                    lib_leads.insert(name.to_string());
                }
            }
        };
        let sees_lib_only = |d: &super::eval::NameDef| d.lib && !d.in_program;
        for &r in roots {
            leads_of(self.defs[r].lib, &mut lib_leads, &mut file_leads, &self.defs[r].name);
        }
        loop {
            let mut more = false;
            for (i, d) in self.defs.iter().enumerate() {
                let own = if d.lib { &lib_leads } else { &file_leads };
                if roots.contains(&i) || own.contains(&d.name) {
                    continue;
                }
                if mentions[i].iter().any(|n| lib_leads.contains(n) || (!sees_lib_only(d) && file_leads.contains(n))) {
                    leads_of(d.lib, &mut lib_leads, &mut file_leads, &d.name);
                    more = true;
                }
            }
            if !more {
                break;
            }
        }
        (0..self.defs.len())
            .filter(|&i| {
                let own = if self.defs[i].lib { &lib_leads } else { &file_leads };
                !roots.contains(&i) && own.contains(&self.defs[i].name)
            })
            .collect()
    }

    /// The names worked out again each round (and the log) that a literal's statements, but
    /// those a copy replaced (`skip`), mention: what a struct of it is depends on their values.
    pub fn reset_mentioned(&self, lit: &Lit, skip: &BTreeSet<String>, env: &Env) -> std::rc::Rc<Vec<usize>> {
        if self.vol.round == 0 {
            // (none, shared: asked of every struct made)
            thread_local!(static NONE: std::rc::Rc<Vec<usize>> = Default::default());
            return NONE.with(|n| n.clone());
        }
        let key = (lit.key, skip.iter().cloned().collect::<Vec<_>>());
        if let Some(m) = self.vol.mentions.borrow().get(&key) {
            return m.clone();
        }
        let mut found: Vec<usize> = Vec::new();
        let names = &self.vol.reset_names;
        // the names its statements use, but its own fields and the names its arms and `for`s
        // make (`same`'s `a` is its field, not a name `a` of the program)
        let bound: BTreeSet<String> = lit.written.iter().cloned().collect();
        let mut free = BTreeSet::new();
        for st in &lit.stmts {
            if let ast::Left::Pattern(p) = &st.left {
                let ns = p.names();
                if !ns.is_empty() && ns.iter().all(|n| skip.contains(n.name.as_str())) {
                    continue;
                }
            }
            super::strict::free_in_stmt(st, &bound, &mut free);
        }
        for st in &lit.conds {
            super::strict::free_in_stmt(st, &bound, &mut free);
        }
        for c in &lit.copies {
            super::strict::free_in(c, &bound, &mut free);
        }
        // (a literal of the library sees the library's names alone; one of the program sees
        // a name of the program before the library's of the same spelling)
        let lib = super::eval::in_library(env);
        for n in &free {
            if let Some(is) = names.get(n) {
                let file_has = !lib && self.by_name.contains_key(n);
                found.extend(is.iter().filter(|&&i| if lib { self.defs[i].lib } else if file_has { !self.defs[i].lib } else { true }));
            }
        }
        found.sort_unstable();
        found.dedup();
        let found = std::rc::Rc::new(found);
        self.vol.mentions.borrow_mut().insert(key, found.clone());
        found
    }

    /// Whether a twin `t` found by its key, made in an earlier round, is still the value: the
    /// fields of it whose own work read the log (a receiver's `events_in`,
    /// `StructV::root_fields`) are worked out again (a walk of the log goes on from where it
    /// stopped). When they are what `t` holds, it is the value. When they are not, but nothing
    /// else `t` has worked out read anything from the log (a machine's state one step back
    /// reads its kept `steps`, not its `events_in`), it is the value still, those fields
    /// forgotten to be worked out again. (What else `t` read that changes with the log, it read
    /// through those, or through names its key holds the values of.)
    ///
    /// A twin made in this round, or found to be the value already in this round, is the
    /// value: it is not looked at again. (Looking again worked its fields out again at each
    /// read, and what that made was looked for among the twins too: a walk down a list, each
    /// step a struct of the step before, was worked out twice as often for each step.)
    pub fn twin_still(&mut self, t: &std::rc::Rc<StructV>, span: proc_macro2::Span) -> bool {
        let round = self.vol.round;
        if t.kept_round() == round {
            return true;
        }
        self.own_still(t, span) && self.held_still(t, span, 0)
    }

    /// Whether the values a twin `t` kept from an earlier round has worked out are the values
    /// still: each struct its fields hold (not deeper than `HELD_DEPTH`) whose own work read
    /// the log is the value still (`own_still`). (A list's rows, each a thing whose input
    /// grew, held by a thing whose own input did not.) Looked at once a round for each struct.
    fn held_still(&mut self, t: &std::rc::Rc<StructV>, span: proc_macro2::Span, depth: u32) -> bool {
        let round = self.vol.round;
        if t.kept_round() == round || t.still_round() == round || depth > HELD_DEPTH {
            return true;
        }
        t.set_still_round(round);
        let held: Vec<V> = t.memo.borrow().values().filter_map(|s| match s {
            Slot::Done(v) => Some(v.clone()),
            _ => None,
        }).collect();
        let still = held.iter().all(|v| self.value_still(v, span, depth));
        if !still {
            t.set_still_round(0);
        }
        still
    }

    fn value_still(&mut self, v: &V, span: proc_macro2::Span, depth: u32) -> bool {
        match v {
            V::Struct(s) => {
                let s = s.twin.borrow().clone().unwrap_or_else(|| s.clone());
                if s.kept_round() == self.vol.round || s.still_round() == self.vol.round {
                    return true;
                }
                self.own_unchanged(&s, span) && self.held_still(&s, span, depth + 1)
            }
            V::List(l) => l.items.iter().all(|x| self.value_still(x, span, depth + 1)) && l.tail.as_ref().is_none_or(|x| self.value_still(x, span, depth + 1)),
            _ => true,
        }
    }

    /// Whether `t`'s own fields that read the log are what it holds (nothing is changed: a
    /// value held by another is that value, whatever round it is of).
    fn own_unchanged(&mut self, t: &std::rc::Rc<StructV>, span: proc_macro2::Span) -> bool {
        let fields = log_fields(t);
        for f in fields {
            let held = match t.memo.borrow().get(f.as_str()) {
                Some(Slot::Done(v)) => v.clone(),
                _ => return false,
            };
            self.vol_push();
            let now = self.field_statements(t, &f, span, false);
            self.vol_pop_alone();
            match now {
                Ok(now) if self.same_kept(&held, &now, 0) => {}
                _ => return false,
            }
        }
        true
    }

    /// `twin_still` for `t`'s own fields that read the log.
    fn own_still(&mut self, t: &std::rc::Rc<StructV>, span: proc_macro2::Span) -> bool {
        let fields = log_fields(t);
        if fields.is_empty() {
            return true;
        }
        let mut now_all = Vec::new();
        let mut changed = false;
        for f in fields {
            let held = match t.memo.borrow().get(f.as_str()) {
                Some(Slot::Done(v)) => v.clone(),
                _ => return false,
            };
            self.vol_push();
            let now = self.field_statements(t, &f, span, false);
            self.vol_pop_alone();
            let Ok(now) = now else { return false };
            if !self.same_kept(&held, &now, 0) {
                changed = true;
            }
            now_all.push((f, now));
        }
        !changed || self.refresh(t, now_all)
    }

    /// `t` given the values its fields that read the log have now (`now`), when none of its
    /// other memos read anything from the log (but through what it was given, which its key
    /// holds); `false` when one did. Whether it has a value stays known: a list of events
    /// grown is one still.
    fn refresh(&mut self, t: &std::rc::Rc<StructV>, now: Vec<(String, V)>) -> bool {
        let roots: Vec<String> = now.iter().map(|(f, _)| f.clone()).collect();
        let given = t.key_given();
        let reads = t.rare(|r| r.read_log.clone());
        // (nor a struct one of them holds: made from this value's fields, it reads them, the
        // ones worked out again included, when its own fields are worked out, later: a
        // a thing's piece reading its `steps`)
        let others = t.memo.borrow().iter().any(|(f, slot)| {
            let f = f.text();
            !roots.iter().any(|r| **r == *f)
                && !given.iter().any(|g| **g == *f)
                && (reads.as_ref().is_some_and(|r| r.contains(&*f)) || matches!(slot, Slot::Done(V::Struct(_))))
        });
        if others || now.iter().any(|(_, v)| v.is_never()) {
            return false;
        }
        let mut memo = t.memo.borrow_mut();
        for (f, v) in now {
            if let Some(Slot::Done(old)) = memo.insert(MKey::from_text(&f), Slot::Done(v)) {
                self.vol.graveyard.push(old);
            }
        }
        true
    }

    /// After a handed-in event: lets go of what this evaluator keeps only for the work it
    /// may do again. A struct kept for its twins, and a walk kept to be walked again from,
    /// that no event met in the last few are no longer kept. (Each holds the scopes it was
    /// made in, so the values of the round it was made in: kept for as long as anything
    /// else holds it, as it once was, a twin and an old walk held each other's rounds, and
    /// the memory grew with every event.)
    pub fn vol_let_go(&mut self) {
        use super::twins::Held;
        const ROUNDS_KEPT: u64 = 8;
        self.round += 1;
        let round = self.round;
        self.twins.retain(|_, h| match h {
            Held::Kept(_, _, used) => used.get() + ROUNDS_KEPT >= round,
            Held::Weakly(w) => w.strong_count() > 0,
        });
        self.vol.walks.retain(|_, ws| {
            ws.retain(|w| w.used.get() + ROUNDS_KEPT >= round);
            !ws.is_empty()
        });
    }

    /// What the kept program holds after a handed-in event, for finding what grows
    /// (`GRAPH_VOL_REPORT`): the struct values alive, and the size of its caches.
    pub fn vol_report(&self) -> String {
        let kept = self.twins.values().filter(|h| matches!(h, super::twins::Held::Kept(..))).count();
        let walk_items: usize = self.vol.walks.values().flat_map(|ws| ws.iter()).map(|w| w.items.len() + w.made.len()).sum();
        format!(
            "VOL round={} alive={} twins={} (kept {kept}) walks={} ({walk_items} items) graveyard={} terms={} descs={} list_fits={} list_views={} rests={} alt_sets={} inputs={} pasts={}",
            self.vol.round,
            self.made.alive(),
            self.twins.len(),
            self.vol.walks.len(),
            self.vol.graveyard.len(),
            self.cx.terms.len(),
            self.cx.desc_kept.len(),
            self.list_fits.len(),
            self.list_views.len(),
            self.rests.len(),
            self.alt_sets.len(),
            self.ins.as_ref().map_or(0, |i| i.given.values().map(|v| if let V::List(l) = v { l.items.len() } else { 1 }).sum()),
            self.ins.as_ref().map_or(0, |i| i.pasts.len()),
        )
    }

    /// Where a walk of `items` by the `for` `f` written at `env` starts, and what it has made
    /// by then: from a walk this `for` made before in this place (`Walked`), when what it
    /// walked are the first of `items` and the structs around it are the same values (made of
    /// the same pieces: the same statement in another round). Its members read nothing that
    /// follows from the log (else it was not kept), so they are the same values.
    pub fn walk_again(&mut self, f: &ast::For, env: &Env, items: &[V]) -> (usize, Vec<SeqPart>) {
        let none = (0, Vec::new());
        if self.vol.round == 0 {
            return none;
        }
        let Some(sig) = env_sig(env) else { return none };
        // (a struct around that reads an input or a topic itself is made of the same pieces
        // in another round and holds other steps: what the walk made of its fields is not
        // what it makes now, `Recurrence`' `history`)
        if reads_root_around(env) {
            return none;
        }
        let key = (f as *const ast::For as usize, sig);
        let Some(walks) = self.vol.walks.get(&key) else { return none };
        let walks: Vec<std::rc::Rc<Walked>> = walks.clone();
        let around = structs_around(env);
        for w in walks.iter().rev() {
            if w.items.len() > items.len() || w.around.len() != around.len() {
                continue;
            }
            if !w.around.iter().zip(&around).all(|(a, b)| self.same_kept(&V::Struct(a.clone()), &V::Struct(b.clone()), 0)) {
                continue;
            }
            if !w.items.iter().zip(items).all(|(a, b)| self.same_kept(a, b, 0)) {
                continue;
            }
            w.used.set(self.round);
            return (w.items.len(), w.made.clone());
        }
        none
    }

    /// A walk was worked out whole: kept for the next walk of this `for` here (`walk_again`),
    /// unless its members read anything that follows from the log.
    pub fn walked_now(&mut self, f: &ast::For, env: &Env, items: Vec<V>, made: &[SeqPart], read_log: bool) {
        if self.vol.round == 0 || !self.keeps() {
            return;
        }
        let Some(sig) = env_sig(env) else { return };
        let key = (f as *const ast::For as usize, sig);
        if read_log || reads_root_around(env) {
            self.vol.walks.remove(&key);
            return;
        }
        let w = std::rc::Rc::new(Walked { around: structs_around(env), items, made: made.to_vec(), used: std::cell::Cell::new(self.round) });
        let ws = self.vol.walks.entry(key).or_default();
        ws.push(w);
        if ws.len() > WALKS_KEPT {
            ws.remove(0);
        }
    }
}

/// Where a `for` is, as far as it decides what the `for` works out: the structs whose braces
/// it is in, by their places (a statement's value in each round is a new struct, at the same
/// place). `None` inside an arm or another `for` (the names they made would have to be the
/// same too), or in a struct with no place.
fn env_sig(env: &Env) -> Option<Vec<u64>> {
    let mut out = Vec::new();
    let mut cur = Some(env);
    while let Some(e) = cur {
        match &e.frame {
            Frame::File => out.push(u64::MAX),
            Frame::Library => out.push(u64::MAX - 1),
            Frame::Scope(i) => out.push(u64::MAX - 2 - *i as u64),
            Frame::Struct { this, .. } => out.push(this.place.borrow().as_ref().map_or(0, |p| p.key)),
            Frame::Refined(_) => out.push(u64::MAX - 1_000_000),
            // (a use worked out as a frame of slots, `interp.rs`: only in the plain way, never
            // kept for a later round)
            Frame::Local(_) | Frame::Member { .. } | Frame::Narrowed(_) | Frame::Slots { .. } => return None,
        }
        cur = e.parent.as_ref();
    }
    Some(out)
}

impl Ev {
    /// Whether `a` and `b` are the same value, as far as can be told without working
    /// anything out: the same struct (or one made of the same pieces), equal scalars, lists
    /// whose members are so. (`false` when it cannot tell: the caller then works more out.)
    pub fn same_kept(&self, a: &V, b: &V, depth: u32) -> bool {
        if depth > 16 {
            return false;
        }
        match (a, b) {
            (V::Val(x), V::Val(y)) => super::ops::same_value(x, y),
            (V::Struct(x), V::Struct(y)) => {
                let tx = x.twin.borrow().clone().unwrap_or_else(|| x.clone());
                let ty = y.twin.borrow().clone().unwrap_or_else(|| y.clone());
                std::rc::Rc::ptr_eq(&tx, &ty) || self.same_pieces(x, y, depth)
            }
            (V::List(x), V::List(y)) => {
                std::rc::Rc::ptr_eq(x, y)
                    || (x.items.len() == y.items.len()
                        && x.items.iter().zip(&y.items).all(|(p, q)| self.same_kept(p, q, depth + 1))
                        && match (&x.tail, &y.tail) {
                            (None, None) => true,
                            (Some(p), Some(q)) => self.same_kept(p, q, depth + 1),
                            _ => false,
                        })
            }
            (V::Gen(x, i), V::Gen(y, j)) => {
                (std::rc::Rc::ptr_eq(x, y) && i == j) || {
                    // two lists worked out whole the same: the same members
                    let (mx, my) = (x.memo.borrow(), y.memo.borrow());
                    x.ended.get() && y.ended.get() && i == j && mx.len() == my.len()
                        && mx.iter().zip(my.iter()).all(|(p, q)| self.same_kept(p, q, depth + 1))
                }
            }
            _ => false,
        }
    }

    /// Whether two structs are made of the same pieces: the same literals seen from the same
    /// scopes, and the same values given. (A literal that mentions a name worked out again
    /// each round is of its round, as in a key, `twins.rs`: two structs of it are not told
    /// the same here.)
    fn same_pieces(&self, a: &StructV, b: &StructV, depth: u32) -> bool {
        a.pieces.len() == b.pieces.len()
            && a.pieces.iter().zip(&b.pieces).all(|(p, q)| match (p, q) {
                (Piece::Lit { lit: l1, skip: s1, env: e1, copied: c1, .. }, Piece::Lit { lit: l2, skip: s2, env: e2, copied: c2, .. }) => {
                    std::rc::Rc::ptr_eq(l1, l2)
                        && std::rc::Rc::ptr_eq(e1, e2)
                        && c1 == c2
                        && (std::rc::Rc::ptr_eq(s1, s2) || s1 == s2)
                        && self.reset_mentioned(l1, s1, e1).is_empty()
                }
                (Piece::Given { name: n1, val: v1 }, Piece::Given { name: n2, val: v2 }) => n1 == n2 && self.same_kept(v1, v2, depth + 1),
                (Piece::Provided { name: n1, op: o1 }, Piece::Provided { name: n2, op: o2 }) => n1 == n2 && o1 == o2,
                (Piece::Later { name: n1, expr: x1, env: e1, open: o1 }, Piece::Later { name: n2, expr: x2, env: e2, open: o2 }) => {
                    n1 == n2 && x1.0 == x2.0 && std::rc::Rc::ptr_eq(e1, e2) && o1 == o2
                }
                (Piece::Rule(r1), Piece::Rule(r2)) => std::rc::Rc::ptr_eq(r1, r2),
                _ => false,
            })
    }
}

/// The fields of `t` worked out again to know whether it is the value still in a later round:
/// those whose own work read an input or a topic (`StructV::root_fields`), and those whose
/// work read anything that follows from the log and that hold no struct. (A field that read
/// the log through a struct it does not hold, `f"{incs.len}"`, whose text is worked out by a
/// struct of its own, has nothing else to be looked at by: what it holds is a plain value.)
fn log_fields(t: &StructV) -> Vec<String> {
    fn plain(v: &V) -> bool {
        match v {
            V::Val(_) => true,
            V::List(l) => l.items.iter().all(plain) && l.tail.as_ref().is_none_or(|x| plain(x)),
            _ => false,
        }
    }
    let mut fields: Vec<String> = t.rare(|r| r.root_fields.clone().unwrap_or_default());
    if let Some(reads) = t.rare(|r| r.read_log.clone()).as_ref() {
        let given = t.key_given();
        let memo = t.memo.borrow();
        let mut more: Vec<String> = reads
            .iter()
            .filter(|f| !fields.contains(f) && !given.contains(f) && matches!(memo.get(f.as_str()), Some(Slot::Done(v)) if plain(v)))
            .cloned()
            .collect();
        more.sort();
        fields.extend(more);
    }
    fields
}

/// Whether a struct whose braces `env` is in reads an input or a topic itself
/// (`StructV::root_fields`).
fn reads_root_around(env: &Env) -> bool {
    structs_around(env).iter().any(|s| {
        let t = s.twin.borrow().clone().unwrap_or_else(|| s.clone());
        s.rare(|r| r.root_fields.is_some()) || t.rare(|r| r.root_fields.is_some())
    })
}

/// The structs whose braces `env` is in, innermost first.
fn structs_around(env: &Env) -> Vec<std::rc::Rc<StructV>> {
    let mut out = Vec::new();
    let mut cur = Some(env);
    while let Some(e) = cur {
        if let Frame::Struct { this, .. } = &e.frame {
            out.push(this.clone());
        }
        if let Frame::Slots { fr, .. } = &e.frame {
            if let Some(sv) = fr.made() {
                out.push(sv);
            }
        }
        cur = e.parent.as_ref();
    }
    out
}

/// The code of a field of a struct an earlier round worked out from the log, held only
/// through a scope no copy or meet reads again (`Marks::scopes_read`), let go of by the
/// collector, and asked again all the same (`forget_of_round`).
pub const LET_GO: &str = "E-LET-GO";

/// Empties the memos of `gone`, structs nothing the runtime holds reaches but, it may be,
/// through the scopes of finished structs that no copy or meet of them reads again
/// (`Marks::scopes_read`). A field such a struct worked out without reading the log is worked
/// out again to the same value, if it is ever asked; one that read the log would read this
/// round's names, not its own round's: it keeps an error in its place (`LET_GO`), never
/// another value. Whether it has a value stays known (`state`), and it is not taken for the
/// twin of a struct made later (`forgotten`: a twin found so would have its fields worked out
/// again in its old scopes).
fn forget_of_round(gone: Vec<std::rc::Rc<StructV>>) {
    let mut taken = Vec::with_capacity(gone.len());
    for sv in &gone {
        sv.forgotten.set(true);
        let log: Vec<String> = sv.rare(|r| {
            let mut v: Vec<String> = r.read_log.iter().flatten().cloned().collect();
            v.extend(r.root_fields.iter().flatten().cloned());
            v
        });
        let mut memo = sv.memo.borrow_mut();
        taken.push((std::mem::take(&mut *memo), sv.twin.borrow_mut().take()));
        for f in log {
            let e = super::Error::new(
                LET_GO,
                proc_macro2::Span::call_site(),
                format!("`{f}` was worked out from the events of an earlier round and let go of: it cannot be worked out again in this one"),
            );
            memo.insert(MKey::from_text(&f), Slot::Failed(Box::new(e)));
        }
        drop(memo);
        if let Some(r) = sv.rare.borrow_mut().as_mut() {
            r.read_log = None;
            r.state_read_log = false;
            r.root_fields = None;
        }
        // (a check under way is not kept: it is begun again)
        if matches!(&*sv.state.borrow(), Some(Slot::Busy)) {
            *sv.state.borrow_mut() = None;
        }
    }
    drop(taken);
    let mut gone = gone;
    while let Some(sv) = gone.pop() {
        drop(sv);
    }
}

/// What the evaluator still uses, found from what it holds (`Ev::vol_collect`): every struct,
/// list and scope reachable from its names, its caches and what the runtime holds.
struct Marks<'a> {
    structs: HashSet<usize>,
    /// The structs met that use another as their twin, with it.
    twinned: Vec<(std::rc::Rc<StructV>, std::rc::Rc<StructV>)>,
    others: HashSet<usize>,
    todo: Vec<V>,
    envs: Vec<Env>,
    /// The names each statement reads (`Ev::stmt_free`), by its address.
    free: &'a std::cell::RefCell<FastMap<usize, std::rc::Rc<BTreeSet<String>>>>,
    /// Whether a struct's pieces are followed into their scopes only where a copy or a meet
    /// may read them again (`scopes_read`); `GRAPH_VOL_ALL_SCOPES` follows every scope.
    cut: bool,
    /// The members every struct has (`self`, `owners.rs`): a statement that reads one reads
    /// the whole value.
    whole: Vec<String>,
}

impl<'a> Marks<'a> {
    fn new(free: &'a std::cell::RefCell<FastMap<usize, std::rc::Rc<BTreeSet<String>>>>, whole: Vec<String>) -> Self {
        Marks {
            whole,
            structs: HashSet::new(),
            twinned: Vec::new(),
            others: HashSet::new(),
            todo: Vec::new(),
            envs: Vec::new(),
            free,
            cut: std::env::var("GRAPH_VOL_ALL_SCOPES").is_err(),
        }
    }

    fn stmt_free(&self, st: &std::rc::Rc<ast::Statement>) -> std::rc::Rc<BTreeSet<String>> {
        let k = std::rc::Rc::as_ptr(st) as usize;
        if let Some(f) = self.free.borrow().get(&k) {
            return f.clone();
        }
        let mut free = BTreeSet::new();
        super::strict::free_in_stmt(st, &BTreeSet::new(), &mut free);
        let free = std::rc::Rc::new(free);
        self.free.borrow_mut().insert(k, free.clone());
        free
    }

    /// Which of `sv`'s pieces may have their statements worked out again in the scope they
    /// are seen from (`None`: all of them). A copy or a meet of a struct takes the fields it
    /// does not change as they are (`Ev::settled_fields`), so of a finished struct
    /// (`collect.rs`, `reads_no_scope`: every field worked out and kept, no rule, no
    /// condition left) none of whose fields is worked out again when it is found as a twin
    /// in a later round (`log_fields`), only a field one of whose statements reads another
    /// field of it (or the whole value), or whose value is not one to give as it is
    /// (`settled_value`), may be worked out again in a copy: one that changes the field it
    /// reads. A piece written in a place that writes none of those is never read in its scope
    /// again, and what that scope holds is in use only if something else reaches it. (The
    /// test is the copy's own, `settled_fields`: when it would give none of the fields, as
    /// for a piece with conditions written in a place, every scope is followed.)
    fn scopes_read(&self, sv: &StructV) -> Option<Vec<bool>> {
        if !self.cut || !super::collect::reads_no_scope(sv) || !log_fields(sv).is_empty() {
            return None;
        }
        let memo = sv.memo.try_borrow().ok()?;
        let whole = &self.whole;
        // the fields a copy may work out again
        let mut loose: HashSet<String> = HashSet::new();
        for p in &sv.pieces {
            let Piece::Lit { lit, skip, env, .. } = p else { continue };
            let top = top_level(env);
            if !top && !lit.conds.is_empty() {
                return None;
            }
            for st in &lit.stmts {
                let Some(n) = st.left.as_name() else {
                    if top {
                        continue;
                    }
                    return None;
                };
                let n = &n.name;
                if skip.contains(n.as_str()) || loose.contains(n.as_str()) {
                    continue;
                }
                let free = self.stmt_free(st);
                if free.iter().any(|m| whole.contains(m) || (m != n && sv.has(m))) {
                    loose.insert(n.to_string());
                    continue;
                }
                let val = match memo.get(n.as_str()) {
                    Some(Slot::Done(v)) => Some(v),
                    _ => match memo.get(format!("\u{6}{n}").as_str()) {
                        Some(Slot::Done(v)) => Some(v),
                        _ => None,
                    },
                };
                if !val.is_some_and(super::eval::settled_value) {
                    loose.insert(n.to_string());
                }
            }
        }
        Some(
            sv.pieces
                .iter()
                .map(|p| match p {
                    Piece::Lit { lit, skip, env, .. } => {
                        top_level(env)
                            || lit.stmts.iter().any(|st| st.left.as_name().is_some_and(|n| !skip.contains(n.name.as_str()) && loose.contains(n.name.as_str())))
                    }
                    _ => true,
                })
                .collect(),
        )
    }
    fn value(&mut self, v: &V) {
        self.todo.push(v.clone());
    }

    fn env(&mut self, e: &Env) {
        self.envs.push(e.clone());
    }

    fn run(&mut self) {
        loop {
            if let Some(v) = self.todo.pop() {
                self.visit(&v);
                continue;
            }
            if let Some(e) = self.envs.pop() {
                let mut cur = Some(e);
                while let Some(n) = cur {
                    if !self.others.insert(std::rc::Rc::as_ptr(&n) as usize) {
                        break;
                    }
                    match &n.frame {
                        Frame::Struct { this, .. } => self.todo.push(V::Struct(this.clone())),
                        Frame::Local(m) => self.todo.extend(m.values().cloned()),
                        Frame::Member { of, .. } => self.todo.push(V::Struct(of.clone())),
                        Frame::Narrowed(n) => self.todo.extend(n.of.iter().chain([&n.value]).cloned()),
                        Frame::Slots { fr, .. } => self.todo.extend(fr.held()),
                        _ => {}
                    }
                    cur = n.parent.clone();
                }
                continue;
            }
            break;
        }
    }

    fn visit(&mut self, v: &V) {
        match v {
            V::Struct(sv) => {
                if !self.structs.insert(std::rc::Rc::as_ptr(sv) as usize) {
                    return;
                }
                // (the scopes a copy or a meet of it may still read: of a finished struct,
                // those of the pieces that write a field it may work out again)
                let read = self.scopes_read(sv);
                for (i, p) in sv.pieces.iter().enumerate() {
                    match p {
                        Piece::Lit { .. } if read.as_ref().is_some_and(|r| !r[i]) => {}
                        Piece::Lit { env, .. } => self.env(env),
                        Piece::Given { val, .. } => self.value(val),
                        Piece::Later { env, .. } => self.env(env),
                        Piece::Rule(r) => self.env(&r.env),
                        Piece::Provided { .. } => {}
                    }
                }
                for s in sv.memo.borrow().values() {
                    if let Slot::Done(x) = s {
                        self.value(x);
                    }
                }
                if let Some(Slot::Done(x)) = &*sv.state.borrow() {
                    self.value(x);
                }
                // (a twin only saves work: one reached by nothing else is let go of, and the
                // struct that pointed to it finds its twin again when it is next needed; an
                // event kept in an input, given as data, would otherwise hold the values of
                // the round it came in through its parts' twins)
                if let Some(t) = &*sv.twin.borrow() {
                    self.twinned.push((sv.clone(), t.clone()));
                }
            }
            V::List(l) => {
                if !self.others.insert(std::rc::Rc::as_ptr(l) as usize) {
                    return;
                }
                self.todo.extend(l.items.iter().cloned());
                if let Some(t) = &l.tail {
                    self.value(t);
                }
            }
            V::Gen(g, _) => {
                if !self.others.insert(std::rc::Rc::as_ptr(g) as usize) {
                    return;
                }
                self.todo.extend(g.memo.borrow().iter().cloned());
                match &g.kind {
                    GenKind::For { env, source, .. } => {
                        // (a walk worked out whole reads its scope no more: its members are
                        // its memo, as in the plain collector)
                        if !(self.cut && g.ended.get() && !g.busy.get()) {
                            self.env(env);
                        }
                        self.value(source);
                    }
                    GenKind::Of { list } => self.todo.push(V::List(list.clone())),
                    GenKind::Count { .. } | GenKind::Chars(_) => {}
                }
            }
            V::Res(_, x) | V::Guarded(_, x) | V::Cmp(_, x) => self.value(x),
            V::Choice(_, a, b) => {
                self.value(a);
                self.value(b);
            }
            V::Union(xs) | V::Inter(xs) => self.todo.extend(xs.iter().cloned()),
            V::Rec(fs) => self.todo.extend(fs.iter().map(|(_, x)| x.clone())),
            V::Listed(l) => {
                self.value(&l.list);
                self.value(&l.members);
            }
            V::ListSet(l) => {
                self.value(&l.source);
                self.value(&l.member);
            }
            V::Map(m) => {
                self.value(&m.key);
                self.value(&m.value);
                self.todo.extend(m.known.iter().map(|(_, x)| x.clone()));
            }
            V::Sect(s) => self.env(&s.env),
            V::Seq(s) => {
                for p in &s.parts {
                    match p {
                        SeqPart::One(x) | SeqPart::Many(x) => self.value(x),
                        SeqPart::Rep { group, count } => {
                            self.value(group);
                            self.value(count);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

impl Ev {
    /// Lets go of the struct values the evaluator no longer uses (`vol_let_go`). A struct's
    /// memo can hold a value whose scope holds the struct again, so such values are never
    /// freed by being let go of: those reachable from nothing the evaluator or the runtime
    /// holds (`roots`) have their memos emptied, which frees them. (A memo only saves work:
    /// a value still held somewhere unseen works its fields out again.)
    pub fn vol_collect(&mut self, roots: &[V]) {
        // (looked at only when what was made since the last time is as much again as what
        // was alive then: the work is in proportion to what was made)
        let made = self.made.recorded();
        if made < 2 * self.vol.alive_after + 20_000 {
            return;
        }
        self.vol_collect_now(roots);
    }

    /// `vol_collect`, whatever was made since the last time.
    pub fn vol_collect_now(&mut self, roots: &[V]) {
        let mut m = Marks::new(&self.stmt_free, self.owners.every.iter().cloned().collect());
        // what the runtime holds besides what it gave the inputs (`roots`): the things its
        // last walk met, which it reads again for the next event, and the fields its values
        // had at their last steps
        if let Some(ins) = &self.ins {
            for v in ins.things.values() {
                m.value(v);
            }
            for (pasts, _) in ins.pasts.values() {
                for (_, _, fields) in pasts.iter() {
                    for (_, v) in fields.iter() {
                        m.value(v);
                    }
                }
            }
        }
        for d in &self.defs {
            if let DefState::Done(v) = &*d.state.borrow() {
                m.value(v);
            }
        }
        // (a twin known by the addresses of the values it was given is held weakly: kept in
        // use for the few rounds after the one it was made in, as a page whose rows go back
        // and forth meets the values of two rounds ago again; before the collector followed
        // only the scopes a copy reads, every earlier round's were kept through them)
        let recent = self.vol.round.saturating_sub(WEAK_ROUNDS_KEPT);
        for h in self.twins.values() {
            match h {
                super::twins::Held::Kept(s, keep, _) => {
                    m.value(&V::Struct(s.clone()));
                    for v in keep {
                        m.value(v);
                    }
                }
                super::twins::Held::Weakly(w) => {
                    if let Some(s) = w.upgrade() {
                        if s.kept_round() > recent && !s.forgotten.get() {
                            m.value(&V::Struct(s));
                        }
                    }
                }
            }
        }
        for v in &self.vol.graveyard {
            m.value(v);
        }
        for ws in self.vol.walks.values() {
            for w in ws {
                for s in &w.around {
                    m.value(&V::Struct(s.clone()));
                }
                for v in &w.items {
                    m.value(v);
                }
                for p in &w.made {
                    match p {
                        SeqPart::One(x) | SeqPart::Many(x) => m.value(x),
                        SeqPart::Rep { group, count } => {
                            m.value(group);
                            m.value(count);
                        }
                    }
                }
            }
        }
        for (binds, _) in self.pat_memo.values() {
            for (_, v) in binds {
                m.value(v);
            }
        }
        for v in self.given.values() {
            m.value(v);
        }
        for v in self.alt_sets.values() {
            m.value(v);
        }
        // (`of_gens` holds its views weakly)
        for l in self.arrays.values() {
            m.value(&V::List(l.clone()));
        }
        for d in self.deferred_maps.values() {
            m.env(d.env());
            m.value(d.member());
        }
        for v in roots {
            m.value(v);
        }
        for e in &self.scope_envs {
            m.env(e);
        }
        m.env(&self.file.clone());
        m.env(&self.lib_env.clone());
        m.run();
        for (sv, t) in std::mem::take(&mut m.twinned) {
            if !m.structs.contains(&(std::rc::Rc::as_ptr(&t) as usize)) {
                sv.twin.borrow_mut().take();
                sv.keyed.set(false);
            }
        }
        // what the caches of lists keep for a list nothing reaches is let go of with it: an
        // entry holds what it made of the list (a view of it, its rest), which holds the
        // list, so the list never goes of itself
        let lists = &m.others;
        self.list_views.retain(|(k, _), _| lists.contains(k));
        self.rests.retain(|k, _| lists.contains(k));
        self.list_fits.retain(|(k, _, _), _| lists.contains(k));
        let gone = self.made.unmarked(&m.structs);
        drop(m);
        forget_of_round(gone);
        self.vol.alive_after = self.made.alive();
    }
}
