//! Letting go, while a program is worked out, of the structs nothing can read again.
//!
//! A struct's memo can hold a value whose scope holds the struct again (`{ …, value: { a: x } }`
//! keeps `{ a: x }`, whose braces are seen from the struct, which keeps it in its memo): a cycle
//! of `Rc`s that is never freed by being let go of. The event runtime finds such structs from
//! what it holds between two events (`vol.rs`, `vol_collect`); a long piece of work (a parser
//! written in the language reading a whole file) makes millions of them in one go, with the
//! Rust stack in the middle of its work, where the roots cannot be listed.
//!
//! So the roots are found from the counts instead (trial deletion, as in Bacon and Rajan's
//! collector for reference counts): every value reachable from the structs alive is visited,
//! and each `Rc` met is counted as many times as something visited holds it. One held more
//! often than that is held from outside what was visited (the Rust stack, the evaluator's
//! tables and caches): a root. What the roots reach is in use; a struct they do not reach is
//! held only by others that are not in use, and its memo is emptied (`forget`), which breaks
//! the cycles and frees what only they held.
//!
//! **A scope that nothing can read again.** A struct whose every field is worked out (each kept
//! under the field's own name, for every way to read, `memo_key`), and that has no rule and no
//! condition left to check, never reads the scopes its braces are seen from again: a read of a
//! field is its memo. What those scopes hold (the struct that made it, the arms around it, and
//! so on up the chain of steps that made it: each step of a lexer is written inside the step
//! before) is in use only if something else reaches it, so such a struct's scopes are not
//! followed when finding what is in use. A copy of such a struct, or the struct narrowed with
//! its definition, takes the fields it does not change as given values (`settled_fields`), so it
//! does not read those scopes either; a struct forgotten so but still held (by such a scope)
//! works its fields out again if it is ever read (a copy that changes a field another reads):
//! a memo only saves work. The same holds for a walk (`[e for x in xs]`) worked out whole.
//!
//! Only in the plain way of working out values (not for a program kept for a run of events,
//! which keeps its own, `vol.rs`), and only every time four times as many structs were made as
//! were alive after the last time: the work is in proportion to what was made.

use super::eval::Ev;
use super::val::*;
use std::rc::Rc;

/// A node of the graph of values: an `Rc` allocation, by what it holds.
#[derive(Clone, Copy)]
enum Node {
    Struct(*const StructV),
    Env(*const EnvNode),
    List(*const ListV),
    Gen(*const Gen),
    One(*const V),
    Many(*const Vec<V>),
    Rec(*const Vec<(String, V)>),
    Listed(*const ListedV),
    ListSet(*const ListSetV),
    Map(*const super::maps::MapV),
    Sect(*const super::sections::SectV),
    Seq(*const SeqV),
    Rule(*const RuleV),
    /// A use the value interpreter works out as a frame of slots (`interp.rs`).
    Frame(*const super::interp::UseFrame),
}

struct Info {
    node: Node,
    /// How many `Rc`s hold it.
    strong: u32,
    /// How many of those are held by what was visited.
    inside: u32,
    /// Reached from a root.
    used: bool,
    /// Whether its scopes are left out when finding what is in use (a struct that never reads
    /// them again, `reads_no_scope`; a walk worked out whole; a frame whose slots are all
    /// worked out).
    weak: bool,
    /// Its edges: `Graph::out[first..end]`.
    first: u32,
    end: u32,
}

/// An edge to a scope, left out from a node whose scopes are (`Info::weak`).
const SCOPE: u32 = 1 << 31;

/// The graph of values, each node by its number, its edges kept as they are found: what the
/// roots reach is then found by the numbers alone (no address looked up again).
#[derive(Default)]
struct Graph {
    index: FastMap<usize, u32>,
    infos: Vec<Info>,
    out: Vec<u32>,
    todo: Vec<u32>,
    /// Only what was made since the last collection is looked at: a struct met that is not
    /// one of those (made before) is not looked into (what it holds is then held from
    /// outside what was visited, so in use).
    young: bool,
}

impl Graph {
    /// The node of the `Rc` `rc`, met for the first time or not.
    fn node<T>(&mut self, rc: &Rc<T>, node: Node, inside: u32) -> u32 {
        let k = Rc::as_ptr(rc) as *const u8 as usize;
        match self.index.entry(k) {
            std::collections::hash_map::Entry::Occupied(o) => {
                let i = *o.get();
                self.infos[i as usize].inside += inside;
                i
            }
            std::collections::hash_map::Entry::Vacant(v) => {
                let i = self.infos.len() as u32;
                v.insert(i);
                // (a node visited is held once less by what visits it: `all` for the structs)
                let strong = Rc::strong_count(rc) as u32 - (1 - inside.min(1));
                self.infos.push(Info { node, strong, inside, used: false, weak: false, first: 0, end: 0 });
                // (a struct made before the last collection, met from one made since: not
                // looked into when only those are)
                if !(self.young && inside > 0 && matches!(node, Node::Struct(_))) {
                    self.todo.push(i);
                }
                i
            }
        }
    }

    /// An edge to the `Rc` `rc`: counted once more as held inside.
    #[inline]
    fn edge<T>(&mut self, rc: &Rc<T>, node: Node, scope: bool) {
        let i = self.node(rc, node, 1);
        self.out.push(i | if scope { SCOPE } else { 0 });
    }

    fn value(&mut self, v: &V) {
        match v {
            V::Struct(s) => self.edge(s, Node::Struct(Rc::as_ptr(s)), false),
            V::List(l) => self.edge(l, Node::List(Rc::as_ptr(l)), false),
            V::Gen(g, _) => self.edge(g, Node::Gen(Rc::as_ptr(g)), false),
            V::Res(_, x) | V::Guarded(_, x) | V::Cmp(_, x) | V::Held(x) => self.edge(x, Node::One(Rc::as_ptr(x)), false),
            V::Choice(_, a, b) => {
                self.edge(a, Node::One(Rc::as_ptr(a)), false);
                self.edge(b, Node::One(Rc::as_ptr(b)), false);
            }
            V::Union(xs) | V::Inter(xs) => self.edge(xs, Node::Many(Rc::as_ptr(xs)), false),
            V::Rec(fs) => self.edge(fs, Node::Rec(Rc::as_ptr(fs)), false),
            V::Listed(l) => self.edge(l, Node::Listed(Rc::as_ptr(l)), false),
            V::ListSet(l) => self.edge(l, Node::ListSet(Rc::as_ptr(l)), false),
            V::Map(m) => self.edge(m, Node::Map(Rc::as_ptr(m)), false),
            V::Sect(s) => self.edge(s, Node::Sect(Rc::as_ptr(s)), false),
            V::Seq(s) => self.edge(s, Node::Seq(Rc::as_ptr(s)), false),
            V::Never | V::Any | V::Val(_) | V::Ty(_) | V::Num(_) | V::Lazy(_) | V::Regex(_) => {}
        }
    }

    fn env(&mut self, e: &Env, scope: bool) {
        self.edge(e, Node::Env(Rc::as_ptr(e)), scope);
    }

    /// The edges out of the node `i`, kept in `out`; the scopes of a struct that never reads
    /// them again (and of a walk worked out whole) are marked so (`SCOPE`, `Info::weak`). A
    /// memo borrowed now (being changed by the work under way) is not looked into: what it
    /// holds is then held from outside.
    ///
    /// SAFETY (of the dereferences): every node was reached through an `Rc` from a struct held
    /// alive for the whole collection, and nothing is changed or let go of until it ends.
    fn edges(&mut self, i: u32) {
        let n = self.infos[i as usize].node;
        let first = self.out.len() as u32;
        let mut weak = false;
        unsafe {
            match n {
                Node::Struct(p) => {
                    let sv = &*p;
                    weak = reads_no_scope(sv);
                    for piece in &sv.pieces {
                        match piece {
                            Piece::Lit { env, .. } => self.env(env, true),
                            Piece::Given { val, .. } => self.value(val),
                            Piece::Later { env, .. } => self.env(env, false),
                            Piece::Rule(r) => self.edge(r, Node::Rule(Rc::as_ptr(r)), false),
                            Piece::Provided { .. } => {}
                        }
                    }
                    if let Ok(memo) = sv.memo.try_borrow() {
                        for s in memo.values() {
                            if let Slot::Done(x) = s {
                                self.value(x);
                            }
                        }
                    }
                    if let Ok(st) = sv.state.try_borrow() {
                        if let Some(Slot::Done(x)) = &*st {
                            self.value(x);
                        }
                    }
                    if let Ok(t) = sv.twin.try_borrow() {
                        if let Some(t) = &*t {
                            self.edge(t, Node::Struct(Rc::as_ptr(t)), false);
                        }
                    }
                }
                Node::Env(p) => {
                    let e = &*p;
                    match &e.frame {
                        Frame::Struct { this, .. } => self.edge(this, Node::Struct(Rc::as_ptr(this)), false),
                        Frame::Slots { fr, .. } => self.edge(fr, Node::Frame(Rc::as_ptr(fr)), false),
                        Frame::Local(m) => {
                            for v in m.values() {
                                self.value(v);
                            }
                        }
                        Frame::Member { of, .. } => self.edge(of, Node::Struct(Rc::as_ptr(of)), false),
                        Frame::Narrowed(n) => {
                            for v in n.of.iter().chain([&n.value]) {
                                self.value(v);
                            }
                        }
                        Frame::File | Frame::Scope(_) | Frame::Library | Frame::Refined(_) => {}
                    }
                    if let Some(parent) = &e.parent {
                        self.env(parent, false);
                    }
                }
                Node::List(p) => {
                    let l = &*p;
                    for x in &l.items {
                        self.value(x);
                    }
                    if let Some(t) = &l.tail {
                        self.value(t);
                    }
                }
                Node::Gen(p) => {
                    let g = &*p;
                    if let Ok(memo) = g.memo.try_borrow() {
                        for x in memo.iter() {
                            self.value(x);
                        }
                    }
                    match &g.kind {
                        GenKind::For { env, source, .. } => {
                            weak = g.ended.get() && !g.busy.get();
                            self.env(env, true);
                            self.value(source);
                        }
                        GenKind::Of { list } => self.edge(list, Node::List(Rc::as_ptr(list)), false),
                        GenKind::Count { .. } | GenKind::Chars(_) => {}
                    }
                }
                Node::One(p) => self.value(&*p),
                Node::Many(p) => {
                    for x in (*p).iter() {
                        self.value(x);
                    }
                }
                Node::Rec(p) => {
                    for (_, x) in (*p).iter() {
                        self.value(x);
                    }
                }
                Node::Listed(p) => {
                    self.value(&(*p).list);
                    self.value(&(*p).members);
                }
                Node::ListSet(p) => {
                    self.value(&(*p).source);
                    self.value(&(*p).member);
                }
                Node::Map(p) => {
                    let m = &*p;
                    self.value(&m.key);
                    self.value(&m.value);
                    for (_, x) in &m.known {
                        self.value(x);
                    }
                }
                Node::Sect(p) => self.env(&(*p).env, false),
                Node::Seq(p) => {
                    for part in &(*p).parts {
                        match part {
                            SeqPart::One(x) | SeqPart::Many(x) => self.value(x),
                            SeqPart::Rep { group, count } => {
                                self.value(group);
                                self.value(count);
                            }
                        }
                    }
                }
                Node::Rule(p) => {
                    self.env(&(*p).env, false);
                    self.value(&(*p).names);
                }
                Node::Frame(p) => {
                    let fr = &*p;
                    self.edge(&fr.d, Node::Struct(Rc::as_ptr(&fr.d)), false);
                    if let Ok(sv) = fr.sv.try_borrow() {
                        if let Some(s) = &*sv {
                            self.edge(s, Node::Struct(Rc::as_ptr(s)), false);
                        }
                    }
                    // (a frame whose every field is worked out reads its scope no more, as a
                    // struct's: `reads_no_scope`)
                    let mut all_done = true;
                    match fr.slots.try_borrow() {
                        Ok(slots) => {
                            for s in slots.iter() {
                                match s {
                                    super::interp::FSlot::Done(v) => self.value(v),
                                    super::interp::FSlot::Failed(_) => {}
                                    _ => all_done = false,
                                }
                            }
                        }
                        Err(_) => all_done = false,
                    }
                    weak = all_done;
                    if let Piece::Lit { env, .. } = &fr.braces {
                        self.env(env, true);
                    }
                }
            }
        }
        let info = &mut self.infos[i as usize];
        info.weak = weak;
        info.first = first;
        info.end = self.out.len() as u32;
    }
}

/// Whether a struct never reads the scopes its braces are seen from again: every field it has
/// is worked out and kept under its own name (read so in every way to read, `field_begin`),
/// none is being worked out, it has no rule (which works out the fields no one gave from the
/// scope), and it has no condition, or it was found to have a value already. Where it is copied
/// or met with another (`{ ..s, x }`, `t: ParseToken` given a token), the struct made has its
/// fields as given values but those a field written there changes (`settled_fields`): only
/// those are worked out again in the scope, which then works out again what it forgot.
pub(crate) fn reads_no_scope(sv: &StructV) -> bool {
    let Ok(memo) = sv.memo.try_borrow() else {
        return false;
    };
    let Ok(state) = sv.state.try_borrow() else {
        return false;
    };
    if matches!(&*state, Some(Slot::Busy)) || memo.values().any(|s| matches!(s, Slot::Busy)) {
        return false;
    }
    let checked = matches!(&*state, Some(Slot::Done(_)));
    for p in &sv.pieces {
        match p {
            Piece::Rule(_) => return false,
            Piece::Lit { lit, skip, .. } => {
                if !lit.conds.is_empty() && !checked {
                    return false;
                }
                // (by the names kept once: no name spelt out or looked up again)
                for n in lit.syms.iter() {
                    if !kept_sym(&memo, n) && (skip.is_empty() || !skip.contains(n.as_str())) {
                        return false;
                    }
                }
            }
            // (a field given as written reads its scope until it is worked out)
            Piece::Later { name, .. } => {
                if !kept(&memo, name.as_str()) {
                    return false;
                }
            }
            Piece::Given { .. } | Piece::Provided { .. } => {}
        }
    }
    true
}

/// Whether the field `f` is kept in `memo` for the plain way to read: under its name (every
/// way), under the key of every way but Rust's (`rust_prefix`), or under the plain way's own
/// (`memo_key`). (Read in another way, it is worked out again: a memo only saves work.)
fn kept(memo: &Memo, f: &str) -> bool {
    kept_sym(memo, Sym::of(f))
}

/// `kept`, of a name kept once.
fn kept_sym(memo: &Memo, f: Sym) -> bool {
    let done = |k: MKey| matches!(memo.get_key(k), Some(Slot::Done(_)));
    done(MKey::plain(f)) || done(MKey::new(6, f))
}

impl Ev {
    /// Collects when as many structs were made as were alive after the last time (and at
    /// least `COLLECT_MIN`), in the plain way of working out values.
    pub(crate) fn maybe_collect(&mut self) {
        if self.made.mark() < self.collect_at || self.vol_on() || self.for_rust || !collect_on() {
            return;
        }
        self.collect_now();
    }

    /// Empties the memos of the structs nothing in use reaches (the module's comment).
    pub(crate) fn collect_now(&mut self) {
        if collect_old() {
            return self.collect_now_old();
        }
        let t0 = std::time::Instant::now();
        // (most collections look only at the structs made since the last one, and what they
        // reach short of the structs made before: a cycle that holds one of those is let go of
        // by the next collection that looks at every struct alive, one in `COLLECT_FULL`)
        let young = young_on() && self.collect_minors + 1 < COLLECT_FULL && self.collect_young_from > 0;
        let all = if young { self.made.hold_alive_since(self.collect_young_from) } else { self.made.hold_alive() };
        self.collect_minors = if young { self.collect_minors + 1 } else { 0 };
        self.collect_young_from = self.made.mark();
        let mut g = Graph { young, ..Graph::default() };
        let size = if young { all.len() * 4 } else { self.collect_nodes.max(all.len()) };
        g.index.reserve(size);
        g.infos.reserve(size);
        // every struct alive is a node, held once more by `all`
        for sv in &all {
            g.node(sv, Node::Struct(Rc::as_ptr(sv)), 0);
        }
        while let Some(i) = g.todo.pop() {
            g.edges(i);
        }
        // the roots: held more often than what was visited holds them; then what they reach,
        // scopes nothing reads again left out
        let mut stack: Vec<u32> = (0..g.infos.len() as u32).filter(|&i| g.infos[i as usize].strong > g.infos[i as usize].inside).collect();
        while let Some(i) = stack.pop() {
            let info = &mut g.infos[i as usize];
            if info.used {
                continue;
            }
            info.used = true;
            let (weak, first, end) = (info.weak, info.first as usize, info.end as usize);
            for &e in &g.out[first..end] {
                if weak && e & SCOPE != 0 {
                    continue;
                }
                let j = e & !SCOPE;
                if !g.infos[j as usize].used {
                    stack.push(j);
                }
            }
        }
        // (the structs of `all` are the first nodes, in its order)
        let gone: Vec<Rc<StructV>> = all.iter().enumerate().filter(|(i, _)| !g.infos[*i].used).map(|(_, sv)| sv.clone()).collect();
        // the frames of slots nothing in use reaches let go of what their slots hold (as a
        // struct's memo is emptied: worked out again if read)
        // SAFETY: each was reached through an `Rc` held by a struct of `all`, alive until `all`
        // is let go of; each is held here by an `Rc` of its own before that
        let frames: Vec<Rc<super::interp::UseFrame>> = g
            .infos
            .iter()
            .filter_map(|i| match i.node {
                Node::Frame(p) if !i.used => unsafe {
                    Rc::increment_strong_count(p);
                    Some(Rc::from_raw(p))
                },
                _ => None,
            })
            .collect();
        let (nodes, n_gone) = (g.infos.len(), gone.len());
        if !young {
            self.collect_nodes = nodes;
        }
        drop(g);
        drop(all);
        forget_some(gone);
        for fr in &frames {
            fr.forget();
        }
        drop(frames);
        // (what was let go of is given back to the system, which is what the memory guard
        // and the system's own limits count)
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        if n_gone > 0 {
            // SAFETY: glibc's `malloc_trim` only gives free memory back
            unsafe {
                libc::malloc_trim(0);
            }
        }
        self.collect_at = self.made.mark() + (self.made.alive() as u64 * collect_every() / 100).max(COLLECT_MIN);
        if report_on() {
            eprintln!(
                "COLLECT {}{nodes} nodes, {n_gone} structs forgotten, {} alive after, {} ms",
                if young { "(young) " } else { "" },
                self.made.alive(),
                t0.elapsed().as_millis()
            );
        }
    }
}


/// The collector before its graph was kept by numbers (`GRAPH_COLLECT_OLD=1`), to compare.
mod old {
    use super::*;
    use super::super::eval::Ev;
/// A node of the graph of values: an `Rc` allocation, by what it holds.
#[derive(Clone, Copy)]
pub(super) enum NodeOld {
    Struct(*const StructV),
    Env(*const EnvNode),
    List(*const ListV),
    Gen(*const Gen),
    One(*const V),
    Many(*const Vec<V>),
    Rec(*const Vec<(String, V)>),
    Listed(*const ListedV),
    ListSet(*const ListSetV),
    Map(*const super::super::maps::MapV),
    Sect(*const super::super::sections::SectV),
    Seq(*const SeqV),
    Rule(*const RuleV),
    /// A use the value interpreter works out as a frame of slots (`interp.rs`).
    Frame(*const super::super::interp::UseFrame),
}

struct Info {
    node: NodeOld,
    /// How many `Rc`s hold it.
    strong: usize,
    /// How many of those are held by what was visited.
    inside: usize,
    /// Reached from a root.
    used: bool,
}

#[derive(Default)]
struct Graph {
    nodes: FastMap<usize, Info>,
    todo: Vec<usize>,
}

impl Graph {
    /// An edge to the `Rc` `rc`: counted once more as held inside.
    fn edge<T>(&mut self, rc: &Rc<T>, node: NodeOld) {
        let k = Rc::as_ptr(rc) as *const u8 as usize;
        match self.nodes.get_mut(&k) {
            Some(i) => i.inside += 1,
            None => {
                self.nodes.insert(k, Info { node, strong: Rc::strong_count(rc), inside: 1, used: false });
                self.todo.push(k);
            }
        }
    }

    fn value(&mut self, v: &V) {
        match v {
            V::Struct(s) => self.edge(s, NodeOld::Struct(Rc::as_ptr(s))),
            V::List(l) => self.edge(l, NodeOld::List(Rc::as_ptr(l))),
            V::Gen(g, _) => self.edge(g, NodeOld::Gen(Rc::as_ptr(g))),
            V::Res(_, x) | V::Guarded(_, x) | V::Cmp(_, x) | V::Held(x) => self.edge(x, NodeOld::One(Rc::as_ptr(x))),
            V::Choice(_, a, b) => {
                self.edge(a, NodeOld::One(Rc::as_ptr(a)));
                self.edge(b, NodeOld::One(Rc::as_ptr(b)));
            }
            V::Union(xs) | V::Inter(xs) => self.edge(xs, NodeOld::Many(Rc::as_ptr(xs))),
            V::Rec(fs) => self.edge(fs, NodeOld::Rec(Rc::as_ptr(fs))),
            V::Listed(l) => self.edge(l, NodeOld::Listed(Rc::as_ptr(l))),
            V::ListSet(l) => self.edge(l, NodeOld::ListSet(Rc::as_ptr(l))),
            V::Map(m) => self.edge(m, NodeOld::Map(Rc::as_ptr(m))),
            V::Sect(s) => self.edge(s, NodeOld::Sect(Rc::as_ptr(s))),
            V::Seq(s) => self.edge(s, NodeOld::Seq(Rc::as_ptr(s))),
            V::Never | V::Any | V::Val(_) | V::Ty(_) | V::Num(_) | V::Lazy(_) | V::Regex(_) => {}
        }
    }

    fn env(&mut self, e: &Env) {
        self.edge(e, NodeOld::Env(Rc::as_ptr(e)));
    }

    /// The edges out of `n`. With `weak_scopes`, the scopes of a struct that never reads them
    /// again (and of a walk worked out whole) are left out. A memo borrowed now (being changed
    /// by the work under way) is not looked into: what it holds is then held from outside.
    ///
    /// SAFETY (of the dereferences): every node was reached through an `Rc` from a struct held
    /// alive for the whole collection, and nothing is changed or let go of until it ends.
    fn edges(&mut self, n: NodeOld, weak_scopes: bool) {
        unsafe {
            match n {
                NodeOld::Struct(p) => {
                    let sv = &*p;
                    let weak = weak_scopes && reads_no_scope(sv);
                    for piece in &sv.pieces {
                        match piece {
                            Piece::Lit { env, .. } => {
                                if !weak {
                                    self.env(env);
                                }
                            }
                            Piece::Given { val, .. } => self.value(val),
                            Piece::Later { env, .. } => self.env(env),
                            Piece::Rule(r) => self.edge(r, NodeOld::Rule(Rc::as_ptr(r))),
                            Piece::Provided { .. } => {}
                        }
                    }
                    if let Ok(memo) = sv.memo.try_borrow() {
                        for s in memo.values() {
                            if let Slot::Done(x) = s {
                                self.value(x);
                            }
                        }
                    }
                    if let Ok(st) = sv.state.try_borrow() {
                        if let Some(Slot::Done(x)) = &*st {
                            self.value(x);
                        }
                    }
                    if let Ok(t) = sv.twin.try_borrow() {
                        if let Some(t) = &*t {
                            self.edge(t, NodeOld::Struct(Rc::as_ptr(t)));
                        }
                    }
                }
                NodeOld::Env(p) => {
                    let e = &*p;
                    match &e.frame {
                        Frame::Struct { this, .. } => self.edge(this, NodeOld::Struct(Rc::as_ptr(this))),
                        Frame::Slots { fr, .. } => self.edge(fr, NodeOld::Frame(Rc::as_ptr(fr))),
                        Frame::Local(m) => {
                            for v in m.values() {
                                self.value(v);
                            }
                        }
                        Frame::Member { of, .. } => self.edge(of, NodeOld::Struct(Rc::as_ptr(of))),
                        Frame::Narrowed(n) => {
                            for v in n.of.iter().chain([&n.value]) {
                                self.value(v);
                            }
                        }
                        Frame::File | Frame::Scope(_) | Frame::Library | Frame::Refined(_) => {}
                    }
                    if let Some(parent) = &e.parent {
                        self.env(parent);
                    }
                }
                NodeOld::List(p) => {
                    let l = &*p;
                    for x in &l.items {
                        self.value(x);
                    }
                    if let Some(t) = &l.tail {
                        self.value(t);
                    }
                }
                NodeOld::Gen(p) => {
                    let g = &*p;
                    if let Ok(memo) = g.memo.try_borrow() {
                        for x in memo.iter() {
                            self.value(x);
                        }
                    }
                    match &g.kind {
                        GenKind::For { env, source, .. } => {
                            if !(weak_scopes && g.ended.get() && !g.busy.get()) {
                                self.env(env);
                            }
                            self.value(source);
                        }
                        GenKind::Of { list } => self.edge(list, NodeOld::List(Rc::as_ptr(list))),
                        GenKind::Count { .. } | GenKind::Chars(_) => {}
                    }
                }
                NodeOld::One(p) => self.value(&*p),
                NodeOld::Many(p) => {
                    for x in (*p).iter() {
                        self.value(x);
                    }
                }
                NodeOld::Rec(p) => {
                    for (_, x) in (*p).iter() {
                        self.value(x);
                    }
                }
                NodeOld::Listed(p) => {
                    self.value(&(*p).list);
                    self.value(&(*p).members);
                }
                NodeOld::ListSet(p) => {
                    self.value(&(*p).source);
                    self.value(&(*p).member);
                }
                NodeOld::Map(p) => {
                    let m = &*p;
                    self.value(&m.key);
                    self.value(&m.value);
                    for (_, x) in &m.known {
                        self.value(x);
                    }
                }
                NodeOld::Sect(p) => self.env(&(*p).env),
                NodeOld::Seq(p) => {
                    for part in &(*p).parts {
                        match part {
                            SeqPart::One(x) | SeqPart::Many(x) => self.value(x),
                            SeqPart::Rep { group, count } => {
                                self.value(group);
                                self.value(count);
                            }
                        }
                    }
                }
                NodeOld::Rule(p) => {
                    self.env(&(*p).env);
                    self.value(&(*p).names);
                }
                NodeOld::Frame(p) => {
                    let fr = &*p;
                    self.edge(&fr.d, NodeOld::Struct(Rc::as_ptr(&fr.d)));
                    if let Ok(sv) = fr.sv.try_borrow() {
                        if let Some(s) = &*sv {
                            self.edge(s, NodeOld::Struct(Rc::as_ptr(s)));
                        }
                    }
                    // (with `weak_scopes`, a frame whose every field is worked out reads its
                    // scope no more, as a struct's: `reads_no_scope`)
                    let mut all_done = true;
                    match fr.slots.try_borrow() {
                        Ok(slots) => {
                            for s in slots.iter() {
                                match s {
                                    super::super::interp::FSlot::Done(v) => self.value(v),
                                    super::super::interp::FSlot::Failed(_) => {}
                                    _ => all_done = false,
                                }
                            }
                        }
                        Err(_) => all_done = false,
                    }
                    if !(weak_scopes && all_done) {
                        if let Piece::Lit { env, .. } = &fr.braces {
                            self.env(env);
                        }
                    }
                }
            }
        }
    }
}


    impl Ev {
    pub(crate) fn collect_now_old(&mut self) {
        let t0 = std::time::Instant::now();
        let all = self.made.hold_alive();
        let mut g = Graph::default();
        g.nodes.reserve(self.collect_nodes.max(all.len()));
        // every struct alive is a node, held once more by `all`
        for sv in &all {
            let k = Rc::as_ptr(sv) as usize;
            g.nodes.insert(k, Info { node: NodeOld::Struct(Rc::as_ptr(sv)), strong: Rc::strong_count(sv) - 1, inside: 0, used: false });
            g.todo.push(k);
        }
        while let Some(k) = g.todo.pop() {
            let n = g.nodes[&k].node;
            g.edges(n, false);
        }
        // the roots: held more often than what was visited holds them
        let roots: Vec<usize> = g.nodes.iter().filter(|(_, i)| i.strong > i.inside).map(|(k, _)| *k).collect();
        // what the roots reach, scopes nothing reads again left out
        let mut reach = Graph::default();
        let mut stack = roots;
        while let Some(k) = stack.pop() {
            let Some(info) = g.nodes.get_mut(&k) else { continue };
            if info.used {
                continue;
            }
            info.used = true;
            let n = info.node;
            reach.todo.clear();
            reach.nodes.clear();
            reach.edges(n, true);
            stack.extend(reach.nodes.keys().copied());
        }
        let gone: Vec<Rc<StructV>> =
            all.iter().filter(|sv| !g.nodes.get(&(Rc::as_ptr(sv) as usize)).is_some_and(|i| i.used)).cloned().collect();
        // the frames of slots nothing in use reaches let go of what their slots hold (as a
        // struct's memo is emptied: worked out again if read)
        // SAFETY: each was reached through an `Rc` held by a struct of `all`, alive until `all`
        // is let go of; each is held here by an `Rc` of its own before that
        let frames: Vec<Rc<super::super::interp::UseFrame>> = g
            .nodes
            .values()
            .filter_map(|i| match i.node {
                NodeOld::Frame(p) if !i.used => unsafe {
                    Rc::increment_strong_count(p);
                    Some(Rc::from_raw(p))
                },
                _ => None,
            })
            .collect();
        let (nodes, n_gone) = (g.nodes.len(), gone.len());
        self.collect_nodes = nodes;
        drop(g);
        drop(all);
        forget_some(gone);
        for fr in &frames {
            fr.forget();
        }
        drop(frames);
        // (what was let go of is given back to the system, which is what the memory guard
        // and the system's own limits count)
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        if n_gone > 0 {
            // SAFETY: glibc's `malloc_trim` only gives free memory back
            unsafe {
                libc::malloc_trim(0);
            }
        }
        self.collect_at = self.made.mark() + (self.made.alive() as u64 * collect_every() / 100).max(COLLECT_MIN);
        if report_on() {
            eprintln!(
                "COLLECT {nodes} nodes, {n_gone} structs forgotten, {} alive after, {} ms",
                self.made.alive(),
                t0.elapsed().as_millis()
            );
        }
    }

    }
}

/// One collection in this many looks at every struct alive; the others at those made since the
/// last collection (`GRAPH_COLLECT_YOUNG=0`: every one looks at all, to compare).
const COLLECT_FULL: u32 = 4;

fn young_on() -> bool {
    thread_local!(static ON: bool = std::env::var("GRAPH_COLLECT_YOUNG").map_or(true, |v| v != "0"));
    ON.with(|b| *b)
}

/// How many structs are made, at least, between two collections.
pub(crate) const COLLECT_MIN: u64 = 50_000;

/// How many structs are made between two collections, in hundredths of those alive after the
/// last (`GRAPH_COLLECT_EVERY`, to measure): four times as many by default. (What a collection
/// lets go of is what cycles hold, a small part of what is made: the rest goes as it is let
/// go of. Collecting as often as there were structs alive cost a sixth of the parser's time
/// and lowered its peak by nothing: IMPLEMENTATION_LOG, "parser-speed-2".)
fn collect_every() -> u64 {
    thread_local!(static EVERY: u64 = std::env::var("GRAPH_COLLECT_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(400));
    EVERY.with(|n| *n)
}

/// (`GRAPH_COLLECT_OLD=1`: the collector before its graph was kept by numbers, to compare)
fn collect_old() -> bool {
    thread_local!(static ON: bool = std::env::var("GRAPH_COLLECT_OLD").is_ok_and(|v| v == "1"));
    ON.with(|b| *b)
}

/// Whether the collector runs (`GRAPH_COLLECT=0` turns it off, to compare).
fn collect_on() -> bool {
    thread_local!(static ON: bool = std::env::var("GRAPH_COLLECT").map_or(true, |v| v != "0"));
    ON.with(|b| *b)
}

/// Empties the memos of `gone` (as `forget`), but for any being looked at now (a memo borrowed)
/// or worked out (a slot being worked out).
fn forget_some(gone: Vec<Rc<StructV>>) {
    let mut taken = Vec::with_capacity(gone.len());
    for sv in &gone {
        let (Ok(mut memo), Ok(mut state), Ok(mut twin)) = (sv.memo.try_borrow_mut(), sv.state.try_borrow_mut(), sv.twin.try_borrow_mut()) else {
            continue;
        };
        if matches!(&*state, Some(Slot::Busy)) || memo.values().any(|s| matches!(s, Slot::Busy)) {
            continue;
        }
        sv.forgotten.set(true);
        // (a field whose value is plain data, texts and numbers and lists of them, holds no
        // struct and no scope, so no cycle: it is kept, and a struct read again after being
        // forgotten does not work it out again from scopes that were forgotten too, a lexer's
        // `cs` back to the start of its text)
        let mut dropped = Vec::new();
        memo.retain(|_, s| {
            if matches!(s, Slot::Done(v) if plain_data(v)) {
                true
            } else {
                dropped.push(std::mem::replace(s, Slot::Busy));
                false
            }
        });
        taken.push((dropped, state.take(), twin.take()));
        sv.keyed.set(false);
    }
    drop(taken);
    let mut gone = gone;
    while let Some(sv) = gone.pop() {
        drop(sv);
    }
}

/// Whether `v` is data that holds no struct and no scope: a value of one piece, a number set,
/// the chars of a text or a range, or a list of values of one piece.
pub(crate) fn plain_data(v: &V) -> bool {
    let one = |x: &V| matches!(x, V::Val(_) | V::Num(_));
    match v {
        V::Val(_) | V::Num(_) | V::Never => true,
        V::List(l) => l.items.iter().all(one) && l.tail.as_ref().is_none_or(|t| one(t)),
        V::Gen(g, _) => match &g.kind {
            GenKind::Chars(_) | GenKind::Count { .. } => true,
            GenKind::Of { list } => list.items.iter().all(one) && list.tail.as_ref().is_none_or(|t| one(t)),
            GenKind::For { .. } => false,
        },
        _ => false,
    }
}

/// (`GRAPH_COLLECT_REPORT`: each collection said)
fn report_on() -> bool {
    thread_local!(static ON: bool = std::env::var("GRAPH_COLLECT_REPORT").is_ok());
    ON.with(|b| *b)
}
