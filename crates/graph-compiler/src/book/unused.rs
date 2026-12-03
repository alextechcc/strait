//! Names and fields the program defines and nothing reads (book, "When a program does not
//! build", Warnings). A warning, never an error: it points at a likely mistake, most often a
//! misspelt field added with `:` (`k: Room: { widht: 3 }`).
//!
//! What counts as read is what the program reads, as the evaluator sees it: a name looked up,
//! a field read with `.`, by its name in braces, by a pattern, by a walk (`for [k, v] in s`), or
//! shown. Nothing is decided from how a name is spelt.

use super::eval::Ev;
use super::val::{pieces_have, FastMap, FastSet, FxHasher, Lit, Piece, StructV, Sym, V};
use super::Error;
use graph_syntax::book as ast;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

#[derive(Default)]
pub struct Unused {
    /// (literal, field): a field some value made from that literal was read by the program.
    /// (by literal, then by name: noted at every read of a field by name, so looked up with
    /// the name kept once)
    pub reads: FastMap<usize, FastSet<Sym>>,
    /// For a literal on the right of `A: B`: how `A` is written, and its fields (a field of
    /// `A` written in `B` narrows it; any other is added).
    pub refines: HashMap<usize, (String, BTreeSet<String>)>,
    /// The literals on the right of a `:` whose left is a struct of an included file or of
    /// the library: their added fields are not measured.
    pub not_measured: FastSet<usize>,
    /// (literal, field): a field of the left of `A: B` that `B` gives (an input of `A`).
    pub given: FastSet<(usize, String)>,
    /// The literals written in the program's own file, as they were met.
    pub own: Vec<(Rc<Lit>, proc_macro2::Span)>,
    /// Their keys.
    pub own_keys: FastSet<usize>,
    /// The names Rust sees (`build.visible: true`): what Rust reads.
    pub exported: HashSet<String>,
    /// Whether the program's own file makes anything visible to Rust. What is read is
    /// measured from the names Rust sees; a file that makes nothing visible is a set of names
    /// to be asked about (a notebook, the REPL, a file to include), each of them there to be
    /// read from outside.
    pub has_exports: bool,
    /// The pairs of definitions `note_refine` noted already (a hash of the literals of each
    /// side, when each side is literals alone): what it notes of a pair is the same each time.
    pub refines_noted: FastSet<u64>,
}

/// The literals of a struct made of literals alone (nothing left to a copy, no given field),
/// hashed after `h`; `false` when it is made of anything else.
fn hash_lits(sv: &StructV, h: &mut FxHasher) -> bool {
    hash_pieces(&sv.pieces, h)
}

/// `hash_lits` of a struct of these pieces (`StructV::names_key`).
fn hash_pieces(pieces: &[Piece], h: &mut FxHasher) -> bool {
    use std::hash::Hasher;
    // (a given or provided field by its name: what is noted reads only the names)
    for p in pieces {
        match p {
            Piece::Lit { lit, skip, .. } if skip.is_empty() => h.write_usize(lit.key),
            Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => h.write_usize((name.id() as usize) << 1 | 1),
            _ => return false,
        }
    }
    h.write_usize(usize::MAX);
    true
}

/// The literals a field read of `v` reads from.
/// `f` of the literal `lit` noted as read.
fn read_noted(reads: &mut FastMap<usize, FastSet<Sym>>, lit: usize, f: Sym) {
    reads.entry(lit).or_default().insert(f);
}

/// The entries of `Ev::noted_cache`.
pub const NOTED_CACHE: usize = 512;

fn structs_in(v: &V, out: &mut smallvec::SmallVec<[Rc<StructV>; 2]>, depth: u32) {
    if depth > 8 {
        return;
    }
    match v {
        V::Struct(sv) => out.push(sv.clone()),
        V::Union(xs) => xs.iter().for_each(|x| structs_in(x, out, depth + 1)),
        V::Choice(_, a, b) => {
            structs_in(a, out, depth + 1);
            structs_in(b, out, depth + 1);
        }
        V::Guarded(_, x) | V::Res(_, x) => structs_in(x, out, depth + 1),
        _ => {}
    }
}

impl Ev {
    /// The names Rust sees (`build.visible`): what Rust reads.
    pub fn note_exports(&mut self, exports: &[super::settings::Visible]) {
        self.unused.exported.extend(exports.iter().map(|x| x.name.name.to_string()));
        self.unused.has_exports = !self.unused.exported.is_empty();
    }

    /// The program read the field `f` of `v`.
    pub fn note_read(&mut self, v: &V, f: &str) {
        let mut svs = smallvec::SmallVec::new();
        structs_in(v, &mut svs, 0);
        for sv in svs {
            self.note_read_of(&sv, f);
        }
    }

    /// The program read the field `f` of the struct `sv`.
    pub fn note_read_of(&mut self, sv: &Rc<StructV>, f: &str) {
        self.note_read_pieces(&sv.pieces, &[], Sym::of(f));
    }

    /// `note_read_of` a struct of the pieces `a` then `b`.
    pub fn note_read_pieces(&mut self, a: &[Piece], b: &[Piece], fs: Sym) {
        let f = fs.as_str();
        for p in a.iter().chain(b.iter()) {
            if let Piece::Lit { lit, skip, .. } = p {
                // (a read noted already, asked again: the most common, kept in a small table by
                // the literal and where the name is kept, the name checked; noting it again
                // would change nothing)
                let i = ((lit.key >> 3) ^ (fs.id() as usize).wrapping_mul(0x9e37_79b9)) % NOTED_CACHE;
                if matches!(&self.noted_cache[i], (k, Some(n)) if *k == lit.key && *n == fs) {
                    continue;
                }
                if lit.shape.slot(fs).is_some() && (skip.is_empty() || !skip.contains(f)) {
                    read_noted(&mut self.unused.reads, lit.key, fs);
                    self.noted_cache[i] = (lit.key, Some(fs));
                }
            }
        }
    }

    /// `v` is what a thing that handles events sends (its `send`: an event, `None`, or a list
    /// of them): the runtime reads each event's `to`, to know where it goes.
    pub fn note_sent(&mut self, v: &V) {
        match v {
            V::List(l) => {
                for x in l.items.iter().chain(l.tail.iter()) {
                    self.note_sent(x);
                }
            }
            V::Union(xs) => xs.iter().for_each(|x| self.note_sent(x)),
            V::Choice(_, a, b) => {
                self.note_sent(a);
                self.note_sent(b);
            }
            V::Guarded(_, x) | V::Res(_, x) => self.note_sent(x),
            other => self.note_read(other, "to"),
        }
    }

    /// The program read every field of `v` (a walk, a value shown).
    pub fn note_read_all(&mut self, v: &V) {
        let mut svs = smallvec::SmallVec::new();
        structs_in(v, &mut svs, 0);
        for sv in svs {
            for p in &sv.pieces {
                if let Piece::Lit { lit, skip, .. } = p {
                    for &f in lit.shape.names.iter() {
                        if skip.is_empty() || !skip.contains(f.as_str()) {
                            read_noted(&mut self.unused.reads, lit.key, f);
                        }
                    }
                }
            }
        }
    }

    /// `A: B` with both sides structs: which of `B`'s fields narrow `A`'s, and which of
    /// `A`'s fields `B` gives.
    pub fn note_refine(&mut self, left: &str, a: &Rc<StructV>, b: &Rc<StructV>) {
        self.note_refine_pieces(left, a, &b.pieces)
    }

    /// `note_refine` where the right is a struct of the pieces `b` (braces met with a
    /// definition as they are made, `make_struct`).
    pub fn note_refine_pieces(&mut self, left: &str, a: &Rc<StructV>, b: &[Piece]) {
        // (a pair of definitions met again: noted already)
        let mut h = FxHasher::default();
        if hash_lits(a, &mut h) && hash_pieces(b, &mut h) && !self.unused.refines_noted.insert(std::hash::Hasher::finish(&h)) {
            return;
        }
        let fa = a.fields();
        // a struct of an included file or the library: what it does with a field added to
        // it (an element walks its attributes, the page's runtime reads a component's `key`)
        // is seen only where it runs, so an added field is not measured
        let own = |ev: &Ev, sv: &Rc<StructV>| {
            sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if ev.unused.own_keys.contains(&lit.key)))
        };
        let measured = own(self, a);
        for p in b {
            if let Piece::Lit { lit, .. } = p {
                if !measured {
                    self.unused.not_measured.insert(lit.key);
                }
                let e = self
                    .unused
                    .refines
                    .entry(lit.key)
                    .or_insert_with(|| (left.to_string(), BTreeSet::new()));
                for f in &fa {
                    if !e.1.contains(f) {
                        e.1.insert(f.clone());
                    }
                }
            }
        }
        for p in &a.pieces {
            if let Piece::Lit { lit, .. } = p {
                for f in lit.written.iter().filter(|f| pieces_have(b, Sym::of(f))) {
                    self.unused.given.insert((lit.key, f.clone()));
                }
            }
        }
    }

    /// The warnings: each field added with `:` to a struct of the program's own file that
    /// nothing reads, in a file that makes something visible to Rust.
    pub fn unused_warnings(&self) -> Vec<Error> {
        let u = &self.unused;
        let mut out = Vec::new();
        // a file that makes nothing visible is a set of names to be asked about (a notebook, the
        // REPL, a library to include): any of its names, and any field of them, may be read
        // from outside, so nothing is measured
        if !u.has_exports {
            return out;
        }
        // the literals inside each top-level name's statements, and the names Rust reads
        let mut owner: HashMap<usize, usize> = HashMap::new();
        // (a top-level name nothing reads is not measured: every file is also a notebook,
        // whose names are shown or asked about where the compiler does not see it)
        for (i, d) in self.defs.iter().enumerate().take(self.n_user) {
            if d.scope != 0 || d.lib {
                continue;
            }
            for s in &d.sources {
                let (super::eval::Source::Stmt(st) | super::eval::Source::Pat(st)) = s;
                st.each_expr(&mut |e: &ast::Expr| {
                    if matches!(e.kind, ast::ExprKind::Struct { .. }) {
                        owner.insert(e as *const ast::Expr as usize, i);
                    }
                });
            }
        }
        let mut seen: HashSet<(usize, String)> = HashSet::new();
        for (lit, _) in &u.own {
            let def = owner.get(&lit.key).copied();
            // a literal of a name Rust reads: its fields are outputs
            if let Some(i) = def {
                if u.exported.contains(&self.defs[i].name) {
                    continue;
                }
            }
            // only a field added with `:` is measured: what else a value holds may be read
            // where the compiler does not see it (by Rust, by the page's runtime)
            let Some(added) = u.refines.get(&lit.key) else { continue };
            if u.not_measured.contains(&lit.key) {
                continue;
            }
            for st in &lit.stmts {
                let Some(n) = st.left.as_name() else { continue };
                let f = &n.name;
                let key = (lit.key, f.to_string());
                if u.reads.get(&lit.key).is_some_and(|r| r.contains(f)) || u.given.contains(&key) || !seen.insert(key) {
                    continue;
                }
                match Some(added) {
                    // a field of the left narrowed: the field is the left's
                    Some((_, fa)) if fa.contains(f.as_str()) => continue,
                    Some((left, fa)) => {
                        let names: Vec<String> = fa.iter().cloned().collect();
                        let mut w = Error::new(
                            "W-UNUSED",
                            n.span,
                            format!("`{f}` is added to {left}, and nothing reads it"),
                        )
                        .with_because(format!("{left} has no field `{f}`, so `:` adds one"));
                        // the nearest field of the left, else the nearest one these braces do
                        // not give that starts the same way (`widht` for `w`)
                        let written: BTreeSet<&String> = lit.written.iter().collect();
                        let open: Vec<String> =
                            names.iter().filter(|n| !written.contains(n)).cloned().collect();
                        let near = super::library::closest(f, &names).map(str::to_string).or_else(|| {
                            open.iter()
                                .filter(|n| n.chars().next() == f.chars().next())
                                .min_by_key(|n| distance(f, n))
                                .cloned()
                        });
                        if let Some(c) = near {
                            w = w.with_help(format!("did you mean `{c}`?"));
                        }
                        out.push(w);
                    }
                    None => {}
                }
            }
        }
        out.sort_by_key(|w| (w.line(), w.column()));
        out
    }
}

/// How many letters must change to turn `a` into `b`.
pub(crate) fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cur = row[j];
            row[j] = (row[j] + 1).min(row[j - 1] + 1).min(prev + usize::from(a[i - 1] != b[j - 1]));
            prev = cur;
        }
    }
    row[b.len()]
}
