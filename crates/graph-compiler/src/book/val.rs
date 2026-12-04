//! What the evaluator knows about a name: a set, which may be one value (known), a value not
//! known yet (wide, with a residual term), or a set of many values (a type).
//!
//! Book section 1: "Every name stands for a set of values it could be." The forms below are the
//! ways the evaluator keeps such a set. Scalars that are known are kept as the old pipeline's
//! `Value`s (`Num`, `F64`, `F32`, `Str`, `Tag`), so that the residual layer (`Term::Const`) and
//! the code generator can take them as they are. A value not known while compiling is kept as
//! a residual term (`Cx::term`) together with the set it is known to be in.

use crate::value::{Desc, TermId, Value};
use graph_syntax::book as ast;
pub use graph_syntax::book::Sym;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// A set, as the evaluator keeps it.
#[derive(Clone)]
pub enum V {
    /// The set with nothing in it.
    Never,
    /// `_`: anything.
    Any,
    /// One known scalar: a number, a float, a text, a Bool or a tag.
    Val(Value),
    /// A set of scalars written by a descriptor: `Desc::Range` (exact numbers), `Desc::F64`,
    /// `Desc::F32` or `Desc::Str`. Nothing else is kept here.
    Ty(Rc<Desc>),
    /// A set of exact numbers that is not one interval of every number or of every whole
    /// number (those are `Ty(Desc::Range)`, which the residual layer reads): open ends,
    /// several intervals, a step (`% 2 == 0`). One canonical form, shared (`numset.rs`).
    Num(Rc<super::numset::NumSet>),
    /// `> x`, `== x`, …: everything that compares so with `x`.
    Cmp(ast::Compare, Rc<V>),
    /// A test with its subject left out: `% 2 == 0`, `.len <= 80` (`sections.rs`).
    Sect(Rc<super::sections::SectV>),
    /// A value not known when compiling: its residual term and the set it is known to be in.
    Res(TermId, Rc<V>),
    /// A struct: values by name.
    Struct(Rc<StructV>),
    /// A list kept as its members side by side.
    List(Rc<ListV>),
    /// Every struct that has these fields, each in its set (a struct pattern of `match`).
    Rec(Rc<Vec<(String, V)>>),
    /// What is in either.
    Union(Rc<Vec<V>>),
    /// What is in all of these (kept apart when they cannot be merged into one form).
    Inter(Rc<Vec<V>>),
    /// A run-time choice: the first value when the Bool term holds, else the second.
    Choice(TermId, Rc<V>, Rc<V>),
    /// The value when the Bool term holds, and nothing otherwise.
    Guarded(TermId, Rc<V>),
    /// A name of the file not worked out yet: a set that mentions itself (section 8).
    Lazy(usize),
    /// A list worked out a member at a time (section 8: a list that reads itself by
    /// position), seen from the given position on.
    Gen(Rc<Gen>, usize),
    /// A set of lists made by walking a set of lists (section 7, "Walking a set of lists"):
    /// every list as long as one in `source`, each member in `member`.
    ListSet(Rc<ListSetV>),
    /// `r"…"`: the texts a regex matches, the whole text (section 2).
    Regex(Rc<super::regex::RegexV>),
    /// `in xs` for a list that ends (section 8): a set that can be listed. As a set it is
    /// `members`; `for` walks it and `len` counts it from `list`.
    Listed(Rc<ListedV>),
    /// A map whose field names arrive while the program runs (section 10).
    Map(Rc<super::maps::MapV>),
    /// A set of lists written with parts in turn (`[Header, ..[Int32; _], Checksum]`) or with
    /// a group written out a number of times not known (`[Int32, Str; _]`), section 4. The
    /// compiler reasons about it as an automaton (`auto.rs`).
    Seq(Rc<SeqV>),
    /// A set held as one value (`== S` for a set `S`, OPEN_QUESTIONS 1 (a)): what a field or
    /// a list member written `== Rational` holds. It is one value, so a struct holding it is
    /// one struct; a read of it (a name, a field, a member) is the set itself.
    Held(Rc<V>),
    /// `s.fields`: the struct's fields seen as entries (OPEN_QUESTIONS 159), keyed by their
    /// names, leaving out what every struct has (`self`, `fields`). `s.fields[k]` reads the
    /// field `k` names, and `for [k, v] in s.fields` walks them (`entries.rs`).
    Fields(Rc<StructV>),
}

impl V {
    /// A set of exact numbers as the evaluator keeps it: nothing, one value, one interval
    /// of every number or of every whole number (`Ty(Desc::Range)`), or else `Num`. Each set
    /// has one such form.
    pub fn nums(ns: super::numset::NumSet) -> V {
        use std::ops::Bound;
        if ns.is_empty() {
            return V::Never;
        }
        if let Some(x) = ns.single() {
            return V::Val(Value::Num(std::rc::Rc::new(x.clone())));
        }
        if let Some((l, h, whole)) = ns.one_interval() {
            let end = |b: &Bound<crate::value::Rat>| match b {
                Bound::Included(x) => Some(Some(x.clone())),
                Bound::Unbounded => Some(None),
                Bound::Excluded(_) => None,
            };
            if let (Some(lo), Some(hi)) = (end(l), end(h)) {
                return V::Ty(crate::value::range(lo, hi, whole));
            }
        }
        V::Num(super::numset::intern(ns))
    }
    /// A range as the residual layer writes it (closed ends), in the form `nums` gives.
    pub fn range(lo: Option<crate::value::Rat>, hi: Option<crate::value::Rat>, whole: bool) -> V {
        V::nums(super::numset::NumSet::range(lo, hi, whole))
    }
    pub fn is_never(&self) -> bool {
        matches!(self, V::Never)
    }
    /// Whether this is the id `tag` (a `V::Val` of one id, as `None`).
    pub fn is_val_of(&self, tag: &V) -> bool {
        matches!((self, tag), (V::Val(a), V::Val(b)) if a.same_tag(b))
    }
    pub fn bool_val(&self) -> Option<bool> {
        match self {
            V::Val(Value::Tag(t, None)) if t.id == 0 => Some(true),
            V::Val(Value::Tag(t, None)) if t.id == 1 => Some(false),
            _ => None,
        }
    }
    pub fn union(alts: Vec<V>) -> V {
        let mut out: Vec<V> = Vec::new();
        for a in alts {
            match a {
                V::Never => {}
                V::Union(xs) => out.extend(xs.iter().cloned()),
                other => out.push(other),
            }
        }
        // sets of exact numbers with a set among them (not only values): one canonical set
        // where it can be kept so (`numset.rs`): `Int8 | Int16` is `Int16`
        if out.iter().any(|a| matches!(a, V::Ty(d) if matches!(**d, crate::value::Desc::Range { .. })) || matches!(a, V::Num(_))) {
            let mut acc = super::numset::NumSet::empty();
            let mut rest: Vec<V> = Vec::new();
            for a in out {
                let part = match &a {
                    V::Val(Value::Num(_)) | V::Num(_) => super::sets::exact_part(&a),
                    V::Ty(d) if matches!(**d, crate::value::Desc::Range { .. }) => {
                        super::sets::exact_part(&a)
                    }
                    _ => None,
                };
                match part.and_then(|p| acc.join(&p).map(|j| (p, j))) {
                    Some((_, j)) => acc = j,
                    None => rest.push(a),
                }
            }
            out = rest;
            if !acc.is_empty() {
                out.insert(0, V::nums(acc));
            }
        }
        // drop repeated known values (`same_value`): looked along while there are few, by
        // a table of the values once there are many (a set written as a long `a | b | …`,
        // whose every `|` is a union, met each new value with every one before)
        let mut kept: Vec<V> = Vec::with_capacity(out.len());
        let mut seen: Option<FastSet<UnionKey>> = None;
        for a in out {
            if let V::Val(x) = &a {
                match (&mut seen, union_key(x)) {
                    (Some(t), Some(k)) => {
                        if !t.insert(k) {
                            continue;
                        }
                    }
                    // (a value with no key is the same as no other, `same_value`)
                    (Some(_), None) => {}
                    (None, _) => {
                        if kept
                            .iter()
                            .any(|k| matches!(k, V::Val(y) if crate::book::ops::same_value(x, y)))
                        {
                            continue;
                        }
                        if kept.len() >= UNION_FEW {
                            let mut t: FastSet<UnionKey> = FastSet::default();
                            for k in kept.iter() {
                                if let V::Val(y) = k {
                                    if let Some(key) = union_key(y) {
                                        t.insert(key);
                                    }
                                }
                            }
                            if let Some(key) = union_key(x) {
                                t.insert(key);
                            }
                            seen = Some(t);
                        }
                    }
                }
            }
            if matches!(a, V::Any) {
                return V::Any;
            }
            kept.push(a);
        }
        match kept.len() {
            0 => V::Never,
            1 => kept.pop().unwrap(),
            _ => V::Union(Rc::new(kept)),
        }
    }
    pub fn inter(parts: Vec<V>) -> V {
        let mut out: Vec<V> = Vec::new();
        for p in parts {
            match p {
                V::Never => return V::Never,
                V::Any => {}
                V::Inter(xs) => out.extend(xs.iter().cloned()),
                other => out.push(other),
            }
        }
        match out.len() {
            0 => V::Any,
            1 => out.pop().unwrap(),
            _ => V::Inter(Rc::new(out)),
        }
    }
    /// Whether this is a value (one member, known or not) rather than a set of many.
    /// A set held as one value (`== S`): a value that is one value already (`1`, an id) is
    /// itself.
    pub fn held(self) -> V {
        match self {
            V::Val(_) | V::Held(_) => self,
            other => V::Held(std::rc::Rc::new(other)),
        }
    }

    /// The value as a read gives it: a set held as one value (`Held`) is the set itself.
    pub fn read(self) -> V {
        match self {
            V::Held(s) => (*s).clone(),
            other => other,
        }
    }

    pub fn is_value(&self) -> bool {
        match self {
            V::Val(_) | V::Res(..) | V::Choice(..) | V::Guarded(..) | V::Never => true,
            V::Struct(_) | V::Gen(..) | V::Map(_) | V::Held(_) => true,
            V::List(l) => match l.known.get() & 3 {
                1 => true,
                2 => false,
                _ => {
                    let x = l.items.iter().all(|i| i.is_value()) && l.tail.as_ref().is_none_or(|t| t.is_value());
                    l.known.set(l.known.get() | if x { 1 } else { 2 });
                    x
                }
            },
            _ => false,
        }
    }
}

/// A list kept as a vector: the members written, then (when there is one) the list after them.
/// The language sees `{ len: 0 } | { first, rest, len }`; this is only how it is kept.
/// A list produced a member at a time (a list that reads itself) can be added as another
/// form of `tail`.
pub struct ListV {
    pub items: Vec<V>,
    /// The list after `items`: another list value, or a set of lists (`..Ints`).
    pub tail: Option<V>,
    /// What is known of it once asked, as bits: whether it is one value (`V::is_value`: 1 yes,
    /// 2 no, neither not asked), and (4) that it has a value for good (`strict.rs`,
    /// `value_state`). A list never changes, and a long one is asked often (each field and
    /// each struct that holds it).
    pub known: std::cell::Cell<u8>,
}

/// A list worked out a member at a time. The members worked out so far are kept, so each is
/// worked out once however often it is read.
pub struct Gen {
    pub kind: GenKind,
    /// Members worked out so far.
    pub memo: RefCell<Vec<V>>,
    /// The next position of the walked list to look at (for `GenKind::For`).
    pub cursor: Cell<usize>,
    /// The walked list has ended: `memo` is the whole list.
    pub ended: Cell<bool>,
    /// Being worked out (a list whose length needs itself does not end).
    pub busy: Cell<bool>,
    /// Whether working out a member read anything that follows from the event runtime's log
    /// (`vol.rs`).
    pub read_log: Cell<bool>,
    /// For `GenKind::For`: the set of the first `in` part's pattern `x: set`, once worked
    /// out (`for_first_member`): the same for every member.
    pub within: RefCell<Option<V>>,
}

pub enum GenKind {
    /// The members of a list kept side by side, seen from a position on without copying
    /// them (the `rest` of a long list).
    Of { list: Rc<ListV> },
    /// The whole numbers from `from` up, one at a time, stopping before `to`, or never when
    /// there is no `to` (a range walked in its order, section 4: `0..5`, `0..`).
    Count { from: crate::value::Rat, to: Option<crate::value::Rat> },
    /// The chars of a text, seen as a list: the text and two positions, with nothing laid
    /// out (`texts.rs`; DESIGN_TYPES §7, decided E).
    Chars(super::texts::CharsV),
    /// `[e for p in xs for …]` whose members are worked out as they are read.
    For {
        f: AstRef<ast::For>,
        env: Env,
        /// The list of the first `in` part.
        source: V,
    },
}

/// A node of the source tree, kept by address. The evaluator keeps every statement of the
/// program alive for as long as it lives (`Ev::defs`, `Ev::lits`), so the address stays good.
pub struct AstRef<T>(pub *const T);
impl<T> AstRef<T> {
    pub fn get(&self) -> &T {
        // SAFETY: the tree is owned by the evaluator for its whole life (see above)
        unsafe { &*self.0 }
    }
}
impl<T> Clone for AstRef<T> {
    fn clone(&self) -> Self {
        AstRef(self.0)
    }
}

/// A set made with `in` from a list that ends.
pub struct ListedV {
    /// The list it was made from (known, or a list that arrives while the program runs).
    pub list: V,
    /// The set: the members of the list (for a list not known when compiling, the set its
    /// members are in).
    pub members: V,
}

/// A set of lists made of parts, in turn (section 4).
pub struct SeqV {
    pub parts: Vec<SeqPart>,
}

#[derive(Clone)]
pub enum SeqPart {
    /// One member, in this set.
    One(V),
    /// `..s`: the members of some list in `s` (a set of lists, or one list), in turn.
    Many(V),
    /// `[group; count]`: the members of `group` (a list, or a set of lists) written out
    /// `count` times over; `count` is a set of whole numbers.
    Rep { group: V, count: V },
}

pub struct ListSetV {
    pub source: V,
    pub member: V,
    /// The name the walked set was written with (`List`), for writing the set out.
    pub source_name: Option<String>,
}

/// One struct literal of the source: its statements, conditions and copies.
pub struct Lit {
    /// Identity of the literal in the source (its address), used to see a struct that
    /// combines with itself.
    pub key: usize,
    /// Statements whose left is a pattern: `name: e`, or a pattern taking `e` apart.
    pub stmts: Vec<Rc<ast::Statement>>,
    /// Statements whose left is a condition.
    pub conds: Vec<Rc<ast::Statement>>,
    /// `..from`
    pub copies: Vec<ast::Expr>,
    /// `[key]: value`: the rules written in the braces.
    pub rules: Vec<Rc<ast::Rule>>,
    /// Statements about a member that is the struct itself (`self: X`, OPEN_QUESTIONS 149,
    /// `owners.rs`): each narrows the struct, as a piece of it read in the braces' scope.
    pub whole: Vec<Rc<ast::Statement>>,
    /// How many of `stmts` are written before the first of `whole`: the fields a statement
    /// about the struct itself gives (`fields[k for …]: v`, `self: X`) are where it is written
    /// (`events.rs`, `field_order`).
    pub whole_at: usize,
    /// The names its statements make.
    pub written: Rc<BTreeSet<String>>,
    pub line: usize,
    /// Whether it writes an `id` in the braces of a field (`strict.rs`, `writes_place_id`):
    /// 0 not asked yet, 1 no, 2 yes.
    pub place_id: std::cell::Cell<u8>,
    /// Its shape (DESIGN_OPTIMIZER §12, A and B): the names it writes, kept once, each with
    /// the statements about it, made with the literal.
    pub shape: Shape,
    /// `written`, kept once (shared with the braces' `Group` that has only these names).
    pub syms: Rc<SymSet>,
}

/// What a literal writes (`Lit::shape`): each name it writes once (`Sym`), in the order its
/// statements first write them (a name's slot), and for each, the statements of `stmts` about
/// it in the order they are written. Reading a field finds its slot by comparing names as
/// numbers and goes straight to its statements.
#[derive(Default)]
pub struct Shape {
    pub names: Vec<Sym>,
    pub about: Vec<smallvec::SmallVec<[u32; 2]>>,
    /// (a long literal's slots, by name: most literals write a few names, looked along)
    index: Option<FastMap<Sym, u32>>,
}

/// The most names a shape looks along before it keeps a table of its slots.
const SHAPE_FEW: usize = 12;

impl Shape {
    /// The shape of the statements `stmts` (each about the names its left makes).
    pub fn of(stmts: &[Rc<ast::Statement>]) -> Shape {
        let mut sh = Shape::default();
        for (i, st) in stmts.iter().enumerate() {
            let ast::Left::Pattern(p) = &st.left else { continue };
            for n in p.names() {
                let k = match sh.names.iter().position(|x| *x == n.name) {
                    Some(k) => k,
                    None => {
                        sh.names.push(n.name);
                        sh.about.push(smallvec::SmallVec::new());
                        sh.names.len() - 1
                    }
                };
                if sh.about[k].last() != Some(&(i as u32)) {
                    sh.about[k].push(i as u32);
                }
            }
        }
        if sh.names.len() > SHAPE_FEW {
            sh.index = Some(sh.names.iter().enumerate().map(|(k, n)| (*n, k as u32)).collect());
        }
        sh
    }
    /// The slot of the name `f`, when the literal writes it.
    #[inline]
    pub fn slot(&self, f: Sym) -> Option<usize> {
        match &self.index {
            Some(m) => m.get(&f).map(|k| *k as usize),
            None => self.names.iter().position(|x| *x == f),
        }
    }
    /// The statements about `f`, by their place in `stmts` (none when it writes no `f`).
    #[inline]
    pub fn about(&self, f: Sym) -> &[u32] {
        match self.slot(f) {
            Some(k) => &self.about[k],
            None => &[],
        }
    }
}

/// A set of names compared as kept once (`Sym`): a short list looked along, a hash table once
/// it is long.
#[derive(Default, Clone)]
pub struct SymSet {
    list: Vec<Sym>,
    map: Option<FastSet<Sym>>,
}

impl SymSet {
    pub fn of_names<'a>(names: impl IntoIterator<Item = &'a String>) -> SymSet {
        let mut s = SymSet::default();
        for n in names {
            s.insert(Sym::new(n));
        }
        s
    }
    /// The names, each once, in the order they were put in.
    pub fn iter(&self) -> impl Iterator<Item = Sym> + '_ {
        self.list.iter().copied()
    }
    #[inline]
    pub fn contains(&self, n: Sym) -> bool {
        match &self.map {
            Some(m) => m.contains(&n),
            None => self.list.contains(&n),
        }
    }
    pub fn insert(&mut self, n: Sym) -> bool {
        if self.contains(n) {
            return false;
        }
        self.list.push(n);
        match &mut self.map {
            Some(m) => {
                m.insert(n);
            }
            None if self.list.len() > SHAPE_FEW => self.map = Some(self.list.iter().copied().collect()),
            None => {}
        }
        true
    }
    pub fn len(&self) -> usize {
        self.list.len()
    }
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// The names of one scope of braces: those written, copied in, and those of the other pieces
/// of the same definition.
pub struct Group {
    /// (shared with the literal that wrote them while no other piece adds to them)
    /// Changed only through `set_names` and `add_name`, which keep `syms` the same names.
    pub names: RefCell<Rc<BTreeSet<String>>>,
    /// The same names, kept once (`Sym`): what a name read is looked for in (`meaning`).
    pub syms: RefCell<Rc<SymSet>>,
    /// The names that are names here only because `..` copied them (no piece writes them),
    /// each with the braces and the place of its `..` among their copies: read beside the copy
    /// where a name of the same spelling is outside the braces, they warn (`lint_copied_name`).
    pub copied: RefCell<BTreeMap<String, (Rc<Lit>, usize)>>,
    /// The members every struct has (`self`, `owners.rs`) that are not names of these braces:
    /// one written after `..` keeps its outer meaning in them (`{ ..self, … }`, OPEN_QUESTIONS
    /// 101).
    pub kept_out: RefCell<Vec<String>>,
    /// The braces these braces are a piece of, when they are what braces say of a member that
    /// is the struct itself (`self: f"…"`, `self[k: …]: …`, `owners.rs`): read inside those,
    /// with the same value (`push_struct`).
    pub around: RefCell<Option<Rc<Group>>>,
}

impl Default for Group {
    /// (no names, shared: every change to a group's names is a copy on write, `Rc::make_mut`,
    /// and most braces put their literal's names in at once)
    fn default() -> Group {
        thread_local!(static NONE: (Rc<BTreeSet<String>>, Rc<SymSet>) = (Rc::new(BTreeSet::new()), Rc::new(SymSet::default())));
        Group {
            names: RefCell::new(NONE.with(|n| n.0.clone())),
            syms: RefCell::new(NONE.with(|n| n.1.clone())),
            copied: RefCell::new(BTreeMap::new()),
            kept_out: RefCell::new(Vec::new()),
            around: RefCell::new(None),
        }
    }
}

impl Group {
    /// The braces' names are `names`, kept once as `syms` (shared with what wrote them).
    pub fn set_names(&self, names: Rc<BTreeSet<String>>, syms: Rc<SymSet>) {
        *self.names.borrow_mut() = names;
        *self.syms.borrow_mut() = syms;
    }
    /// `n` is one more name of the braces; whether it was not one already.
    pub fn add_name(&self, n: &str) -> bool {
        if self.names.borrow().contains(n) {
            return false;
        }
        Rc::make_mut(&mut self.names.borrow_mut()).insert(n.to_string());
        Rc::make_mut(&mut self.syms.borrow_mut()).insert(Sym::new(n));
        true
    }
    /// Whether `n` is a name of the braces.
    #[inline]
    pub fn has_name(&self, n: Sym) -> bool {
        self.syms.borrow().contains(n)
    }
}

/// One piece of a struct's definition.
#[derive(Clone)]
pub enum Piece {
    /// The statements of a literal, seen from `env` (the scope around the braces), with the
    /// fields in `skip` replaced by a copy (`..`) and so left out.
    Lit {
        lit: Rc<Lit>,
        skip: Rc<BTreeSet<String>>,
        env: Env,
        group: Rc<Group>,
        copied: bool,
    },
    /// A field whose value is already worked out (a given field copied from a value).
    Given { name: Sym, val: V },
    /// A field given as what is written for it (`b` of `a or b`, in the key of an operator's
    /// table), worked out in `env`, the scope it is written in, where it is read and not
    /// before (OPEN_QUESTIONS 151: nothing is worked out unless it is read). `open`: how many
    /// rules were being worked out at a set of keys where it was made (`Ev::rule_sets_open`),
    /// so that it is worked out as there: a rule that reads the field does not read itself
    /// when the field's own text reads the same rule (`n or (ys[i] or -1)`).
    Later { name: Sym, expr: AstRef<ast::Expr>, env: Env, open: usize },
    /// A field the library's provided part works out from the other fields of the same value
    /// (section 10: what cannot be said in the language, such as splitting a text).
    Provided {
        name: Sym,
        op: super::library::ProvidedOp,
    },
    /// A rule: `name[k: S]: T` with `S` a set of names that cannot be listed (`Str`,
    /// a regex). It writes no field; any field whose name is in `S` is also a `T`, read with
    /// `k` the field's name (section 7, "Rules").
    Rule(Rc<RuleV>),
}

pub struct RuleV {
    /// The keys it is about: the set its key pattern fits (`[k: S]`: `S`).
    pub names: V,
    /// The pattern between its brackets, which takes each key apart as an arm does.
    pub key: AstRef<ast::Pattern>,
    /// The name the pattern gives the whole key (`k` of `[k]` and `[k: S]`), when it is one
    /// that reads nothing around: the key is then that name alone, taken apart by nothing.
    /// Empty for any other pattern.
    pub name: String,
    /// What any such field is (`T` of `k: T`), worked out where it is read.
    pub value: AstRef<ast::Expr>,
    /// The scope around the braces.
    pub env: Env,
    /// Whether it is a rule over the struct's field names (`fields[k: S]: T` in braces,
    /// OPEN_QUESTIONS 159): what any field whose name is in `S` is. Otherwise it says what
    /// the struct's entries are, read with brackets (`name[k: S]: T`, `self[k: S]: T`).
    pub fields: bool,
    /// Where it is written, and the name of the definition that holds it, for errors.
    pub span: proc_macro2::Span,
    pub owner: Option<String>,
    /// The name the definition the rule is written in gives its value (`b` of `b & { … } &
    /// { k: Int & <= b.limit for k in … }`), as a scope of that one name: what the rule
    /// says is worked out with it the struct the field is read from.
    pub whole: Option<Rc<Group>>,
    /// Its members worked out, by the way they were read (`Ev::memo_prefix`) and key, each
    /// worked out once (`rules.rs`, `rule_at_kept`): a rule that reads its own members
    /// (`fib[n - 1]`) reads each of them once. Kept by the rule, not the struct: the copies
    /// and meets of a struct that hold the rule share it.
    pub kept: RefCell<FastMap<(u8, Value), Slot>>,
    /// The same for keys that are structs of one value (`power[{ base: 2, n: 10 }]`), by the
    /// struct made before with the same key (`twins.rs`). The key is held weakly, as a narrowed
    /// struct's memo lives as long as the struct: a member is kept while something else holds
    /// its key (a parser's steps, each read once, are let go of with their keys), and the
    /// address stays the key's while the entry is there.
    pub kept_structs: RefCell<FastMap<(u8, usize), (std::rc::Weak<StructV>, Slot)>>,
    /// Whether each field name asked about is one of its keys, and as which key
    /// (`rules.rs`, `rule_key_of_name`): decided once per name, since its keys do not change.
    pub keys_of_names: RefCell<FastMap<Rc<str>, Option<V>>>,
    /// Whether it is a recurrence with a fixed window (`postlude.folds`): its least key and
    /// how many members back it reads, asked once (`rules.rs`, `rule_fold`). Members read at
    /// a key are then worked out from the least key up, and only the window of those worked
    /// out on the way is kept.
    pub fold: RefCell<Option<Option<(crate::value::Rat, usize)>>>,
    /// Whether its key pattern reads a name of the braces it is written in (`self[i: Nat: <
    /// len]`, the library's `List`): its keys are then asked of each struct the braces make,
    /// where the key is taken apart (`rules.rs`, `rule_at`), and `names` is every key.
    pub key_reads_braces: bool,
    /// The answer the provided part gives the rule's member at a key (`library.rs`,
    /// `provided_rule`): set on the rules of a library definition the provided part answers
    /// (`format[{ text, with }]`, `same[{ a, b }]`), as a provided field is a field's.
    pub provided: std::cell::Cell<Option<super::library::ProvidedOp>>,
    /// For a key pattern that takes a struct apart into new names, one a field (`{ left: l,
    /// right: r }`), each name with its field, found once (`rules.rs`, `key_names`); `None`
    /// inside for any other pattern.
    pub key_layout: std::cell::OnceCell<Option<Vec<(String, String)>>>,
    /// The rule as a definition whose one field is what it writes (`interp.rs`, `irule_read`):
    /// its member at a struct key that writes the names its pattern makes is that field of the
    /// definition narrowed with the key's braces, worked out as any use is. Made once.
    pub as_use: std::cell::OnceCell<Option<(Rc<StructV>, Rc<graph_syntax::book::Name>)>>,
}

pub enum Slot {
    Busy,
    Done(V),
    /// Worked out, and found to be an error: kept as a value is, so asking again gives the
    /// same error without the work.
    /// (boxed: an error is much bigger than a value, and every memo entry is as big as the
    /// biggest slot)
    Failed(Box<super::Error>),
}

/// A memo key: the name of a field, kept once, and the char of the way it was read
/// (`Ev::memo_key`, `Ev::rust_prefix`; 0 for none: kept for every way). Compared as two numbers.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MKey {
    pub field: Sym,
    pub prefix: u8,
}

impl MKey {
    #[inline]
    pub fn new(prefix: u8, field: Sym) -> MKey {
        MKey { field, prefix }
    }
    /// The key kept for every way to read.
    #[inline]
    pub fn plain(field: Sym) -> MKey {
        MKey { field, prefix: 0 }
    }
    /// The key spelt `k`: a char below 8 then the name, or the name alone.
    pub fn from_text(k: &str) -> MKey {
        match k.as_bytes().first() {
            Some(&c) if c < 8 => MKey::new(c, Sym::of(&k[1..])),
            _ => MKey::plain(Sym::of(k)),
        }
    }
    /// The key as it is spelt: the char of the way it was read (if any), then the name.
    pub fn text(&self) -> std::borrow::Cow<'static, str> {
        if self.prefix == 0 {
            std::borrow::Cow::Borrowed(self.field.as_str())
        } else {
            std::borrow::Cow::Owned(format!("{}{}", self.prefix as char, self.field))
        }
    }
}

/// A struct's fields worked out, by their memo keys (`MKey`): a short vector while there are
/// few (most structs have a few fields: no hash table to make, and a look along a few keys,
/// each two numbers, is as quick as hashing one), a hash table once there are many.
#[derive(Default)]
pub struct Memo(MemoKind);

enum MemoKind {
    Few(Vec<(MKey, Slot)>),
    Many(FastMap<MKey, Slot>),
}

impl Default for MemoKind {
    fn default() -> Self {
        MemoKind::Few(Vec::new())
    }
}

/// The most entries a memo keeps as a vector.
const MEMO_FEW: usize = 24;

/// The entries of a memo, in no order.
pub enum MemoIter<'a> {
    Few(std::slice::Iter<'a, (MKey, Slot)>),
    Many(std::collections::hash_map::Iter<'a, MKey, Slot>),
}

impl<'a> Iterator for MemoIter<'a> {
    type Item = (&'a MKey, &'a Slot);
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            MemoIter::Few(i) => i.next().map(|(k, s)| (k, s)),
            MemoIter::Many(i) => i.next(),
        }
    }
}

impl Memo {
    /// The slot kept under the key spelt `k` (`MKey::from_text`).
    pub fn get(&self, k: &str) -> Option<&Slot> {
        self.get_key(MKey::from_text(k))
    }
    #[inline]
    pub fn get_key(&self, k: MKey) -> Option<&Slot> {
        match &self.0 {
            MemoKind::Few(v) => v.iter().find(|(x, _)| *x == k).map(|(_, s)| s),
            MemoKind::Many(m) => m.get(&k),
        }
    }
    /// The slot kept under the first of the keys `own` then `f`, `rust` then `f`, and `f`
    /// (`Ev::memo_key`, `Ev::rust_prefix`) that has one, and which of them that is: one look
    /// along the memo (`field_begin`).
    #[inline]
    pub fn get_first_spelt(&self, own: u8, rust: u8, f: Sym) -> Option<(&Slot, usize)> {
        let which = |x: &MKey| -> Option<usize> {
            if x.field != f {
                None
            } else if x.prefix == 0 {
                Some(2)
            } else if x.prefix == own {
                Some(0)
            } else if x.prefix == rust {
                Some(1)
            } else {
                None
            }
        };
        match &self.0 {
            MemoKind::Few(v) => {
                let mut best: Option<(&Slot, usize)> = None;
                for (x, s) in v.iter() {
                    if let Some(i) = which(x) {
                        if best.is_none_or(|(_, b)| i < b) {
                            best = Some((s, i));
                            if i == 0 {
                                break;
                            }
                        }
                    }
                }
                best
            }
            MemoKind::Many(m) => {
                if let Some(s) = m.get(&MKey::new(own, f)) {
                    return Some((s, 0));
                }
                if let Some(s) = m.get(&MKey::new(rust, f)) {
                    return Some((s, 1));
                }
                m.get(&MKey::plain(f)).map(|s| (s, 2))
            }
        }
    }
    /// Keeps `s` under `k`; what was kept under it before.
    pub fn insert(&mut self, k: MKey, s: Slot) -> Option<Slot> {
        match &mut self.0 {
            MemoKind::Few(v) => {
                if let Some(e) = v.iter_mut().find(|(x, _)| *x == k) {
                    return Some(std::mem::replace(&mut e.1, s));
                }
                if v.len() >= MEMO_FEW {
                    let mut m: FastMap<MKey, Slot> = v.drain(..).collect();
                    m.insert(k, s);
                    self.0 = MemoKind::Many(m);
                    return None;
                }
                v.push((k, s));
                None
            }
            MemoKind::Many(m) => m.insert(k, s),
        }
    }
    /// What was kept under the key spelt `k` (`MKey::from_text`), taken out.
    pub fn remove(&mut self, k: &str) -> Option<Slot> {
        self.remove_key(MKey::from_text(k))
    }
    pub fn remove_key(&mut self, k: MKey) -> Option<Slot> {
        match &mut self.0 {
            MemoKind::Few(v) => v.iter().position(|(x, _)| *x == k).map(|i| v.swap_remove(i).1),
            MemoKind::Many(m) => m.remove(&k),
        }
    }
    pub fn retain(&mut self, mut f: impl FnMut(&MKey, &mut Slot) -> bool) {
        match &mut self.0 {
            MemoKind::Few(v) => v.retain_mut(|(k, s)| f(k, s)),
            MemoKind::Many(m) => m.retain(|k, s| f(k, s)),
        }
    }
    pub fn len(&self) -> usize {
        match &self.0 {
            MemoKind::Few(v) => v.len(),
            MemoKind::Many(m) => m.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn iter(&self) -> MemoIter<'_> {
        match &self.0 {
            MemoKind::Few(v) => MemoIter::Few(v.iter()),
            MemoKind::Many(m) => MemoIter::Many(m.iter()),
        }
    }
    pub fn values(&self) -> impl Iterator<Item = &Slot> {
        self.iter().map(|(_, s)| s)
    }
}

thread_local! {
    /// The keys of struct memos (a field's name, after the char of the way it was read,
    /// `memo_key`), each kept once: a memo holds the shared key, not a text of its own.
    static KEYS: RefCell<FastSet<Rc<str>>> = RefCell::new(FastSet::default());
}

/// The shared memo key spelt `k`.
pub fn memo_key_of(k: &str) -> Rc<str> {
    KEYS.with(|m| {
        if let Some(x) = m.borrow().get(k) {
            return x.clone();
        }
        let x: Rc<str> = Rc::from(k);
        m.borrow_mut().insert(x.clone());
        x
    })
}

/// A fast hash for the evaluator's own maps, whose keys it makes itself (field names, the
/// keys of structs needed before): FxHash, as rustc uses. Std's SipHash guards against keys
/// chosen to collide, which these are not, and took a tenth of the time of a float worked
/// out from its written definition.
#[derive(Default, Clone, Copy)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    #[inline]
    fn add(&mut self, w: u64) {
        self.hash = (self.hash.rotate_left(5) ^ w).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl std::hash::Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut b = [0u8; 8];
            b[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(b));
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        // (the high bits are the best mixed: turned to the low ones, which pick the bucket,
        // so that keys that are addresses, all multiples of 8, are spread over every bucket)
        self.hash.rotate_left(26)
    }
}

/// A map hashed with [`FxHasher`].
pub type FastMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<FxHasher>>;

/// The names an arm, a `for` or a rule gives, by name (`Frame::Local`): read at every name
/// looked up through them, so hashed fast.
pub type Locals = FastMap<Sym, V>;
/// A set hashed with [`FxHasher`].
pub type FastSet<K> = std::collections::HashSet<K, std::hash::BuildHasherDefault<FxHasher>>;

/// Whether a struct of these pieces has the field `f` (`StructV::has_sym`).
#[inline]
pub fn pieces_have(pieces: &[Piece], f: Sym) -> bool {
    pieces.iter().any(|p| match p {
        Piece::Lit { lit, skip, .. } => lit.shape.slot(f).is_some() && (skip.is_empty() || !skip.contains(f.as_str())),
        Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => *name == f,
        Piece::Rule(_) => false,
    })
}

pub struct StructV {
    pub pieces: Vec<Piece>,
    /// The term that stands for this struct when it is a value not known when compiling.
    pub inst: Cell<Option<TermId>>,
    /// Fields worked out, by name (a fast hash: field names are short and many)
    pub memo: RefCell<Memo>,
    /// Whether the struct has a value (`strict.rs`): being worked out, or what was found.
    pub state: RefCell<Option<Slot>>,
    /// The value with the same definition and the same given values that was needed before
    /// this one, used in its place (`twins.rs`).
    pub twin: RefCell<Option<Rc<StructV>>>,
    /// Whether this value has been looked for among the values needed before (`twins.rs`).
    pub keyed: Cell<bool>,
    /// Whether it was found to have no key (`twins.rs`).
    pub keyless: Cell<bool>,
    /// Whether it was found to have a key (`twins.rs`): one value, a rule's key (`rules.rs`).
    pub has_key: Cell<bool>,
    /// Whether its memo was emptied by the collector (`collect.rs`): it is not used as the
    /// twin of a struct made later (whose fields it would work out again).
    pub forgotten: Cell<bool>,
    /// The `:`s this value was made by (`A: B`, section 3, "Combining"): which of its pieces
    /// came from `A` and which from `B`. A field `A` says something about may only be
    /// narrowed by `B`; that is checked where the field is worked out (`eval.rs`,
    /// `field_statements`).
    pub refines: RefCell<Vec<Refine>>,
    /// Where this value is (book, "Identity"): the statement whose value it is, the field of
    /// a placed struct it was read as, or, for a copy (`{ ..m, … }`), the place of what it
    /// copies, since copying moves no place. An `id[k]` written in its braces is unique to
    /// this place and `k`. Set the first time it is known; `None` until then.
    pub place: RefCell<Option<Rc<Place>>>,
    /// What only a program kept for a run of events keeps of a struct (`Rare`): none, in
    /// the plain way of working out values (a struct is smaller without it).
    pub rare: RefCell<Option<Box<Rare>>>,
}

/// What a struct keeps for the event runtime (`vol.rs`) and its twins there.
#[derive(Default)]
pub struct Rare {
    /// The fields its key holds the values of (`twins.rs`): what it was given.
    pub key_given: Vec<String>,
    /// The fields whose work read anything that follows from the event runtime's log
    /// (`vol.rs`), and whether working out `state` did.
    pub read_log: Option<std::collections::HashSet<String>>,
    pub state_read_log: bool,
    /// The fields whose own work read the event runtime's log itself (`vol.rs`, `twin_still`).
    pub root_fields: Option<Vec<String>>,
    /// The round of the event runtime's log it was kept for its twins in, and the last round
    /// it was found to be the value still (`vol.rs`, `twin_still`).
    pub kept_round: u64,
    pub still_round: u64,
}

impl StructV {
    /// What it keeps for the event runtime, made the first time it is written.
    pub fn rare_mut(&self) -> std::cell::RefMut<'_, Rare> {
        std::cell::RefMut::map(self.rare.borrow_mut(), |r| &mut **r.get_or_insert_with(Default::default))
    }
    /// A part of what it keeps for the event runtime (its default when nothing was kept).
    pub fn rare<T: Default>(&self, f: impl FnOnce(&Rare) -> T) -> T {
        self.rare.borrow().as_deref().map(f).unwrap_or_default()
    }
    pub fn key_given(&self) -> Vec<String> {
        self.rare(|r| r.key_given.clone())
    }
    pub fn state_read_log(&self) -> bool {
        self.rare(|r| r.state_read_log)
    }
    pub fn kept_round(&self) -> u64 {
        self.rare(|r| r.kept_round)
    }
    pub fn still_round(&self) -> u64 {
        self.rare(|r| r.still_round)
    }
    /// (a round of 0 on a struct that keeps nothing yet keeps nothing)
    pub fn set_kept_round(&self, n: u64) {
        if n != 0 || self.rare.borrow().is_some() {
            self.rare_mut().kept_round = n;
        }
    }
    pub fn set_still_round(&self, n: u64) {
        if n != 0 || self.rare.borrow().is_some() {
            self.rare_mut().still_round = n;
        }
    }
    pub fn read_log_has(&self, f: &str) -> bool {
        self.rare(|r| r.read_log.as_ref().is_some_and(|l| l.contains(f)))
    }
}

/// A place in the program, the root of the ids made there (book, "Identity"): one per
/// statement's value, per field of a placed struct, or per value with no place of its own
/// (a member of a list), told apart by `key`.
pub struct Place {
    pub key: u64,
    /// How it is shown: `shopping`, `app → todos`; `_` for a value with no name.
    pub name: String,
    /// Whether it is a thing's own place (`Ev::thing_place`), once asked: 0 not asked, 1 yes,
    /// 2 no.
    pub thing: Cell<u8>,
}

impl Place {
    /// Whether the place is named by its path from a statement (`eval.rs`, `new_place`: the
    /// same in every compile of the program), not one of a value with no place of its own.
    pub fn named(&self) -> bool {
        self.key & (1 << 63) != 0
    }
}

/// One `A: B` a struct value was made by: its pieces `start..mid` came from `A`, and
/// `mid..end` from `B`.
#[derive(Clone)]
pub struct Refine {
    pub start: usize,
    pub mid: usize,
    pub end: usize,
    /// `A` as the program writes it, for errors.
    pub left: Rc<str>,
    /// Where `A: B` is written.
    pub at: proc_macro2::Span,
    /// Whether `B` is braces written there (an error about a field is then at the field).
    pub braces: bool,
    /// `B` as the program writes it (`{ … }` for braces), for errors.
    pub right: Rc<str>,
}

/// The struct values one evaluator made, so that their memos can be emptied when it is
/// done: a memo can hold a value whose scope holds the struct again (a cycle of `Rc`s that
/// would never be freed).
/// (The record is let go of the values no longer alive each time it grows by a quarter: a `Weak` keeps
/// the memory of the value it points to, so a record of every value ever made, most of them
/// long gone, held as much memory as they did.)
#[derive(Default)]
pub struct Made(RefCell<Vec<(u64, std::rc::Weak<StructV>)>>, Cell<u64>, Cell<usize>);

impl Made {
    /// How many struct values made here are alive, after letting go of the record of
    /// those that are not (for the evaluator's budget, `eval::Budget`).
    pub fn alive(&self) -> usize {
        let mut v = self.0.borrow_mut();
        v.retain(|(_, w)| w.strong_count() > 0);
        v.len()
    }

    /// The struct values made here that are alive and not in `marked` (by address).
    pub fn unmarked(&self, marked: &std::collections::HashSet<usize>) -> Vec<Rc<StructV>> {
        let mut v = self.0.borrow_mut();
        v.retain(|(_, w)| w.strong_count() > 0);
        v.iter().filter_map(|(_, w)| w.upgrade()).filter(|s| !marked.contains(&(Rc::as_ptr(s) as usize))).collect()
    }

    /// How many struct values have been made here (alive or not) since the record was last
    /// let go of: cheap to ask.
    pub fn recorded(&self) -> usize {
        self.0.borrow().len()
    }

    /// Empties the memo of every struct value made here that is still alive, breaking the
    /// cycles through them, so that dropping the evaluator frees its values (and goes no
    /// deeper than the values themselves).
    ///
    /// A long chain of structs (each memo holding the next) is freed without going deep:
    /// every struct is held while the memos are emptied, and then let go newest first, so
    /// that none is freed from inside the freeing of another.
    pub fn forget_memos(&self) {
        let some = std::mem::take(&mut *self.0.borrow_mut());
        let alive: Vec<Rc<StructV>> = some.iter().filter_map(|(_, w)| w.upgrade()).collect();
        drop(some);
        forget(alive);
    }

    /// Every struct value made here that is alive, oldest first (held, so that what holds
    /// them can let go of them without freeing them, `Ev`'s `drop`).
    pub fn hold_alive(&self) -> Vec<Rc<StructV>> {
        self.0.borrow().iter().filter_map(|(_, w)| w.upgrade()).collect()
    }

    /// The struct values made here since `mark` that are alive, oldest first (held).
    pub fn hold_alive_since(&self, mark: u64) -> Vec<Rc<StructV>> {
        let v = self.0.borrow();
        let from = v.partition_point(|(n, _)| *n < mark);
        v[from..].iter().filter_map(|(_, w)| w.upgrade()).collect()
    }

    /// A mark: the struct values made after it are those `forget_since` empties.
    pub fn mark(&self) -> u64 {
        self.1.get()
    }

    /// Empties the memos of the struct values made since `mark` that are still alive, but
    /// for those `keep` says to keep: what was worked out for one request (a click on a
    /// page) and is held only by itself, through a cycle, is then freed. A value still held
    /// from outside works its fields out again when they are read: a memo only saves work.
    pub fn forget_since(&self, mark: u64, keep: impl Fn(&Rc<StructV>) -> bool) {
        let mut v = self.0.borrow_mut();
        v.retain(|(_, w)| w.strong_count() > 0);
        let alive: Vec<Rc<StructV>> = v
            .iter()
            .filter(|(n, _)| *n >= mark)
            .filter_map(|(_, w)| w.upgrade())
            .filter(|sv| !keep(sv))
            .collect();
        drop(v);
        forget(alive);
    }
}

/// Empties the memos of `alive`, then lets go of them newest first (see `forget_memos`).
pub fn forget(alive: Vec<Rc<StructV>>) {
    {
        let mut taken = Vec::with_capacity(alive.len());
        for sv in &alive {
            taken.push((
                std::mem::take(&mut *sv.memo.borrow_mut()),
                sv.state.borrow_mut().take(),
                sv.twin.borrow_mut().take(),
            ));
            if let Some(r) = sv.rare.borrow_mut().as_mut() {
                r.read_log = None;
                r.state_read_log = false;
                r.root_fields = None;
            }
        }
        drop(taken);
        let mut alive = alive;
        while let Some(sv) = alive.pop() {
            drop(sv);
        }
    }
}

/// What a struct held, let go of after it (`StructV`'s `drop`).
type Held = (Vec<Piece>, Memo, Option<Slot>, Option<Rc<StructV>>, Vec<V>);

thread_local! {
    /// What structs being let go of held, let go of one after another: a chain of structs each
    /// holding the one before (each step of a lexer is written inside the step before, and
    /// holds it through its scope) is freed in a loop, not a Rust frame a link.
    static LETTING_GO: (RefCell<Vec<Held>>, Cell<bool>) = const { (RefCell::new(Vec::new()), Cell::new(false)) };
}

impl Drop for StructV {
    fn drop(&mut self) {
        let held: Held = (
            std::mem::take(&mut self.pieces),
            std::mem::take(self.memo.get_mut()),
            self.state.get_mut().take(),
            self.twin.get_mut().take(),
            Vec::new(),
        );
        let_go(held);
    }
}

/// Lets go of what a struct, or a use worked out as a frame of slots (`interp.rs`), held: in
/// a loop with what the others being let go of held (`LETTING_GO`).
pub(crate) fn let_go_of(pieces: Vec<Piece>, values: Vec<V>) {
    let_go((pieces, Memo::default(), None, None, values));
}

fn let_go(held: Held) {
    {
        // (while the thread ends, what it held is let go of at once)
        let _ = LETTING_GO.try_with(|(queue, busy)| {
            queue.borrow_mut().push(held);
            if busy.replace(true) {
                return;
            }
            loop {
                let next = queue.borrow_mut().pop();
                match next {
                    Some(x) => drop(x),
                    None => break,
                }
            }
            busy.set(false);
        });
    }
}

impl StructV {
    pub fn new(mut pieces: Vec<Piece>, inst: Option<TermId>, made: &Made) -> Rc<StructV> {
        // (a struct lives as long as what it was made into: its pieces as many as they are)
        if pieces.capacity() > pieces.len() {
            pieces.shrink_to_fit();
        }
        let sv = Rc::new(StructV {
            pieces,
            inst: Cell::new(inst),
            memo: RefCell::new(Memo::default()),
            state: RefCell::new(None),
            twin: RefCell::new(None),
            keyed: Cell::new(false),
            keyless: Cell::new(false),
            has_key: Cell::new(false),
            forgotten: Cell::new(false),
            refines: RefCell::new(Vec::new()),
            place: RefCell::new(None),
            rare: RefCell::new(None),
        });
        let n = made.1.get();
        made.1.set(n + 1);
        let mut rec = made.0.borrow_mut();
        rec.push((n, Rc::downgrade(&sv)));
        // (let go of the record of the values gone once it grew by a quarter: a `Weak` keeps
        // the memory of its value, and each value gone is a struct's worth held for nothing)
        if rec.len() >= made.2.get().max(1 << 14) {
            rec.retain(|(_, w)| w.strong_count() > 0);
            made.2.set(rec.len() + rec.len() / 4);
        }
        drop(rec);
        sv
    }
    /// The fields this struct is known to have.
    pub fn fields(&self) -> BTreeSet<String> {
        self.fields_now()
    }
    /// What the names this struct has follow from, when they follow from its pieces alone:
    /// each literal (with nothing left to a copy) by its key, each given or provided field by
    /// its name (its number, made odd, so never a literal's address). Two structs of the
    /// same shape have the same fields (`Ev::struct_fields`, `refined_env`, `note_refine`).
    pub fn names_key(&self) -> Option<smallvec::SmallVec<[usize; 4]>> {
        let mut key = smallvec::SmallVec::with_capacity(self.pieces.len());
        for p in &self.pieces {
            match p {
                Piece::Lit { lit, skip, .. } if skip.is_empty() => key.push(lit.key),
                Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => {
                    key.push((name.id() as usize) << 1 | 1)
                }
                _ => return None,
            }
        }
        Some(key)
    }
    fn fields_now(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for p in &self.pieces {
            match p {
                Piece::Lit { lit, skip, .. } => {
                    for n in lit.written.iter() {
                        if !skip.contains(n) {
                            out.insert(n.clone());
                        }
                    }
                }
                Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => {
                    out.insert(name.to_string());
                }
                Piece::Rule(_) => {}
            }
        }
        out
    }
    /// Whether `f` is the one field this struct is known to have.
    pub fn only_field(&self, f: &str) -> bool {
        let fs = Sym::of(f);
        self.has_sym(fs)
            && self.pieces.iter().all(|p| match p {
                Piece::Lit { lit, skip, .. } => lit.shape.names.iter().all(|n| *n == fs || (!skip.is_empty() && skip.contains(n.as_str()))),
                Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => name == f,
                Piece::Rule(_) => true,
            })
    }
    pub fn has(&self, f: &str) -> bool {
        self.has_sym(Sym::of(f))
    }
    /// Whether the struct has the field `f` (its pieces' shapes, names compared as kept once).
    #[inline]
    pub fn has_sym(&self, f: Sym) -> bool {
        pieces_have(&self.pieces, f)
    }
    /// The same definition, as a new value (nothing worked out yet).
    /// It is at the same place (book, "Identity"): a statement's value read by another
    /// statement is a new value of it, and its ids are the statement's.
    pub fn fresh(&self, made: &Made) -> Rc<StructV> {
        let sv = StructV::new(self.pieces.clone(), None, made);
        *sv.place.borrow_mut() = self.place.borrow().clone();
        sv
    }
    /// The literals the definition is made of, for telling definitions apart.
    pub fn lit_keys(&self) -> Vec<usize> {
        let mut ks: Vec<usize> = self
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Lit { lit, .. } => Some(lit.key),
                _ => None,
            })
            .collect();
        ks.sort();
        ks.dedup();
        ks
    }
}

/// A scope (book section 3, "Where a name is looked for").
pub enum Frame {
    /// The file: its names are the program's definitions.
    File,
    /// The scope of an included file (section 3): its names are its own definitions and
    /// those of the files it includes, never those of the file that includes it.
    Scope(usize),
    /// The library's own scope (`prelude.graph`): its names are the library's definitions,
    /// and the program's names are not seen, so a program cannot change what the library
    /// means by defining a name of the same spelling.
    Library,
    /// The braces of a struct: its names are the fields of `this`.
    Struct { group: Rc<Group>, this: Rc<StructV> },
    /// The braces of a use of a definition the value interpreter works out as a frame of
    /// slots (`interp.rs`, `UseFrame`): its names are the fields of the use, as `Struct`'s are
    /// of `this`; the use is a `StructV` only once something needs it as one
    /// (`Ev::frame_struct`).
    Slots { group: Rc<Group>, fr: Rc<super::interp::UseFrame> },
    /// Just outside the braces `B` of `A: B`: the fields of `A`, which are names inside `B`
    /// as its own fields are (section 3, "Combining"). Each is the field of the value the
    /// braces describe, the `this` of the `Struct` frame just inside this one.
    Refined(Rc<BTreeSet<String>>),
    /// A `match` arm: the names its pattern makes.
    Local(Locals),
    /// A name a `for` over a struct gives a member's value (`v` of `for [k, v] in s`): the
    /// field `field` of `of`, worked out when the name is read (a walk reads only the values
    /// it uses).
    Member { name: String, of: Rc<StructV>, field: String },
    /// Inside a `match` arm, the value matched, written as a name or a field read (`n`,
    /// `x.y`), narrowed to the part of it the arm takes: in the arm's set and in none of the
    /// sets of the arms above it (section 5). Not a new name: the name (with `of` `None`) or
    /// the field `name` of the value `of` reads this value here, and `^n` still names what the
    /// nearest `n` hides.
    Narrowed(Rc<Narrowing>),
}

/// What a `Frame::Narrowed` says: the name, or the field `name` of the value `of`, and the
/// value it has there.
pub struct Narrowing {
    pub name: String,
    pub of: Option<V>,
    pub value: V,
}

pub struct EnvNode {
    pub frame: Frame,
    pub parent: Option<Env>,
    /// Whether a frame of this chain narrows a field read (`Frame::Narrowed` with an `of`):
    /// a field read looks for one only then.
    pub narrowed_fields: bool,
    /// The scope at the end of the chain (the file's, an included file's, the library's),
    /// kept in every node: asked often, and a chain is as long as the steps that made it
    /// (each step of a lexer is written inside the step before).
    pub root: Root,
}
pub type Env = Rc<EnvNode>;

/// The scope a chain of scopes ends in (`EnvNode::root`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Root {
    File,
    /// (a `u32`, so that the scope and `EnvNode::narrowed_fields` fit in one word)
    Scope(u32),
    Library,
    Other,
}

impl EnvNode {
    /// A scope with nothing around it.
    pub fn new_root(frame: Frame) -> Env {
        let root = match frame {
            Frame::File => Root::File,
            Frame::Scope(k) => Root::Scope(k as u32),
            Frame::Library => Root::Library,
            _ => Root::Other,
        };
        let narrowed_fields = matches!(&frame, Frame::Narrowed(n) if n.of.is_some());
        Rc::new(EnvNode { frame, parent: None, root, narrowed_fields })
    }
}

/// Whether a scope is the file's, an included file's or the library's, with nothing around
/// but the fields of what a definition narrows:
/// what a definition written at the top is seen from (never forgotten, `collect.rs`).
pub fn top_level(env: &Env) -> bool {
    let mut cur = Some(env);
    while let Some(e) = cur {
        // (`A: B: { … }` written at the top sees `A`'s fields: still the top)
        if !matches!(e.frame, Frame::File | Frame::Scope(_) | Frame::Library | Frame::Refined(_)) {
            return false;
        }
        cur = e.parent.as_ref();
    }
    true
}

/// The scope of the braces of `group` with `this` the value: inside the braces they are a
/// piece of (`Group::around`), with the same value, when there are such.
pub fn push_struct(env: &Env, group: &Rc<Group>, this: &Rc<StructV>) -> Env {
    let around = group.around.borrow().clone();
    let env = match around {
        Some(a) => push_struct(env, &a, this),
        None => env.clone(),
    };
    push(&env, Frame::Struct { group: group.clone(), this: this.clone() })
}

pub fn push(env: &Env, frame: Frame) -> Env {
    let narrowed_fields = env.narrowed_fields || matches!(&frame, Frame::Narrowed(n) if n.of.is_some());
    Rc::new(EnvNode {
        frame,
        parent: Some(env.clone()),
        root: env.root,
        narrowed_fields,
    })
}

/// Membership questions being answered (a set that mentions itself, section 8): a stack
/// that also answers quickly whether a question is on it.
#[derive(Default)]
pub struct Assuming {
    stack: Vec<(usize, Vec<usize>)>,
    count: HashMap<(usize, Vec<usize>), usize>,
}

impl Assuming {
    pub fn push(&mut self, k: (usize, Vec<usize>)) {
        *self.count.entry(k.clone()).or_default() += 1;
        self.stack.push(k);
    }
    pub fn pop(&mut self) -> Option<(usize, Vec<usize>)> {
        let k = self.stack.pop()?;
        if let Some(c) = self.count.get_mut(&k) {
            *c -= 1;
            if *c == 0 {
                self.count.remove(&k);
            }
        }
        Some(k)
    }
    pub fn contains(&self, k: &(usize, Vec<usize>)) -> bool {
        self.count.contains_key(k)
    }
}

/// Whether a value fits a set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Yes,
    No,
    /// Decided as the program runs, by this Bool term.
    Test(TermId),
    /// Some members of a set fit and some do not (a set has no one value to test).
    Partly,
}

/// A value a cache is kept by (its address), held without keeping it alive: the entry
/// answers while the value lives, and is let go of after. A cache keyed by a value's
/// address can never be asked about that value again once it is gone, so holding it would
/// only keep it, and everything it holds, alive for nothing.
#[derive(Clone)]
pub enum Weakly {
    List(std::rc::Weak<ListV>),
    Gen(std::rc::Weak<Gen>),
    Struct(std::rc::Weak<StructV>),
    /// a value that is not kept by address
    None,
}

impl Weakly {
    pub fn of(v: &V) -> Weakly {
        match v {
            V::List(l) => Weakly::List(Rc::downgrade(l)),
            V::Gen(g, _) => Weakly::Gen(Rc::downgrade(g)),
            V::Struct(s) => Weakly::Struct(Rc::downgrade(s)),
            _ => Weakly::None,
        }
    }

    /// Whether the value is still alive (so its address is still its own).
    pub fn alive(&self) -> bool {
        match self {
            Weakly::List(w) => w.strong_count() > 0,
            Weakly::Gen(w) => w.strong_count() > 0,
            Weakly::Struct(w) => w.strong_count() > 0,
            Weakly::None => true,
        }
    }
}

/// Lets go of the entries of a cache whose values are gone, when it has grown to twice
/// what it was after the last time (so a cache costs at most twice what is alive).
pub fn prune_dead<K: std::hash::Hash + Eq, T, S: std::hash::BuildHasher>(
    map: &mut std::collections::HashMap<K, T, S>,
    alive: impl Fn(&T) -> bool,
    mark: &mut usize,
) {
    if map.len() > 2 * *mark + 1024 {
        map.retain(|_, t| alive(t));
        *mark = map.len();
    }
}

/// How many alternatives a union looks along for a repeated value before it keeps a table.
const UNION_FEW: usize = 16;

/// A known value as a union tells repeated ones apart: equal keys exactly where
/// `same_value` says the two are the same (`V::union`); `None` for a value the same as no
/// other.
#[derive(PartialEq, Eq, Hash)]
enum UnionKey {
    Num(Rc<crate::value::Rat>),
    F64(u64),
    F32(u32),
    Str(Rc<str>),
    Tag(usize),
}

fn union_key(x: &Value) -> Option<UnionKey> {
    Some(match x {
        Value::Num(a) => UnionKey::Num(a.clone()),
        Value::F64(a) => UnionKey::F64(a.to_bits()),
        Value::F32(a) => UnionKey::F32(a.to_bits()),
        Value::Str(a) => UnionKey::Str(a.clone()),
        Value::Tag(a, None) => UnionKey::Tag(a.id),
        _ => return None,
    })
}
