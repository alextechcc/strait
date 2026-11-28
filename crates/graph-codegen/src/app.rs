//! A program on events, written as Rust (book: State, "In Rust"; `DESIGN_EVENTS.md`): one
//! `App` that Rust makes with `App::new()` and hands one event at a time with
//! `app.handle(e)`, an `enum In` of what can be handed in, an `enum Out` of what is sent to
//! things outside the program, and what each thing keeps, updated in place.
//!
//! The rules it follows, none of them about a particular program or name:
//!
//! - **What is live.** The things are the program's statements made with the library's
//!   `Receiver` or `Sender` (the runtime's two primitives, found as the runtime finds them:
//!   by their literal in the library) that no other statement narrows. A statement with an
//!   id of its own that is no thing is a kind of event (`In`), unless it is an `Entity`: then
//!   it is a thing outside (`client: Entity: { id }`), and what is sent to it is an `Out`.
//!   `Id` has the things and the things outside, never kinds. `Topic`s are texts.
//! - **What a thing keeps** follows from how each of its fields reads its history
//!   (`events_in`, a list that only grows at its end, and lists made from it by `for` and
//!   `[a, ..h]`):
//!   - `h.len` is a count, stepped by one when `h` gains a member;
//!   - `h is [.._, P, .._]` is a `bool`, set when a member that fits `P` arrives;
//!   - a list made from the history whose members are not events is a `Vec`, pushed;
//!   - a field that reads `h[-1]` (the newest member) is kept as its own value, worked out
//!     again when `h` gains a member;
//!   - a field that reads the value it had one member earlier (a copy of the value itself
//!     over its history without the newest member: `{ ..m, h: ^h[0..^h.len - 1] }`, which a
//!     `match` on `h` gives only once `h` has more members than at its start) is kept too,
//!     and the fields doing so make the thing's state: a type with a `const INIT` (worked out
//!     with `h` at its start) and a `step` (the fields worked out from the state before and
//!     the newest member), shared by every thing made from the same definition;
//!   - everything else is worked out where it is read.
//! - **Events whose receiver is known when compiling are not values at run time**: handing an
//!   event to a thing is its updates written in place, and what it sends (its `events_out`,
//!   with `events_in[-1]` the event just heard) is delivered the same way, after them, when
//!   its `handled` (the library's `Handling`) gains the event, in the log's order (breadth
//!   first, worked out when compiling); what goes to a thing outside is pushed to `out`. Arms
//!   of a `match` that cannot fit what is known when compiling are left out.
//! - **Watches** keep the value they last saw (a plain value where their first look is known
//!   when compiling, else an `Option`), compared after each handed-in event; a change is the
//!   watch's event, delivered to the thing that declared it, and the watches look again
//!   while one's event changes what one reads.
//! - **Whole numbers are exact**: Rust's operation where the operands' ranges say the result
//!   fits, else a checked one, and a value that has none is refused.

use graph_compiler::Error;
use graph_syntax::book as ast;
use proc_macro2::{Group as TokGroup, Ident, Literal, Span, TokenStream, TokenTree};
use quote::{format_ident, quote};
use std::cell::{Cell as StdCell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

type R<T> = Result<T, Error>;

fn not_built<T>(at: Span, what: impl Into<String>) -> R<T> {
    let what = what.into();
    if std::env::var_os("GRAPH_APP_TRACE").is_some() {
        eprintln!("NOT BUILT: {what}\n{}", std::backtrace::Backtrace::force_capture());
    }
    Err(Error::new("E-UNSUPPORTED", at, format!("not built yet in the Rust of a program on events: {what}")))
}

fn sp() -> Span {
    Span::call_site()
}

/// The `App` of a program on events, or `None` when the program has no thing that receives or
/// sends.
pub(crate) fn app(program: &ast::Program) -> R<Option<TokenStream>> {
    let lib = ast::parse_program_str(graph_compiler::book::library::LIBRARY_SOURCE)?;
    let not_things = not_things(program, &lib)?;
    let model = Model::new(program, &lib, &not_things)?;
    if model.things.is_empty() {
        return Ok(None);
    }
    // the things made while running: found in the fields of the things made at statements
    let l = Lowering::new(model);
    let found = l.discover()?;
    let Lowering { m: mut model, .. } = l;
    for f in found {
        let owner_name = model.things[f.owner].name;
        let name: &str = Box::leak(format!("{owner_name}_{}", snake(&f.def)).into_boxed_str());
        let lits: Vec<usize> = f.obj.pieces.iter().map(|p| key(p.lit)).collect();
        let t = model.things.len();
        f.obj.thing.set(Some(t));
        let c = model.colls.len();
        model.things.push(Thing {
            name,
            span: model.things[f.owner].span,
            obj: f.obj.clone(),
            id: f.obj.pieces.iter().any(|p| own_id(p.lit)),
            receiver: lits.contains(&model.receiver),
            sender: lits.contains(&model.sender),
            coll: Some(c),
        });
        model.colls.push(Coll { owner: f.owner, field: f.field, def: f.def, hist: f.hist, path: f.path, thing: t });
    }
    let l = Lowering::new(model);
    for c in 0..l.m.colls.len() {
        let co = &l.m.colls[c];
        let name = format_ident!("{}_{}", l.m.things[co.owner].name, co.field);
        l.kept.borrow_mut().push(Kept {
            thing: co.owner,
            key: (co.hist.key, "#coll".into()),
            name,
            ty: Ty::Vec(Box::new(Ty::Row(c))),
            init: SV::list(Vec::new()),
            what: What::Coll(c),
            doc: format!("`{}.{}`: the things made while running, by key", l.m.things[co.owner].name, co.field),
        });
    }
    l.write().map(Some)
}

/// The statements made with `Receiver` or `Sender` that leave a field said only by its set:
/// definitions, not things (`BrowserPage: Receiver: Sender: { view: Html, … }`).
fn not_things(program: &ast::Program, lib: &ast::Program) -> R<HashSet<String>> {
    let mut out = HashSet::new();
    let l = Lowering::new(Model::new(program, lib, &HashSet::new())?);
    for t in &l.m.things {
        let obj = t.obj.clone();
        if !l.field_names(&obj).iter().all(|f| l.field_def(&obj, f).is_some()) {
            out.insert(t.name.to_string());
        }
    }
    Ok(out)
}

/// What a program can be handed, found as `App`'s `In` is: its kinds of event (each a
/// statement of the program with an id of its own that is no thing), each with its fields
/// other than `id` in the order written, and the names of its things that have an id of their
/// own (what an event can be sent `to`), in the order written. `included` are the files the
/// program includes (`html.graph`): read as the library is, their definitions no kinds of the
/// program's. For a host that hands events in as the program writes them (the REPL's Events
/// pane, on the evaluator's runtime).
pub fn hearing(program: &ast::Program, included: Vec<ast::Item>) -> R<(Vec<(String, Vec<String>)>, Vec<String>)> {
    let mut lib = ast::parse_program_str(graph_compiler::book::library::LIBRARY_SOURCE)?;
    lib.items.extend(included);
    let not_things = not_things(program, &lib)?;
    let m = Model::new(program, &lib, &not_things)?;
    let kinds = m.kinds.iter().filter(|k| k.user).map(|k| (k.name.to_string(), k.fields.iter().map(|(f, _)| f.to_string()).collect())).collect();
    let things = m.things.iter().filter(|t| t.id).map(|t| t.name.to_string()).collect();
    Ok((kinds, things))
}

/// Things made while running, as `Lowering::discover` finds them.
struct Found<'a> {
    owner: usize,
    field: String,
    def: String,
    hist: Rc<Hist<'a>>,
    path: Vec<usize>,
    obj: Rc<Obj<'a>>,
}

// ---------------------------------------------------------------- the program as written

/// A kind of event: a statement with an id of its own that is no thing.
struct KindDef<'a> {
    name: &'a str,
    /// Written in the program (not the library): one variant of `In`.
    user: bool,
    /// Its fields other than `id`, with the set each is written with.
    fields: Vec<(&'a str, &'a ast::Expr)>,
}

/// A live thing: a statement made with `Receiver` or `Sender`.
struct Thing<'a> {
    name: &'a str,
    /// Where its statement is written.
    span: Span,
    obj: Rc<Obj<'a>>,
    /// It has an id of its own (`{ id }`): it can be addressed.
    id: bool,
    receiver: bool,
    sender: bool,
    /// Made while the program runs, a member of this collection (`todos.rows`), else made at
    /// its statement.
    coll: Option<usize>,
}

/// Things made while the program runs: the members of a list grown from a history (`[[n,
/// Row: { id: id[n], … }] for n in 0..adds.len]`), each a thing with an id per key.
struct Coll<'a> {
    /// The thing whose field holds them.
    owner: usize,
    /// That field (`rows`): the `Vec` is named for it.
    field: String,
    /// The definition the things are made with (`Row`): the struct of what each keeps.
    def: String,
    /// The grown list: a member is made each time it gains one.
    hist: Rc<Hist<'a>>,
    /// Where the thing is in a member (`[n, row]`: at 1).
    path: Vec<usize>,
    /// The thing.
    thing: usize,
}

struct Model<'a> {
    user: HashMap<&'a str, Vec<&'a ast::Statement>>,
    lib: HashMap<&'a str, Vec<&'a ast::Statement>>,
    /// The library's literals the runtime knows: `Receiver`, `Sender`, `Watch`, `Entity`.
    receiver: usize,
    sender: usize,
    watch: usize,
    entity: usize,
    kinds: Vec<KindDef<'a>>,
    kind_of: HashMap<&'a str, usize>,
    tags: Vec<&'a str>,
    tag_of: HashMap<&'a str, usize>,
    things: Vec<Thing<'a>>,
    thing_of: HashMap<&'a str, usize>,
    outside: Vec<&'a str>,
    outside_of: HashMap<&'a str, usize>,
    colls: Vec<Coll<'a>>,
    /// The sets the program gives a Rust type (`export Window = graph_std::PoolVec<u16, 8>;`).
    exports: HashSet<&'a str>,
    /// The name a literal gives the value it is a piece of (`m` of `Machine: m: { … }`),
    /// read only inside that literal.
    piece_self: RefCell<HashMap<usize, String>>,
}

fn key(e: &ast::Expr) -> usize {
    e as *const ast::Expr as usize
}

/// The statements of a program, those of the files it includes after its own.
fn statements<'a>(items: &'a [ast::Item], out: &mut Vec<&'a ast::Statement>) {
    for it in items {
        match it {
            ast::Item::Statement(s) => out.push(s),
            ast::Item::Scope(sc) => statements(&sc.items, out),
            _ => {}
        }
    }
}

/// The first struct literal written at the top of a definition (`Receiver: r: { … }`).
fn first_literal(e: &ast::Expr) -> Option<&ast::Expr> {
    match &e.kind {
        ast::ExprKind::Struct { .. } => Some(e),
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
            first_literal(left).or_else(|| first_literal(right))
        }
        _ => None,
    }
}

/// Whether a literal writes an id of its own: `{ id }`, `{ id: id }`.
fn own_id(lit: &ast::Expr) -> bool {
    let ast::ExprKind::Struct { entries } = &lit.kind else { return false };
    entries.iter().any(|en| match en {
        ast::Entry::Statement(st) => {
            st.left.as_name().is_some_and(|n| n.name == "id")
                && match &st.right.kind {
                    ast::ExprKind::Id { .. } => true,
                    // `id[k]`: one per key
                    ast::ExprKind::Index { base, .. } => matches!(base.kind, ast::ExprKind::Id { .. }),
                    _ => false,
                }
        }
        _ => false,
    })
}

impl<'a> Model<'a> {
    fn new(program: &'a ast::Program, lib: &'a ast::Program, not_things: &HashSet<String>) -> R<Model<'a>> {
        let mut order = Vec::new();
        statements(&program.items, &mut order);
        let mut lib_order = Vec::new();
        statements(&lib.items, &mut lib_order);
        let mut user: HashMap<&str, Vec<&ast::Statement>> = HashMap::new();
        for st in &order {
            if let Some(n) = st.left.as_name() {
                user.entry(n.name.as_str()).or_default().push(st);
            }
        }
        let mut libm: HashMap<&str, Vec<&ast::Statement>> = HashMap::new();
        for st in &lib_order {
            if let Some(n) = st.left.as_name() {
                libm.entry(n.name.as_str()).or_default().push(st);
            }
        }
        let lit_of = |name: &str| -> usize {
            libm.get(name)
                .and_then(|v| v.iter().find_map(|st| first_literal(&st.right)))
                .map(key)
                .unwrap_or(0)
        };
        let (receiver, sender, watch, entity) = (lit_of("Receiver"), lit_of("Sender"), lit_of("Watch"), lit_of("Entity"));
        let mut m = Model {
            user,
            lib: libm,
            receiver,
            sender,
            watch,
            entity,
            kinds: Vec::new(),
            kind_of: HashMap::new(),
            tags: Vec::new(),
            tag_of: HashMap::new(),
            things: Vec::new(),
            thing_of: HashMap::new(),
            outside: Vec::new(),
            outside_of: HashMap::new(),
            colls: Vec::new(),
            exports: program
                .items
                .iter()
                .filter_map(|it| match it {
                    ast::Item::Export(e) if e.path.is_some() => Some(e.name.name.as_str()),
                    _ => None,
                })
                .collect(),
            piece_self: RefCell::new(HashMap::new()),
        };
        // the names other statements narrow: definitions, not things
        let mut narrowed = HashSet::new();
        for st in &order {
            narrowed_in(&st.right, &mut narrowed);
        }
        for (stmts, is_lib) in [(&order, false), (&lib_order, true)] {
            for st in stmts.iter() {
                let Some(n) = st.left.as_name() else { continue };
                let name = n.name.as_str();
                if is_lib && m.user.contains_key(name) {
                    continue;
                }
                if m.tag_of.contains_key(name) || m.kind_of.contains_key(name) || m.thing_of.contains_key(name) || m.outside_of.contains_key(name) {
                    continue;
                }
                if matches!(st.right.kind, ast::ExprKind::Id { .. }) {
                    m.tag_of.insert(name, m.tags.len());
                    m.tags.push(name);
                    continue;
                }
                let mut lits = Vec::new();
                m.literals_named(&st.right, is_lib, Some(name), &mut lits, 0);
                if lits.is_empty() {
                    continue;
                }
                let own = first_literal(&st.right).is_some_and(own_id)
                    || lits.iter().any(|(l, origin, _)| *origin == Some(name) && own_id(l));
                let live = lits.iter().any(|(l, _, _)| key(l) == m.receiver || key(l) == m.sender);
                let entity = lits.iter().any(|(l, _, _)| key(l) == m.entity);
                if live {
                    if is_lib || narrowed.contains(name) || not_things.contains(name) {
                        continue;
                    }
                    let receiver = lits.iter().any(|(l, _, _)| key(l) == m.receiver);
                    let sender = lits.iter().any(|(l, _, _)| key(l) == m.sender);
                    let obj = Rc::new(Obj {
                        pieces: lits.iter().map(|(l, origin, lib)| Piece::of(l, *origin, *lib)).collect(),
                        thing: StdCell::new(Some(m.things.len())),
                        given: Vec::new(),
                    });
                    m.thing_of.insert(name, m.things.len());
                    m.things.push(Thing { name, span: st.span, obj, id: own, receiver, sender, coll: None });
                } else if own && entity {
                    m.outside_of.insert(name, m.outside.len());
                    m.outside.push(name);
                } else if own {
                    let mut fields = Vec::new();
                    for (l, origin, _) in &lits {
                        if *origin != Some(name) {
                            continue;
                        }
                        let ast::ExprKind::Struct { entries } = &l.kind else { continue };
                        for en in entries {
                            if let ast::Entry::Statement(fs) = en {
                                if let Some(f) = fs.left.as_name() {
                                    if f.name != "id" && !fields.iter().any(|(x, _)| *x == f.name) {
                                        fields.push((f.name.as_str(), &fs.right));
                                    }
                                }
                            }
                        }
                    }
                    m.kind_of.insert(name, m.kinds.len());
                    m.kinds.push(KindDef { name, user: !is_lib, fields });
                }
            }
        }
        Ok(m)
    }

    /// The statements of a name: the program's, else the library's.
    fn defs(&self, name: &str, lib_only: bool) -> Option<(Vec<&'a ast::Statement>, bool)> {
        if !lib_only {
            if let Some(v) = self.user.get(name) {
                return Some((v.clone(), false));
            }
        }
        self.lib.get(name).map(|v| (v.clone(), true))
    }

    /// The struct literals a definition is made of, in order (`Door: Machine: { … }` is
    /// `Machine`'s literal, then `Door`'s), each with the statement it is written in.
    fn literals(&self, e: &'a ast::Expr, lib: bool, out: &mut Vec<(&'a ast::Expr, Option<&'a str>, bool)>, depth: usize) {
        self.literals_named(e, lib, None, out, depth)
    }

    fn literals_named(&self, e: &'a ast::Expr, lib: bool, origin: Option<&'a str>, out: &mut Vec<(&'a ast::Expr, Option<&'a str>, bool)>, depth: usize) {
        if depth > 32 {
            return;
        }
        match &e.kind {
            ast::ExprKind::Struct { .. } => out.push((e, origin, lib)),
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
                // `m: { … }`: a name that names nothing names the value being defined
                if let ast::ExprKind::Name(n) = &left.kind {
                    if self.defs(&n.name, lib).is_none() {
                        let from = out.len();
                        self.literals_named(right, lib, origin, out, depth + 1);
                        let mut ps = self.piece_self.borrow_mut();
                        for (l, _, _) in &out[from..] {
                            ps.entry(key(l)).or_insert_with(|| n.name.clone());
                        }
                        return;
                    }
                }
                self.literals_named(left, lib, origin, out, depth + 1);
                self.literals_named(right, lib, origin, out, depth + 1);
            }
            ast::ExprKind::Name(n) => {
                if let Some((sts, is_lib)) = self.defs(&n.name, lib) {
                    for st in sts {
                        if first_literal(&st.right).is_some() || matches!(st.right.kind, ast::ExprKind::Name(_) | ast::ExprKind::Binary { op: ast::BinOp::Both, .. }) {
                            let name = st.left.as_name().map(|x| x.name.as_str());
                            self.literals_named(&st.right, is_lib, name, out, depth + 1);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The names written in `e` as operands of `:`.
fn narrowed_in(e: &ast::Expr, out: &mut HashSet<String>) {
    e.each(&mut |x| {
        if let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &x.kind {
            for side in [left, right] {
                if let ast::ExprKind::Name(n) = &side.kind {
                    out.insert(n.name.clone());
                }
            }
        }
    });
}

// ---------------------------------------------------------------- values while compiling

#[derive(Clone)]
struct Piece<'a> {
    lit: &'a ast::Expr,
    entries: &'a [ast::Entry],
    env: Env<'a>,
    /// The statement the literal is written in (`Door`), by which a state is named.
    origin: Option<&'a str>,
    lib: bool,
}

impl<'a> Piece<'a> {
    fn of(lit: &'a ast::Expr, origin: Option<&'a str>, lib: bool) -> Piece<'a> {
        let ast::ExprKind::Struct { entries } = &lit.kind else { unreachable!("a literal") };
        Piece { lit, entries, env: if lib { Env::lib() } else { Env::default() }, origin, lib }
    }
}

/// A struct value: its pieces, and the names it is known by inside them.
struct Obj<'a> {
    pieces: Vec<Piece<'a>>,
    /// The live thing it is, if any.
    thing: StdCell<Option<usize>>,
    /// Fields given as values (by a copy, `{ ..x, … }`), after the pieces.
    given: Vec<(String, SV<'a>)>,
}

#[derive(Clone, Default)]
struct Env<'a>(Option<Rc<Frame<'a>>>);

struct Frame<'a> {
    kind: FrameKind<'a>,
    up: Env<'a>,
}

enum FrameKind<'a> {
    /// The library's scope: below it, only the library's names.
    Lib,
    Locals(Vec<(String, SV<'a>)>),
    Obj(Rc<Obj<'a>>),
    /// The fields of an event being made (`Total: { total }`): they hide the names outside
    /// (`total` there is `^total`), and are not read as values here.
    Names(Vec<String>),
}

impl<'a> Env<'a> {
    fn lib() -> Env<'a> {
        Env(Some(Rc::new(Frame { kind: FrameKind::Lib, up: Env(None) })))
    }
    fn push(&self, kind: FrameKind<'a>) -> Env<'a> {
        Env(Some(Rc::new(Frame { kind, up: self.clone() })))
    }
    fn locals(&self, binds: Vec<(String, SV<'a>)>) -> Env<'a> {
        if binds.is_empty() {
            self.clone()
        } else {
            self.push(FrameKind::Locals(binds))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Num {
    Int(i128),
    /// An exact number that is not whole: numerator and denominator (`> 1`), in lowest terms.
    Ratio(i128, i128),
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

impl Num {
    fn parse(text: &str) -> Option<Num> {
        let t: String = text.chars().filter(|c| *c != '_').collect();
        if t.contains(['e', 'E']) {
            return None;
        }
        match t.split_once('.') {
            None => t.parse().ok().map(Num::Int),
            Some((a, b)) => {
                let d = 10i128.checked_pow(b.len() as u32)?;
                let neg = a.starts_with('-');
                let whole: i128 = a.trim_start_matches('-').parse().unwrap_or(0);
                let frac: i128 = if b.is_empty() { 0 } else { b.parse().ok()? };
                let n = whole.checked_mul(d)?.checked_add(frac)?;
                Some(Num::of(if neg { -n } else { n }, d))
            }
        }
    }
    /// `n / d`, in lowest terms.
    fn of(n: i128, d: i128) -> Num {
        let g = gcd(n, d).max(1);
        let (n, d) = if d < 0 { (-n / g, -d / g) } else { (n / g, d / g) };
        if d == 1 { Num::Int(n) } else { Num::Ratio(n, d) }
    }
    fn parts(self) -> (i128, i128) {
        match self {
            Num::Int(i) => (i, 1),
            Num::Ratio(n, d) => (n, d),
        }
    }
    fn f(self) -> f64 {
        let (n, d) = self.parts();
        n as f64 / d as f64
    }
}

/// The Rust type of a value worked out at run time.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ty {
    I32,
    I64,
    F64,
    Bool,
    Str,
    /// One of some ids the program names (`Closed | Open | Locked`): a generated `enum`.
    Tags(usize),
    Opt(Box<Ty>),
    /// An event of one kind, kept whole (`request: Read`): a generated struct.
    Event(usize),
    /// One of the kinds a state steps on (`DoorEvent`), by state.
    Steps(usize),
    /// A state of several fields, by state.
    State(usize),
    /// The kind of an event (`e.id`).
    KindId,
    Vec(Box<Ty>),
    /// An id: of a thing the program names, or one the host made (`Id`).
    Id,
    /// The library's `Numeric`: an exact number or a float of either kind
    /// (`graph_std::Numeric`).
    Numeric,
    /// What a thing made while running keeps, by collection: a generated struct.
    Row(usize),
    /// Whole numbers that are never negative, as Rust keeps a `UInt16` and the sum of a few.
    U16,
    U32,
    /// A length.
    Usize,
    /// A list of a set the program gives a Rust store (`export Window =
    /// graph_std::PoolVec<u16, 8>;`): the store's name, its members' type, and how many it
    /// holds at most when the set says (`<= 8`).
    Store(Rc<str>, Box<Ty>, Option<u32>),
    /// A struct the program defines by its fields' sets (`Todo: { number: Int32, title: Str }`):
    /// a generated struct, by its index.
    Plain(usize),
    /// A history's length modulo 2, kept as whether it is odd (`h.len % 2`): a `bool`.
    Odd,
    /// One of some texts a set of the program lists (`Filter: in ["all", "active"]`): a
    /// generated `enum`, by its index.
    Texts(usize),
}

/// A value worked out at run time: Rust tokens and their type.
struct RustV {
    ts: TokenStream,
    ty: Ty,
    /// A place (`self.x`): copied or cloned where a value is wanted.
    place: bool,
    /// The whole numbers it can be, where the operation that made it says.
    range: Option<(i128, i128)>,
    /// How it was made, where a change in place can say the same.
    shape: Option<Rc<Shape>>,
}

/// How a value worked out at run time was made, for a step written as changes in place.
enum Shape {
    /// `{ ..base, f: x }` of a struct the program defines: `base` (its Rust, as text) with
    /// these fields set.
    Update { base: String, over: Vec<(Ident, TokenStream)> },
    /// `[..base, x, ..ys]`: the list `base` (its Rust, as text) with each `push(x)` or
    /// `extend(ys)` in turn.
    Grown { base: String, then: Vec<TokenStream> },
}

/// An event whose kind is known when compiling.
struct EventV<'a> {
    kind: usize,
    fields: Vec<(String, SV<'a>)>,
    to: Option<SV<'a>>,
}

/// A value chosen at run time by a `match`: the scrutinee, and per arm its pattern, guard and
/// value.
struct Cases<'a> {
    scrut: TokenStream,
    arms: Vec<(TokenStream, Option<TokenStream>, SV<'a>)>,
}

/// A list that only grows at its end: a thing's `events_in`, or a list made from one by `for`
/// (`stages`) and by members written before it (`prefix`).
struct Hist<'a> {
    owner: usize,
    /// Each `for` over it, in turn: what a member becomes.
    stages: Vec<Stage<'a>>,
    /// Members before every member of the history, already through `stages`.
    prefix: Vec<SV<'a>>,
    /// The expression that made it: one history, however often it is read.
    key: usize,
}

/// One `for` a history's members go through.
#[derive(Clone)]
enum Stage<'a> {
    /// `[body for p in h]`: a member that fits `p` becomes `body` (itself when there is none).
    Fit(&'a ast::Pattern, Option<&'a ast::Expr>, Env<'a>),
    /// `[body for n in 0..h.len]`: a member of `h` (key `base`) arriving makes `body` with `n`
    /// its position, so `h[n]` is that member.
    At { name: &'a str, body: &'a ast::Expr, env: Env<'a>, base: usize, owner: usize },
    /// `h.enumerated`: a member of `h` (key `base`) becomes `[n, member]`, `n` its position.
    Enumerate { base: usize, owner: usize },
}

/// `n` of `[body for n in 0..h.len]`: the position of a member of `h`, which `h[n]` reads.
struct AtV<'a> {
    /// The history it is a position in (its key, its owner).
    base: usize,
    owner: usize,
    /// The member of it there.
    member: SV<'a>,
    /// The history it is the newest member of, where it was read as that (`fit[-1]`).
    newest_of: Option<Rc<Hist<'a>>>,
}

/// A state's value at run time, `self` in its `step` or the value before a step.
struct StateV<'a> {
    ts: TokenStream,
    state: usize,
    /// Fields written over it (`{ ..before, x: … }`).
    over: Vec<(String, SV<'a>)>,
}

#[derive(Clone)]
enum SV<'a> {
    Num(Num),
    Text(Rc<str>),
    Bool(bool),
    NoneV,
    Tag(usize),
    Kind(usize),
    Outside(usize),
    Thing(usize),
    List(Rc<Vec<SV<'a>>>),
    Obj(Rc<Obj<'a>>),
    Event(Rc<EventV<'a>>),
    Rust(Rc<RustV>),
    /// A list worked out at run time through `for`s, not made yet.
    Iter(Rc<IterV>),
    Cases(Rc<Cases<'a>>),
    Hist(Rc<Hist<'a>>),
    /// A history without its newest member (`h[0..h.len - 1]`).
    /// A history without its members from the newest of the second one's on (`h[0..h.len -
    /// 1]`, the same history; `events[0..k]`, `k` the position of the newest of `fit`).
    Shorter(Rc<Hist<'a>>, Rc<Hist<'a>>),
    /// A position in a history (`n` of `[… for n in 0..h.len]`).
    At(Rc<AtV<'a>>),
    /// The member of a history at the position a thing made while running was made at, read
    /// where it is not known: what reads it is worked out when the thing is made, and kept.
    Made,
    /// A thing made while running, chosen by its key (Rust, at run time).
    Row(usize, Rc<TokenStream>),
    State(Rc<StateV<'a>>),
    /// A library name that is a set (`Int`, `Str`, `Event`).
    Set(&'a str),
    /// `id`, being made.
    NewId,
    /// A value the Rust cannot have here (why): an error only where it is used.
    Unknown(&'static str),
}

impl<'a> SV<'a> {
    fn rust(ts: TokenStream, ty: Ty) -> SV<'a> {
        SV::Rust(Rc::new(RustV { ts, ty, place: false, range: None, shape: None }))
    }
    fn place(ts: TokenStream, ty: Ty) -> SV<'a> {
        SV::Rust(Rc::new(RustV { ts, ty, place: true, range: None, shape: None }))
    }
    fn is_static(&self) -> bool {
        !matches!(self, SV::Rust(_) | SV::Cases(_) | SV::State(_) | SV::Row(..) | SV::Iter(_))
    }
    fn list(v: Vec<SV<'a>>) -> SV<'a> {
        SV::List(Rc::new(v))
    }
}

/// The moment a value is worked out for.
#[derive(Clone)]
enum Moment<'a> {
    /// Before any event: each history at its start.
    Init,
    /// Now, from what the things keep.
    Now,
    /// `thing` has just heard `event`: working out what it keeps (`Update`) or what it sends
    /// (`Send`, after the updates).
    Heard { thing: usize, event: SV<'a>, send: bool },
    /// In the `step` of a state: `self` the state before, `event` the event stepped on.
    Step { state: usize, event: SV<'a> },
}

// ---------------------------------------------------------------- what the program keeps

enum What<'a> {
    Count(Rc<Hist<'a>>),
    /// Whether the history has an odd number of members: flipped by each.
    Odd(Rc<Hist<'a>>),
    Any(Rc<Hist<'a>>, &'a ast::Pattern, Env<'a>),
    List(Rc<Hist<'a>>),
    /// A field worked out again each time the history gains a member.
    Field(String, Rc<Hist<'a>>),
    /// The thing's state.
    State(usize),
    /// A field of a thing made while running that reads what it was made from: set when it
    /// is made.
    Made(String),
    /// The things made while running of a collection, each what it keeps.
    Coll(usize),
}

struct Kept<'a> {
    thing: usize,
    /// What it is kept for: a field, or an expression inside one.
    key: (usize, String),
    name: Ident,
    ty: Ty,
    init: SV<'a>,
    what: What<'a>,
    doc: String,
}

/// A state: the fields a definition's things keep that read their own earlier value.
struct State<'a> {
    /// The definition that writes the fields (`Door`).
    def: String,
    fields: Vec<(String, Ty)>,
    /// The history it steps on.
    hist: Rc<Hist<'a>>,
    things: Vec<usize>,
    /// The kinds it steps on.
    kinds: Vec<usize>,
    ty_name: Ident,
    event_name: Ident,
    /// Its step may have no value (`Numeric` arithmetic): `Option`.
    fallible: bool,
    /// Its start, where it is no `const` (written in `App::new`).
    init: Option<TokenStream>,
    /// The name of the value before a step, in a step that is no method of the state's type
    /// (`acc_step(total, step)`: the field's own name, unless the event has a field of it).
    before_name: Ident,
    /// The whole numbers each field can be: its start's and every step's, worked out again
    /// until they stop growing (then its type's), and how often each grew.
    ranges: Vec<(String, (i128, i128), u8)>,
}

impl State<'_> {
    /// Its value is a type the expansion makes (an `enum` of ids, a struct of several
    /// fields): the start is a `const INIT` and the step a `fn step` of it; else they are
    /// free (`{def}_step`).
    fn hosted(&self) -> bool {
        self.fields.len() != 1 || matches!(self.fields[0].1, Ty::Tags(_))
    }
    fn step_fn(&self) -> Ident {
        format_ident!("{}_step", snake(&self.def))
    }
    /// It steps on one kind: its step takes that kind's fields, and there is no `enum` of
    /// what it steps on.
    fn params(&self) -> bool {
        self.kinds.len() == 1
    }
}

fn snake(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A generated struct of a struct the program defines by its fields' sets.
struct PlainDef {
    name: Ident,
    fields: Vec<(String, Ty)>,
}

/// A list worked out at run time, not made yet: a source (`todos`) and the steps each member
/// goes through (`.filter(|one| …)`, `.map(|one| …)`), made into a `Vec` where one is
/// wanted, counted where its length is.
#[derive(Clone)]
struct IterV {
    src: TokenStream,
    /// The source is owned (a step's state before, moved): made with `into_iter`.
    owned: bool,
    /// The members' type after the steps.
    elem: Ty,
    /// The steps in order: `(is a map, .filter(…) or .map(…))`.
    steps: Vec<(bool, TokenStream)>,
    /// Each step as a change in place, where it is one: the member's name, and the test a
    /// `retain` keeps by, or the statements that change a member (`one.done = …;`).
    in_place: Vec<Option<(Ident, TokenStream)>>,
}

impl IterV {
    /// Its members are the source's, lent (`.iter()` with no `.map` yet).
    fn lent(&self) -> bool {
        !self.owned && !self.steps.iter().any(|(map, _)| *map)
    }
    /// How many members it has: the source lent, its tests (the maps after the last test
    /// change no count).
    fn count(&self) -> TokenStream {
        let src = &self.src;
        let last = self.steps.iter().rposition(|(map, _)| !*map).map_or(0, |i| i + 1);
        if last == 0 {
            return quote!(#src.len());
        }
        let steps = self.steps[..last].iter().map(|(_, t)| t);
        quote!(#src.iter() #(#steps)* .count())
    }
    /// The list made: a `Vec`.
    fn collect(&self) -> TokenStream {
        let src = &self.src;
        if self.steps.is_empty() {
            return if self.owned { src.clone() } else { quote!(#src.clone()) };
        }
        let steps = self.steps.iter().map(|(_, t)| t);
        let walk = if self.owned { quote!(into_iter) } else { quote!(iter) };
        let cloned = if self.lent() { quote!(.cloned()) } else { quote!() };
        quote!(#src.#walk() #(#steps)* #cloned .collect::<Vec<_>>())
    }
}

/// A generated `enum` of a closed choice of texts, named for the set.
struct TextEnum {
    name: Ident,
    texts: Vec<String>,
}

impl TextEnum {
    fn variant(&self, t: &str) -> Option<Ident> {
        self.texts.iter().any(|x| x == t).then(|| format_ident!("{}", camel(t)))
    }
}

/// A generated `enum` of ids.
struct TagEnum {
    name: Ident,
    tags: Vec<usize>,
}

/// One variant of `Out`: a kind sent to a thing outside, by whom.
struct OutV {
    kind: usize,
    /// The thing outside, when every one of its kind goes there.
    to: Option<usize>,
    /// Who sends it, when known: one thing with an id.
    from: Vec<Option<usize>>,
    /// Where it goes is chosen at run time: it carries `to: Id`.
    dynamic: bool,
}

/// What stops the evaluation of a field so that it is kept: it reads the newest member of a
/// history (or the value before), which only a kept value remembers.
struct NeedsKeeping<'a> {
    hist: Rc<Hist<'a>>,
}

struct Lowering<'a> {
    m: Model<'a>,
    kept: RefCell<Vec<Kept<'a>>>,
    states: RefCell<Vec<State<'a>>>,
    enums: RefCell<Vec<TagEnum>>,
    texts: RefCell<Vec<TextEnum>>,
    plains: RefCell<Vec<PlainDef>>,
    /// The value a section (`.number != k`) is tested on, innermost last.
    subjects: RefCell<Vec<SV<'a>>>,
    /// Values a machine's step reads of the value before it that are no field it keeps
    /// (`before.left`): worked out first, each a `let`.
    step_lets: RefCell<Vec<(Ident, TokenStream)>>,
    /// Kinds used as a Rust type (a field `request: Read`): a struct each.
    event_types: RefCell<BTreeSet<usize>>,
    kind_enum: StdCell<bool>,
    id_enum: StdCell<bool>,
    outs: RefCell<Vec<OutV>>,
    /// Set when a field's evaluation needs keeping.
    signal: RefCell<Option<NeedsKeeping<'a>>>,
    /// Set when `before` is read (in `Init`: a value that reads its own earlier value).
    before_read: StdCell<bool>,
    /// Set when Rust is written that may have no value (`?`).
    fallible: StdCell<bool>,
    /// The things whose state before the event is read while sending (`let before = …`).
    befores: RefCell<BTreeSet<usize>>,
    /// The names of what the program keeps that updates written since it was cleared change
    /// (a watch's delivery: what the watches looking again must see).
    written: RefCell<BTreeSet<String>>,
    /// The fields being worked out, innermost last: what a kept form is named for.
    fields_at: RefCell<Vec<(usize, String)>>,
    /// Events sent inside go through a run-time queue (`handle` runs until it is empty).
    queued: StdCell<bool>,
    /// The methods stepping a thing's state that may have no value, by name.
    step_methods: RefCell<std::collections::BTreeMap<String, TokenStream>>,
    /// Lists of a set the program names and gives no store, of at most so many members: a
    /// pool each (`Window: [UInt16; <= 8]` is `PoolVec<u16, 8>`).
    default_stores: RefCell<Vec<(String, Ty, u32)>>,
    /// Updates are being written: a member that fits a history by a test made as the program
    /// runs is taken, its test kept in `member_guards`, and the update made under it.
    guarding: StdCell<bool>,
    member_guards: RefCell<Vec<TokenStream>>,
    /// A step's event is taken to fit the history being read (`member` of one the state steps
    /// with).
    assume_fits: StdCell<bool>,
    /// What is known of values worked out at run time (their Rust, as text): the whole
    /// numbers each can be. The facts of an arm are dropped after it.
    facts: RefCell<Vec<(String, i128, i128)>>,
    /// A machine's step is being written: a value that has none makes the step have none.
    in_step: StdCell<bool>,
    /// Why a step may have no value.
    fallible_why: RefCell<BTreeSet<&'static str>>,
    /// The refusals of a handled event whose values have none: name, thing, field, why, where.
    refusals: RefCell<Vec<(Ident, String, String, &'static str, u32, u32)>>,
}

/// The most a count of events (or a list's length) is taken to be: 2^62, more events than a
/// program is ever handed (one a nanosecond for 146 years), so that a count plus or minus a
/// few is an `Int64` (as `+= 1` on an `i64` count always assumed).
const COUNT_MOST: i128 = 1 << 62;

const KEEP: &str = "E-APP-KEEP";
/// Raised where a thing made while running reads what it was made from (`adds[n]`).
const MADE: &str = "E-APP-MADE";
/// Raised where events delivered inline would not be handled in the log's order: the program
/// is written again with a run-time queue.
const QUEUE: &str = "E-APP-QUEUE";

/// An event in the queue kept while compiling: sent by `from`, caused by the events of
/// `chain` (kind, hearer), when `writes_at` updates had been written on its path.
#[derive(Clone)]
struct Pending<'a> {
    e: SV<'a>,
    from: Option<usize>,
    chain: Rc<Vec<(usize, usize)>>,
    writes_at: usize,
}

/// How what is kept changes as its history gains a member.
enum UpdateForm<'a> {
    Count,
    Odd,
    Any(&'a ast::Pattern, Env<'a>),
    List,
    Field(String),
    State(usize),
    Coll(usize),
}

/// What delivering one event inline does.
#[derive(Clone, Copy, Default)]
struct Flow {
    /// It reaches a thing inside (its hearers are updated).
    inner: bool,
    /// It goes outside.
    out: bool,
    /// Handling it sends events inside, or outside.
    sub_in: bool,
    sub_out: bool,
    /// Handling it changes what the program keeps.
    writes: bool,
    /// The depths in the log (how many events led to it) at which it reads or writes what the
    /// program keeps, writes it, and sends outside.
    touch: Depths,
    write: Depths,
    outs: Depths,
}

/// The least and most of some depths.
#[derive(Clone, Copy, Default)]
struct Depths(Option<(usize, usize)>);

impl Depths {
    fn add(&mut self, d: usize) {
        self.0 = Some(match self.0 {
            Some((a, b)) => (a.min(d), b.max(d)),
            None => (d, d),
        });
    }
    /// Something here is deeper than something in `o`: handled after it breadth first, before
    /// it when this is handled whole first.
    fn deeper_than(&self, o: &Depths) -> bool {
        matches!((self.0, o.0), (Some((_, a)), Some((b, _))) if a > b)
    }
}

impl<'a> Lowering<'a> {
    fn new(m: Model<'a>) -> Lowering<'a> {
        Lowering {
            m,
            kept: RefCell::new(Vec::new()),
            states: RefCell::new(Vec::new()),
            enums: RefCell::new(Vec::new()),
            texts: RefCell::new(Vec::new()),
            plains: RefCell::new(Vec::new()),
            subjects: RefCell::new(Vec::new()),
            step_lets: RefCell::new(Vec::new()),
            event_types: RefCell::new(BTreeSet::new()),
            kind_enum: StdCell::new(false),
            id_enum: StdCell::new(false),
            outs: RefCell::new(Vec::new()),
            signal: RefCell::new(None),
            before_read: StdCell::new(false),
            fallible: StdCell::new(false),
            befores: RefCell::new(BTreeSet::new()),
            written: RefCell::new(BTreeSet::new()),
            fields_at: RefCell::new(Vec::new()),
            queued: StdCell::new(false),
            default_stores: RefCell::new(Vec::new()),
            step_methods: RefCell::new(std::collections::BTreeMap::new()),
            facts: RefCell::new(Vec::new()),
            guarding: StdCell::new(false),
            assume_fits: StdCell::new(false),
            member_guards: RefCell::new(Vec::new()),
            in_step: StdCell::new(false),
            fallible_why: RefCell::new(BTreeSet::new()),
            refusals: RefCell::new(Vec::new()),
        }
    }

    /// Where what is kept as `k` is: a field of the app, or of the thing made while running
    /// being handled (`row`).
    fn kept_place(&self, k: usize) -> TokenStream {
        let kept = self.kept.borrow();
        let c = &kept[k];
        let n = &c.name;
        if self.m.things[c.thing].coll.is_some() { quote!(row.#n) } else { quote!(self.#n) }
    }

    // ------------------------------------------------------------ names

    fn lookup(&self, name: &str, env: &Env<'a>, at: Span, m: &Moment<'a>, skip_obj: u32) -> R<SV<'a>> {
        let mut cur = env.0.clone();
        let mut lib = false;
        let mut skip = skip_obj;
        while let Some(f) = cur {
            match &f.kind {
                FrameKind::Lib => {
                    lib = true;
                    break;
                }
                FrameKind::Locals(binds) => {
                    if let Some((_, v)) = binds.iter().rev().find(|(n, _)| n == name) {
                        return Ok(v.clone());
                    }
                }
                FrameKind::Obj(o) => {
                    if self.has_field(o, name) {
                        if skip > 0 {
                            skip -= 1;
                        } else {
                            return self.field(&self.obj_value(o), name, at, m);
                        }
                    }
                }
                FrameKind::Names(names) => {
                    if names.iter().any(|n| n == name) {
                        if skip > 0 {
                            skip -= 1;
                        } else {
                            return not_built(at, format!("`{name}` read inside the braces of the event that has it as a field"));
                        }
                    }
                }
            }
            cur = f.up.0.clone();
        }
        self.top(name, lib, at, m)
    }

    /// Whether a name written in a pattern names something already (then the pattern tests
    /// the value against it) or is a new name for the value.
    fn names_something(&self, name: &str, env: &Env<'a>) -> bool {
        let mut cur = env.0.clone();
        let mut lib = false;
        while let Some(f) = cur {
            match &f.kind {
                FrameKind::Lib => {
                    lib = true;
                    break;
                }
                FrameKind::Locals(binds) => {
                    if binds.iter().any(|(n, _)| n == name) {
                        return true;
                    }
                }
                FrameKind::Obj(o) => {
                    if self.has_field(o, name) {
                        return true;
                    }
                }
                FrameKind::Names(names) => {
                    if names.iter().any(|n| n == name) {
                        return true;
                    }
                }
            }
            cur = f.up.0.clone();
        }
        self.m.defs(name, lib).is_some()
    }

    fn obj_value(&self, o: &Rc<Obj<'a>>) -> SV<'a> {
        match o.thing.get() {
            Some(t) => SV::Thing(t),
            None => SV::Obj(o.clone()),
        }
    }

    /// A name of the program or the library, as a value.
    fn top(&self, name: &str, lib: bool, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        let Some((sts, is_lib)) = self.m.defs(name, lib) else {
            return not_built(at, format!("the name `{name}`, which names nothing the program on events can read"));
        };
        if is_lib {
            match name {
                "None" => return Ok(SV::NoneV),
                "true" => return Ok(SV::Bool(true)),
                "false" => return Ok(SV::Bool(false)),
                _ => {}
            }
        }
        if let Some(&i) = self.m.tag_of.get(name) {
            return Ok(SV::Tag(i));
        }
        if let Some(&i) = self.m.kind_of.get(name) {
            return Ok(SV::Kind(i));
        }
        if let Some(&i) = self.m.thing_of.get(name) {
            return Ok(SV::Thing(i));
        }
        if let Some(&i) = self.m.outside_of.get(name) {
            return Ok(SV::Outside(i));
        }
        let st = sts[0];
        if first_literal(&st.right).is_some() {
            let mut lits = Vec::new();
            self.m.literals(&st.right, is_lib, &mut lits, 0);
            return Ok(SV::Obj(Rc::new(Obj {
                pieces: lits.iter().map(|(l, o, lb)| Piece::of(l, *o, *lb)).collect(),
                thing: StdCell::new(None),
                given: Vec::new(),
            })));
        }
        if is_lib {
            return Ok(SV::Set(st.left.as_name().map(|n| n.name.as_str()).unwrap_or("")));
        }
        self.eval(&st.right, &Env::default(), m)
    }

    // ------------------------------------------------------------ fields

    fn has_field(&self, o: &Obj<'a>, name: &str) -> bool {
        o.given.iter().any(|(n, _)| n == name)
            || o.pieces.iter().any(|p| {
                p.entries.iter().any(|en| match en {
                    ast::Entry::Statement(st) => left_names(&st.left).contains(&name),
                    ast::Entry::Copy { from, .. } => self.copied(p, from).is_some_and(|c| self.has_field(&c, name)),
                })
            })
    }

    /// What a copy written in a piece (`{ ..no_dims, m: 2 }`) copies, when it is a struct
    /// named outside the piece: its fields are the piece's too, below those written after it.
    fn copied(&self, p: &Piece<'a>, from: &'a ast::Expr) -> Option<Rc<Obj<'a>>> {
        let ast::ExprKind::Name(n) = &from.kind else { return None };
        match self.lookup(&n.name, &p.env, from.span, &Moment::Init, 0) {
            Ok(SV::Obj(o)) => Some(o),
            _ => None,
        }
    }

    /// The fields of a struct value, in the order written.
    fn field_names(&self, o: &Obj<'a>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in &o.pieces {
            for en in p.entries {
                match en {
                    ast::Entry::Statement(st) => {
                        for n in left_names(&st.left) {
                            if !out.iter().any(|x| x == n) {
                                out.push(n.to_string());
                            }
                        }
                    }
                    ast::Entry::Copy { from, .. } => {
                        if let Some(c) = self.copied(p, from) {
                            for n in self.field_names(&c) {
                                if !out.contains(&n) {
                                    out.push(n);
                                }
                            }
                        }
                    }
                }
            }
        }
        for (n, _) in &o.given {
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }

    /// Where a field of a struct value is said: the last piece that gives it a value (one
    /// that only says its set gives the set).
    fn field_def(&self, o: &Rc<Obj<'a>>, name: &str) -> Option<FDef<'a>> {
        if let Some((_, v)) = o.given.iter().rev().find(|(n, _)| n == name) {
            return Some(FDef::Given(v.clone()));
        }
        let mut set: Option<(SetSrc<'a>, Env<'a>)> = None;
        let mut found = None;
        'pieces: for p in o.pieces.iter().rev() {
            for en in p.entries.iter().rev() {
                let st = match en {
                    ast::Entry::Statement(st) => st,
                    ast::Entry::Copy { from, .. } => {
                        if let Some(c) = self.copied(p, from) {
                            if let Some(d) = self.field_def(&c, name) {
                                found = Some(d);
                                break 'pieces;
                            }
                        }
                        continue;
                    }
                };
                let env = self.piece_env(p, o);
                match &st.left {
                    ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(n), .. }) if n.name == name => {
                        if self.set_only(&st.right, &env) {
                            if set.is_none() {
                                set = Some((SetSrc::Expr(&st.right), env));
                            }
                            continue;
                        }
                        found = Some(FDef::Expr { expr: &st.right, env, piece: p.clone(), set: None });
                        break 'pieces;
                    }
                    ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Struct { fields }, .. }) => {
                        if let Some(fp) = fields.iter().find(|f| f.field.name == name) {
                            if set.is_none() {
                                set = match &fp.pattern.kind {
                                    ast::PatternKind::Test(e) => Some((SetSrc::Expr(e), env.clone())),
                                    ast::PatternKind::Within { set, .. } => Some((SetSrc::Expr(set), env.clone())),
                                    ast::PatternKind::Name(n) if self.names_something(&n.name, &env) => Some((SetSrc::Name(n), env.clone())),
                                    _ => None,
                                };
                            }
                            found = Some(FDef::Part { expr: &st.right, field: fp.field.name.clone(), env, piece: p.clone(), set: None });
                            break 'pieces;
                        }
                    }
                    _ => {}
                }
            }
        }
        // the set said in a piece before the one that gives the value (`Row: { title: Str }`,
        // narrowed by `{ title: adds[n].title }`)
        if found.is_some() && set.is_none() {
            'sets: for p in o.pieces.iter().rev() {
                for en in p.entries.iter().rev() {
                    let ast::Entry::Statement(st) = en else { continue };
                    if let ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(n), .. }) = &st.left {
                        let env = self.piece_env(p, o);
                        if n.name == name && self.set_only(&st.right, &env) {
                            set = Some((SetSrc::Expr(&st.right), env));
                            break 'sets;
                        }
                    }
                }
            }
        }
        found.map(|f| f.with_set(set))
    }

    /// Where a piece's statements are read: the fields of the whole value, and the name the
    /// piece gives it.
    fn piece_env(&self, p: &Piece<'a>, o: &Rc<Obj<'a>>) -> Env<'a> {
        let env = p.env.push(FrameKind::Obj(o.clone()));
        match self.m.piece_self.borrow().get(&key(p.lit)) {
            Some(n) => env.locals(vec![(n.clone(), self.obj_value(o))]),
            None => env,
        }
    }

    /// Whether an expression only says a set (`[Event; _]`, `_`, `Str`, `Address`): a field
    /// written so is given its value elsewhere.
    fn set_only(&self, e: &ast::Expr, env: &Env<'a>) -> bool {
        // a name of a local or a field is a value
        if let ast::ExprKind::Name(n) = &e.kind {
            let mut cur = env.0.clone();
            while let Some(f) = cur {
                match &f.kind {
                    FrameKind::Lib => break,
                    FrameKind::Locals(binds) if binds.iter().any(|(x, _)| *x == n.name) => return false,
                    FrameKind::Obj(o) if self.has_field(o, &n.name) => return false,
                    FrameKind::Names(names) if names.iter().any(|x| *x == n.name) => return false,
                    _ => {}
                }
                cur = f.up.0.clone();
            }
        }
        self.set_only_at(e, env_is_lib(env), 0)
    }

    /// Whether a struct the program defines is one value, not a set of them: each of its
    /// fields is given a value by some piece (`no_dims: Dims: { m: 0, … }`, `voltage_dims: {
    /// ..no_dims, m: 2 }`).
    fn struct_value(&self, name: &str, depth: usize) -> bool {
        if depth > 16 || self.m.thing_of.contains_key(name) {
            return false;
        }
        let Some((sts, false)) = self.m.defs(name, false) else { return false };
        let mut lits = Vec::new();
        for st in &sts {
            self.m.literals(&st.right, false, &mut lits, 0);
        }
        if lits.is_empty() {
            return false;
        }
        let o = Rc::new(Obj {
            pieces: lits.iter().map(|(l, origin, lib)| Piece::of(l, *origin, *lib)).collect(),
            thing: StdCell::new(None),
            given: Vec::new(),
        });
        let names = self.field_names(&o);
        !names.is_empty() && names.iter().all(|f| self.field_def(&o, f).is_some())
    }

    fn set_only_at(&self, e: &ast::Expr, lib: bool, depth: usize) -> bool {
        if depth > 16 {
            return false;
        }
        match &e.kind {
            ast::ExprKind::Any => true,
            ast::ExprKind::Repeat { count, .. } => matches!(count.kind, ast::ExprKind::Any),
            ast::ExprKind::Binary { op: ast::BinOp::Either, left, right, .. } => {
                self.set_only_at(left, lib, depth + 1) && self.set_only_at(right, lib, depth + 1)
            }
            ast::ExprKind::Name(n) => {
                let name = n.name.as_str();
                if self.m.outside_of.contains_key(name) || self.m.kind_of.contains_key(name) || self.m.thing_of.contains_key(name) || self.m.tag_of.contains_key(name) {
                    return false;
                }
                match self.m.defs(name, lib) {
                    Some((sts, true)) => !matches!(name, "None" | "true" | "false") && !sts.iter().any(|s| matches!(s.right.kind, ast::ExprKind::Id { .. })),
                    // a name of the program that says a set (`Shown: Html | …`)
                    // (or a struct the program defines: any value of it)
                    Some((sts, false)) => {
                        sts.iter().all(|s| first_literal(&s.right).is_some() || self.set_only_at(&s.right, false, depth + 1))
                            && !self.struct_value(name, depth + 1)
                    }
                    // the language's own sets (`Str`, `Id`)
                    None => true,
                }
            }
            _ => false,
        }
    }

    /// The field `name` of a value, at moment `m`.
    fn field(&self, v: &SV<'a>, name: &str, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        match v {
            SV::Thing(t) => self.thing_field(*t, name, at, m),
            SV::Obj(o) => self.obj_field(o, name, at, m),
            SV::Event(e) => {
                if name == "id" {
                    return Ok(SV::Kind(e.kind));
                }
                if name == "to" {
                    return Ok(e.to.clone().unwrap_or(SV::NoneV));
                }
                Ok(e.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()).unwrap_or(SV::NoneV))
            }
            SV::Kind(k) => {
                if name == "id" {
                    return Ok(SV::Kind(*k));
                }
                Ok(SV::NoneV)
            }
            SV::NoneV => Ok(SV::NoneV),
            SV::Unknown(w) => Ok(SV::Unknown(w)),
            SV::Made => Err(Error::new(MADE, at, "made")),
            SV::Num(n) if name == "float" => Ok(SV::rust(Literal::f64_unsuffixed(n.f()).into_token_stream(), Ty::F64)),
            SV::List(xs) => match name {
                "len" => Ok(SV::Num(Num::Int(xs.len() as i128))),
                _ => not_built(at, format!("the field `{name}` of a list")),
            },
            SV::Hist(h) => match name {
                "len" => self.count(h, at, m),
                _ => not_built(at, format!("the field `{name}` of a thing's history")),
            },
            SV::State(s) => self.state_field(s, name, at),
            SV::Text(t) if name == "trim" => Ok(SV::Text(Rc::from(t.trim()))),
            SV::Iter(it) => match name {
                "len" => Ok(SV::rust(it.count(), Ty::Usize)),
                _ => not_built(at, format!("the field `{name}` of a list worked out at run time")),
            },
            SV::Cases(c) => {
                let mut arms = Vec::new();
                for (p, g, x) in &c.arms {
                    arms.push((p.clone(), g.clone(), self.field(x, name, at, m)?));
                }
                Ok(SV::Cases(Rc::new(Cases { scrut: c.scrut.clone(), arms })))
            }
            SV::Rust(r) => match (&r.ty, name) {
                (Ty::Event(k), f) => {
                    let ty = self.kind_field_ty(*k, f, at)?;
                    let fi = field_ident(f);
                    let ts = &r.ts;
                    Ok(SV::place(quote!(#ts.#fi), ty))
                }
                (Ty::Vec(_), "len") => {
                    let ts = &r.ts;
                    Ok(SV::rust(quote!(#ts.len()), Ty::Usize))
                }
                (Ty::Plain(p), f) => {
                    let Some((_, ty)) = self.plains.borrow()[*p].fields.iter().find(|(n, _)| n == f).cloned() else {
                        return Ok(SV::NoneV);
                    };
                    let fi = field_ident(f);
                    let ts = &r.ts;
                    Ok(SV::place(quote!(#ts.#fi), ty))
                }
                // the library's `trim` (Rust's: the same white space)
                (Ty::Str, "trim") => {
                    let ts = &r.ts;
                    Ok(SV::place(quote!(#ts.trim()), Ty::Str))
                }
                (Ty::Store(..), "len") => {
                    let ts = &r.ts;
                    Ok(SV::rust(quote!(#ts.len()), Ty::Usize))
                }
                // the library's `sum` (`first + rest.sum`) of whole numbers, which is exact in
                // any order: Rust's, in the narrowest type that holds the most it can be
                (Ty::Store(_, elem, Some(max)), "sum") if **elem == Ty::U16 && u64::from(*max) * u64::from(u16::MAX) <= u64::from(u32::MAX) => {
                    let ts = &r.ts;
                    Ok(SV::rust(quote!(#ts.as_slice().iter().copied().map(u32::from).sum::<u32>()), Ty::U32))
                }
                // `.float`: the nearest `Float64`, exact for these
                (Ty::I32 | Ty::U16 | Ty::U32, "float") => {
                    let ts = &r.ts;
                    Ok(SV::rust(quote!(f64::from(#ts)), Ty::F64))
                }
                (Ty::I64 | Ty::Usize, "float") => {
                    let ts = &r.ts;
                    Ok(SV::rust(quote!(#ts as f64), Ty::F64))
                }
                (Ty::F64, "float") => Ok(v.clone()),
                (Ty::Str, "len") => {
                    let ts = &r.ts;
                    Ok(SV::rust(quote!(#ts.chars().count() as i64), Ty::I64))
                }
                _ => not_built(at, format!("the field `{name}` of a value of Rust type {:?}", r.ty)),
            },
            _ => not_built(at, format!("the field `{name}` of this value")),
        }
    }

    fn obj_field(&self, o: &Rc<Obj<'a>>, name: &str, _at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        match self.field_def(o, name) {
            Some(d) => self.eval_def(&d, m),
            None => Ok(SV::NoneV),
        }
    }

    fn eval_def(&self, d: &FDef<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        match d {
            FDef::Given(v) => Ok(v.clone()),
            FDef::Expr { expr, env, .. } => self.eval(expr, env, m),
            FDef::Part { expr, field, env, .. } => {
                let v = self.eval(expr, env, m)?;
                self.field(&v, field, expr.span, m)
            }
        }
    }

    /// A state of one field, nothing written over it, as that field's value.
    fn state_as_value(&self, v: &SV<'a>) -> Option<SV<'a>> {
        let SV::State(s) = v else { return None };
        let states = self.states.borrow();
        let st = &states[s.state];
        if st.fields.len() != 1 || !s.over.is_empty() {
            return None;
        }
        Some(SV::rust(s.ts.clone(), st.fields[0].1.clone()))
    }

    fn state_field(&self, s: &StateV<'a>, name: &str, at: Span) -> R<SV<'a>> {
        if let Some((_, v)) = s.over.iter().find(|(n, _)| n == name) {
            return Ok(v.clone());
        }
        let states = self.states.borrow();
        let st = &states[s.state];
        let Some((_, ty)) = st.fields.iter().find(|(n, _)| n == name) else {
            // a field worked out from what the state keeps (`before.left`): its definition
            // over the state's fields; in a step, worked out first (a `let`)
            let (t0, names) = (st.things[0], st.fields.iter().map(|(f, _)| f.clone()).collect::<Vec<_>>());
            drop(states);
            let obj = self.m.things[t0].obj.clone();
            if self.field_def(&obj, name).is_none() {
                return not_built(at, format!("`{name}` of a state that keeps no such field"));
            }
            let mut given = Vec::new();
            for f in names.iter().filter(|f| *f != "steps") {
                given.push((f.clone(), self.state_field(s, f, at)?));
            }
            let o = Rc::new(Obj { pieces: obj.pieces.clone(), thing: StdCell::new(None), given });
            let v = self.obj_field(&o, name, at, &Moment::Now)?;
            if !self.in_step.get() || v.is_static() {
                return Ok(v);
            }
            let ty = self.ty_of_value(&v, at)?;
            let ts = self.to_rust(&v, &ty, at)?;
            let n = field_ident(name);
            let mut lets = self.step_lets.borrow_mut();
            if !lets.iter().any(|(x, _)| *x == n) {
                lets.push((n.clone(), ts));
            }
            return Ok(SV::rust(quote!(#n), ty));
        };
        let ts = &s.ts;
        let range = st.ranges.iter().find(|(f, _, _)| f == name).map(|(_, r, _)| *r);
        let ts = if st.fields.len() == 1 {
            ts.clone()
        } else {
            let f = field_ident(name);
            quote!(#ts.#f)
        };
        Ok(SV::Rust(Rc::new(RustV { ts, ty: ty.clone(), place: false, range, shape: None })))
    }

    /// A field of a live thing: what it keeps, or worked out from what it keeps.
    fn thing_field(&self, t: usize, name: &str, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        let thing = &self.m.things[t];
        let obj = thing.obj.clone();
        // the history: the runtime's delivery
        if name == "events_in" && thing.receiver {
            if let Some(FDef::Expr { piece, expr, .. }) = self.field_def(&obj, name) {
                if key(piece.lit) == self.m.receiver {
                    return Ok(SV::Hist(Rc::new(Hist { owner: t, stages: Vec::new(), prefix: Vec::new(), key: key(expr) })));
                }
            }
        }
        if name == "listens_to" && self.field_def(&obj, name).is_none() {
            return Ok(SV::list(Vec::new()));
        }
        // a state's field, in its step: worked out again
        let in_step = matches!(m, Moment::Step { .. });
        if let Some(k) = self.kept_for(t, &(0, name.to_string())) {
            if !in_step || !matches!(self.kept.borrow()[k].what, What::State(_)) {
                return Ok(self.read_kept(k, name, m));
            }
        }
        let Some(d) = self.field_def(&obj, name) else {
            return Ok(SV::NoneV);
        };
        self.fields_at.borrow_mut().push((t, name.to_string()));
        let r = self.thing_field_def(t, name, &d, at, m);
        self.fields_at.borrow_mut().pop();
        r
    }

    fn thing_field_def(&self, t: usize, name: &str, d: &FDef<'a>, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        let d = d.clone();
        if matches!(m, Moment::Init | Moment::Step { .. }) || matches!(m, Moment::Heard { thing, send: false, .. } if *thing == t) {
            return self.eval_def(&d, m);
        }
        match self.eval_def(&d, m) {
            Ok(v) => Ok(v),
            // a thing made while running reads what it was made from: kept, set when made
            Err(e) if e.code == MADE && self.m.things[t].coll.is_some() => {
                let k = self.keep_made(t, name, &d, at)?;
                Ok(self.read_kept(k, name, m))
            }
            // (a field of the library's, such as `before`, is read through: what reads it
            // is kept)
            Err(e) if e.code == KEEP && !d.piece().is_some_and(|p| p.lib) => {
                let Some(sig) = self.signal.borrow_mut().take() else { return Err(e) };
                let k = self.keep_field(t, name, &d, sig.hist, at)?;
                Ok(self.read_kept(k, name, m))
            }
            Err(e) => Err(e),
        }
    }

    fn kept_for(&self, t: usize, k: &(usize, String)) -> Option<usize> {
        self.kept.borrow().iter().position(|c| c.thing == t && (c.key == *k || matches!(&c.what, What::State(s) if k.0 == 0 && self.states.borrow()[*s].fields.iter().any(|(n, _)| *n == k.1))))
    }

    /// What a kept value reads as at moment `m`.
    fn read_kept(&self, k: usize, field: &str, m: &Moment<'a>) -> SV<'a> {
        let kept = self.kept.borrow();
        let c = &kept[k];
        if let Moment::Init = m {
            // a state's field at the start: its own (`init` is the first field's)
            if let What::State(_) = c.what {
                let (t, init) = (c.thing, c.init.clone());
                drop(kept);
                let obj = self.m.things[t].obj.clone();
                return match self.field_def(&obj, field) {
                    Some(d) => self.eval_def(&d, m).unwrap_or(init),
                    None => init,
                };
            }
            return c.init.clone();
        }
        let ty = c.ty.clone();
        let what_state = if let What::State(s) = &c.what { Some(*s) } else { None };
        let counts = matches!(c.what, What::Count(_));
        drop(kept);
        let place = self.kept_place(k);
        match what_state {
            Some(s) => {
                let states = self.states.borrow();
                let st = &states[s];
                let ty = st.fields.iter().find(|(f, _)| f == field).map(|(_, t)| t.clone()).unwrap_or(Ty::Bool);
                if st.fields.len() == 1 {
                    SV::place(place, ty)
                } else {
                    let f = field_ident(field);
                    SV::place(quote!(#place.#f), ty)
                }
            }
            // a count of events: at most `COUNT_MOST`
            None if counts => SV::Rust(Rc::new(RustV { ts: place, ty, place: true, range: Some((0, COUNT_MOST)), shape: None })),
            None => SV::place(place, ty),
        }
    }

    /// Keeps a field of a thing made while running that reads what it was made from: its type
    /// is the set it is written with, or that of its value when it is made.
    fn keep_made(&self, t: usize, name: &str, d: &FDef<'a>, at: Span) -> R<usize> {
        if let Some(k) = self.kept_for(t, &(0, name.to_string())) {
            return Ok(k);
        }
        let ty = match d.set() {
            Some((e, env)) => self.ty_of_src(e, &env, self.m.things[t].name, name)?,
            None => return not_built(at, format!("`{name}` of a thing made while running, which says no set")),
        };
        let mut kept = self.kept.borrow_mut();
        kept.push(Kept {
            thing: t,
            key: (0, name.to_string()),
            name: field_ident(name),
            ty,
            init: SV::Unknown("set when it is made"),
            what: What::Made(name.to_string()),
            doc: format!("`{name}`: as it was made"),
        });
        Ok(kept.len() - 1)
    }

    /// Keeps a field that reads the newest member of `hist` (or the value before it).
    fn keep_field(&self, t: usize, name: &str, d: &FDef<'a>, hist: Rc<Hist<'a>>, at: Span) -> R<usize> {
        if hist.owner != t {
            return not_built(at, format!("`{name}` reads the newest event of another thing"));
        }
        self.before_read.set(false);
        let init = self.eval_def(d, &Moment::Init)?;
        // and as one member arrives (its fields not known): whether `before` is read then, for
        // some kind
        for k in self.kinds_of(&hist) {
            if self.before_read.get() {
                break;
            }
            let fields = self.m.kinds[k].fields.iter().map(|(f, _)| (f.to_string(), SV::Unknown("a probe"))).collect();
            let e = SV::Event(Rc::new(EventV { kind: k, fields, to: None }));
            let _ = self.eval_def(d, &Moment::Heard { thing: t, event: e.clone(), send: false });
            // the fields taken apart from one value (`{ p, smooth }: match event { … }`) are one
            // state: kept together when any of them reads `before`
            if let FDef::Part { expr, .. } = d {
                let obj = self.m.things[t].obj.clone();
                for f in self.field_names(&obj) {
                    if let Some(sib @ FDef::Part { expr: x, .. }) = self.field_def(&obj, &f) {
                        if key(x) == key(expr) && f != name {
                            let _ = self.eval_def(&sib, &Moment::Heard { thing: t, event: e.clone(), send: false });
                        }
                    }
                }
            }
        }
        let reads_before = self.before_read.get();
        let set = d.set();
        let thing_name = self.m.things[t].name;
        if reads_before {
            let def = d.origin().unwrap_or(thing_name).to_string();
            let ty = match &set {
                Some((e, env)) => self.ty_of_src(*e, env, &def, name)?,
                None => self.ty_of_value(&init, at)?,
            };
            // the state of this definition over this history
            let s = {
                let mut states = self.states.borrow_mut();
                match states.iter().position(|s| s.def == def && s.hist.key == hist.key) {
                    Some(s) => s,
                    None => {
                        let kinds = self.kinds_of(&hist);
                        states.push(State {
                            def: def.clone(),
                            fields: Vec::new(),
                            hist: hist.clone(),
                            things: Vec::new(),
                            kinds,
                            ty_name: format_ident!("{}State", camel(&def)),
                            event_name: format_ident!("{}Event", camel(&def)),
                            fallible: false,
                            init: None,
                            before_name: format_ident!("before"),
                            ranges: Vec::new(),
                        });
                        states.len() - 1
                    }
                }
            };
            {
                let mut states = self.states.borrow_mut();
                if !states[s].fields.iter().any(|(n, _)| n == name) {
                    states[s].fields.push((name.to_string(), ty.clone()));
                }
                if !states[s].things.contains(&t) {
                    states[s].things.push(t);
                }
            }
            if let Some(k) = self.kept.borrow().iter().position(|c| c.thing == t && matches!(c.what, What::State(x) if x == s)) {
                return Ok(k);
            }
            let mut kept = self.kept.borrow_mut();
            kept.push(Kept {
                thing: t,
                key: (hist.key, "#state".into()),
                name: field_ident(thing_name),
                ty: Ty::State(s),
                init,
                what: What::State(s),
                doc: format!("`{thing_name}`: its state"),
            });
            return Ok(kept.len() - 1);
        }
        // with no set written, the type of its value as an event arrives (an event's field of
        // a set the program names: `Filter`), where its start is one of those too
        let probed = || -> Option<Ty> {
            let k = *self.kinds_of(&hist).first()?;
            let mut fields = Vec::new();
            for (f, _) in &self.m.kinds[k].fields {
                let fi = format_ident!("__in_{}", f);
                fields.push((f.to_string(), SV::rust(quote!(#fi), self.kind_field_ty(k, f, at).ok()?)));
            }
            let e = SV::Event(Rc::new(EventV { kind: k, fields, to: None }));
            let v = self.eval_def(d, &Moment::Heard { thing: t, event: e, send: false }).ok()?;
            if v.is_static() {
                return None;
            }
            let ty = self.ty_of_value(&v, at).ok()?;
            // a value or one id (`edit.which` or `Nobody`): an `Option`, the id `None`
            let ty = match (&init, &ty) {
                (SV::Tag(_), Ty::Tags(_) | Ty::Opt(_)) => ty,
                (SV::Tag(_), _) => Ty::Opt(Box::new(ty)),
                _ => ty,
            };
            self.to_rust(&init, &ty, at).is_ok().then_some(ty)
        };
        let ty = match &set {
            Some((e, env)) => self.ty_of_src(*e, env, thing_name, name)?,
            None => match probed() {
                Some(ty) => ty,
                None => self.ty_of_value(&init, at)?,
            },
        };
        let made = self.m.things[t].coll.is_some();
        let mut kept = self.kept.borrow_mut();
        kept.push(Kept {
            thing: t,
            key: (0, name.to_string()),
            name: if made { field_ident(name) } else { format_ident!("{}_{}", thing_name, name) },
            ty,
            init,
            what: What::Field(name.to_string(), hist),
            doc: format!("`{thing_name}.{name}`"),
        });
        Ok(kept.len() - 1)
    }

    /// Something kept for an expression over a history (a count, "one has arrived", a list).
    fn keep_form(&self, h: &Rc<Hist<'a>>, form: &str, what: impl FnOnce() -> What<'a>, ty: Ty, init: SV<'a>, at: Span) -> R<SV<'a>> {
        let t = h.owner;
        let k = (h.key, form.to_string());
        if let Some(i) = self.kept_for(t, &k) {
            return Ok(self.read_kept(i, form, &Moment::Now));
        }
        let _ = at;
        let thing_name = self.m.things[t].name;
        // named for the field it is kept for, when it is that field's (`count: events_in.len`)
        let field = self.fields_at.borrow().last().filter(|(x, _)| *x == t).map(|(_, f)| f.clone());
        let taken = |n: &str| self.kept.borrow().iter().any(|c| c.thing == t && c.name == n);
        let base = field.unwrap_or_else(|| form.to_string());
        let mut word = base.clone();
        let mut i = 1;
        while taken(&if self.m.things[t].coll.is_some() { word.clone() } else { format!("{thing_name}_{word}") }) {
            word = format!("{base}_{i}");
            i += 1;
        }
        let name = if self.m.things[t].coll.is_some() { field_ident(&word) } else { format_ident!("{}_{}", thing_name, word) };
        let doc = match (self.m.things[t].coll.is_some(), base == form) {
            (_, true) => format!("`{thing_name}`: {form}"),
            (true, false) => format!("`{base}`"),
            (false, false) => format!("`{thing_name}.{base}`"),
        };
        let mut kept = self.kept.borrow_mut();
        kept.push(Kept { thing: t, key: k, name, ty, init, what: what(), doc });
        let i = kept.len() - 1;
        drop(kept);
        Ok(self.read_kept(i, form, &Moment::Now))
    }

    fn count(&self, h: &Rc<Hist<'a>>, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        match m {
            Moment::Init => Ok(SV::Num(Num::Int(h.prefix.len() as i128))),
            // the machine's own steps, in its step: a count it keeps (`steps`), one more than
            // before (a count of events, which never reaches the most an `Int64` holds)
            Moment::Step { state, .. } if self.states.borrow()[*state].hist.key == h.key || self.steps_with(*state, h) => {
                let mut states = self.states.borrow_mut();
                if !states[*state].fields.iter().any(|(n, _)| n == "steps") {
                    states[*state].fields.push(("steps".into(), Ty::I64));
                }
                drop(states);
                Ok(SV::Rust(Rc::new(RustV { ts: quote!(steps), ty: Ty::I64, place: false, range: Some((1, COUNT_MOST)), shape: None })))
            }
            Moment::Step { .. } => not_built(at, "a count read in a machine's step"),
            _ => {
                let init = SV::Num(Num::Int(h.prefix.len() as i128));
                let hh = h.clone();
                self.keep_form(h, "count", move || What::Count(hh), Ty::I64, init, at)
            }
        }
    }

    // ------------------------------------------------------------ histories

    /// What `e` becomes as a member of `h`, if it fits.
    fn member(&self, h: &Hist<'a>, e: &SV<'a>, m: &Moment<'a>) -> R<Option<SV<'a>>> {
        let mut v = e.clone();
        for st in &h.stages {
            match st {
                Stage::Fit(p, body, env) => match self.pat(&v, p, env, m)? {
                    PatR::No => return Ok(None),
                    PatR::Yes(binds) => {
                        if let Some(b) = body {
                            v = self.eval(b, &env.locals(binds), m)?;
                        }
                    }
                    // a member that fits by a test of its fields as the program runs: where
                    // what it changes is being written, the change is made under that test
                    PatR::Rust { pat, guard: Some(g), binds } if self.guarding.get() && pat.to_string() == "_" => {
                        self.member_guards.borrow_mut().push(g);
                        if let Some(b) = body {
                            v = self.eval(b, &env.locals(binds), m)?;
                        }
                    }
                    // in a step, of a history that gains a member for each event the state steps
                    // on (and for no other): the event fits
                    PatR::Rust { binds, .. } if self.assume_fits.get() => {
                        if let Some(b) = body {
                            v = self.eval(b, &env.locals(binds), m)?;
                        }
                    }
                    PatR::Rust { .. } => return not_built(p.span, "a history whose members are chosen as the program runs"),
                },
                Stage::At { name, body, env, base, owner } => {
                    let at = SV::At(Rc::new(AtV { base: *base, owner: *owner, member: v, newest_of: None }));
                    v = self.eval(body, &env.locals(vec![(name.to_string(), at)]), m)?;
                }
                Stage::Enumerate { base, owner } => {
                    let at = SV::At(Rc::new(AtV { base: *base, owner: *owner, member: v.clone(), newest_of: None }));
                    v = SV::list(vec![at, v]);
                }
            }
        }
        Ok(Some(v))
    }

    /// The kinds of event a history gains a member for.
    fn kinds_of(&self, h: &Hist<'a>) -> Vec<usize> {
        let mut out = Vec::new();
        for k in 0..self.m.kinds.len() {
            if !self.m.kinds[k].user {
                continue;
            }
            let e = SV::Kind(k);
            match self.member(h, &e, &Moment::Init) {
                Ok(Some(_)) => out.push(k),
                Ok(None) => {}
                Err(err) => {
                    if std::env::var_os("GRAPH_APP_DEBUG").is_some() {
                        eprintln!("kinds_of {}: {}", self.m.kinds[k].name, err.message);
                    }
                }
            }
        }
        out
    }

    fn newest(&self, h: &Rc<Hist<'a>>, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        // (a position read as the newest member's says of which history)
        let mark = |v: SV<'a>| match v {
            SV::At(a) => SV::At(Rc::new(AtV { base: a.base, owner: a.owner, member: a.member.clone(), newest_of: Some(h.clone()) })),
            v => v,
        };
        match m {
            Moment::Init => Ok(h.prefix.last().cloned().unwrap_or(SV::NoneV)),
            Moment::Heard { thing, event, .. } if *thing == h.owner => match self.member(h, event, m)? {
                Some(v) => Ok(mark(v)),
                None => not_built(at, "the newest member of a history the event just heard is not part of"),
            },
            Moment::Step { state, event } => {
                if self.states.borrow()[*state].hist.key == h.key {
                    Ok(event.clone())
                } else if self.steps_with(*state, h) {
                    // a history that gains a member for each event the state steps on: the
                    // event as its member
                    self.assume_fits.set(true);
                    let v = self.member(h, event, m);
                    self.assume_fits.set(false);
                    match v? {
                        Some(v) => Ok(mark(v)),
                        None => not_built(at, "a machine's step that reads the newest member of a history it does not step with"),
                    }
                } else {
                    not_built(at, "a machine's step that reads the newest member of another history")
                }
            }
            _ => {
                *self.signal.borrow_mut() = Some(NeedsKeeping { hist: h.clone() });
                Err(Error::new(KEEP, at, "kept"))
            }
        }
    }

    /// Whether `h` gains a member for exactly the events state `s` steps on (its own history,
    /// or another of the same thing made from the same events: `steps`, `fit`).
    fn steps_with(&self, s: usize, h: &Hist<'a>) -> bool {
        let (things, kinds) = {
            let st = &self.states.borrow()[s];
            (st.things.clone(), st.kinds.clone())
        };
        // (any thing of the state: every one steps the same way)
        if !things.contains(&h.owner) {
            return false;
        }
        let ks = self.kinds_of(h);
        ks.len() == kinds.len() && kinds.iter().all(|k| ks.contains(k))
    }

    /// `before`: the value as it was when the newest member of `marker` (a history of the
    /// thing's, `over` with fewer members) arrived: one step earlier.
    fn before(&self, o: &Rc<Obj<'a>>, over: &str, marker: &Rc<Hist<'a>>, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        if !matches!(self.field(&self.obj_value(o), over, at, &Moment::Init)?, SV::Hist(_)) {
            return not_built(at, format!("`before` over `{over}`, which is not a history"));
        }
        let h = marker.clone();
        match m {
            Moment::Init => {
                self.before_read.set(true);
                Ok(SV::NoneV)
            }
            Moment::Step { state, .. } => {
                let ts = {
                    let st = &self.states.borrow()[*state];
                    if st.hosted() {
                        quote!(self)
                    } else {
                        let b = &st.before_name;
                        quote!(#b)
                    }
                };
                Ok(SV::State(Rc::new(StateV { ts, state: *state, over: Vec::new() })))
            }
            Moment::Heard { thing, send: false, .. } if Some(*thing) == o.thing.get() => {
                self.before_read.set(true);
                Ok(SV::Unknown("`before` while what is kept is worked out"))
            }
            Moment::Heard { thing, event, send: true } if Some(*thing) == o.thing.get() => {
                let fits = self.member(&h, event, m)?.is_some();
                if !fits {
                    return Ok(SV::Unknown("`before` read for an event the machine does not step on"));
                }
                let n = self.states.borrow().len();
                let Some(s) = (0..n).find(|&s| {
                    let (same, has) = {
                        let st = &self.states.borrow()[s];
                        (st.hist.key == h.key, st.things.contains(thing))
                    };
                    has && (same || self.steps_with(s, &h))
                }) else {
                    return not_built(at, "`before` of a thing that keeps no state");
                };
                self.befores.borrow_mut().insert(*thing);
                Ok(SV::State(Rc::new(StateV { ts: quote!(before), state: s, over: Vec::new() })))
            }
            _ => {
                *self.signal.borrow_mut() = Some(NeedsKeeping { hist: h });
                Err(Error::new(KEEP, at, "kept"))
            }
        }
    }

    // ------------------------------------------------------------ expressions

    fn eval(&self, e: &'a ast::Expr, env: &Env<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        use ast::ExprKind as K;
        match &e.kind {
            K::Number(n) => match (Num::parse(&n.text), &n.suffix) {
                (Some(x), None) => Ok(SV::Num(x)),
                _ => not_built(e.span, format!("the number `{}`", n.written())),
            },
            K::Text(t) => Ok(SV::Text(Rc::from(t.as_str()))),
            K::Bool(b) => Ok(SV::Bool(*b)),
            K::Name(n) => self.lookup(&n.name, env, e.span, m, 0),
            K::Outer { name, up } => self.lookup(&name.name, env, e.span, m, *up),
            K::Id { .. } => Ok(SV::NewId),
            K::Field { base, name } => {
                if name.name == "value" {
                    if let Some(v) = self.format(base, env, m)? {
                        return Ok(v);
                    }
                }
                let b = self.eval(base, env, m)?;
                // a history's members with their positions
                if let (SV::Hist(h), "enumerated") = (&b, name.name.as_str()) {
                    let mut prefix = Vec::new();
                    for (i, x) in h.prefix.iter().enumerate() {
                        prefix.push(SV::list(vec![SV::Num(Num::Int(i as i128)), x.clone()]));
                    }
                    let mut stages = h.stages.clone();
                    stages.push(Stage::Enumerate { base: h.key, owner: h.owner });
                    return Ok(SV::Hist(Rc::new(Hist { owner: h.owner, stages, prefix, key: key(e) })));
                }
                self.field(&b, &name.name, e.span, m)
            }
            K::Index { base, index } => {
                let b = self.eval(base, env, m)?;
                let i = self.eval(index, env, m)?;
                self.index(&b, &i, e.span, m)
            }
            K::Neg(x) => {
                let v = self.eval(x, env, m)?;
                match v {
                    SV::Num(Num::Int(i)) => Ok(SV::Num(Num::Int(-i))),
                    SV::Num(Num::Ratio(n, d)) => Ok(SV::Num(Num::Ratio(-n, d))),
                    other => {
                        let (ts, ty) = self.rust_num(&other, e.span)?;
                        Ok(SV::rust(quote!(-#ts), ty))
                    }
                }
            }
            K::Not(x) => {
                let v = self.eval(x, env, m)?;
                match v {
                    SV::Bool(b) => Ok(SV::Bool(!b)),
                    other => {
                        let ts = self.to_rust(&other, &Ty::Bool, e.span)?;
                        Ok(SV::rust(quote!(!#ts), Ty::Bool))
                    }
                }
            }
            K::Binary { op, left, right, .. } => self.binary(e, *op, left, right, env, m),
            K::Is { value, pattern } => {
                let v = self.eval(value, env, m)?;
                if let SV::Hist(h) = &v {
                    return self.any(h, pattern, env, e.span, m);
                }
                match self.pat(&v, pattern, env, m)? {
                    PatR::No => Ok(SV::Bool(false)),
                    PatR::Yes(_) => Ok(SV::Bool(true)),
                    PatR::Rust { pat, guard, .. } => {
                        let s = self.scrutinee(&v, e.span)?;
                        let g = guard.map(|g| quote!(if #g));
                        Ok(SV::rust(quote!(matches!(#s, #pat #g)), Ty::Bool))
                    }
                }
            }
            K::List { items, rest } => {
                let mut out = Vec::new();
                for x in items {
                    out.push(self.eval(x, env, m)?);
                }
                if let Some(r) = rest {
                    match self.eval(r, env, m)? {
                        SV::List(xs) => out.extend(xs.iter().cloned()),
                        SV::Hist(h) => return Ok(self.prefixed(&h, out, key(e))),
                        other if self.run_list(&other).is_some() => {
                            let mut ps: Vec<(bool, SV<'a>)> = out.into_iter().map(|v| (false, v)).collect();
                            ps.push((true, other));
                            return self.run_concat(ps, m, e.span);
                        }
                        _ => return not_built(r.span, "a list's rest that is not known when compiling"),
                    }
                }
                Ok(SV::list(out))
            }
            K::Concat { parts, .. } => {
                let mut out = Vec::new();
                let mut hist = None;
                for (pi, p) in parts.iter().enumerate() {
                    match p {
                        ast::Part::One(x) => {
                            if hist.is_some() {
                                return not_built(x.span, "a member after a history");
                            }
                            out.push(self.eval(x, env, m)?)
                        }
                        ast::Part::Spread(x) => match self.eval(x, env, m)? {
                            SV::List(xs) => {
                                if hist.is_some() {
                                    return not_built(x.span, "members after a history");
                                }
                                out.extend(xs.iter().cloned())
                            }
                            SV::Hist(h) => {
                                if hist.is_some() {
                                    return not_built(x.span, "two histories in one list");
                                }
                                hist = Some(h)
                            }
                            other if self.run_list(&other).is_some() && hist.is_none() => {
                                // a list worked out at run time: the whole list is
                                let mut ps: Vec<(bool, SV<'a>)> = out.drain(..).map(|v| (false, v)).collect();
                                ps.push((true, other));
                                for q in &parts[pi + 1..] {
                                    match q {
                                        ast::Part::One(y) => ps.push((false, self.eval(y, env, m)?)),
                                        ast::Part::Spread(y) => match self.eval(y, env, m)? {
                                            SV::List(ys) => ps.extend(ys.iter().cloned().map(|v| (false, v))),
                                            v => ps.push((true, v)),
                                        },
                                    }
                                }
                                return self.run_concat(ps, m, e.span);
                            }
                            _ => return not_built(x.span, "a part of a list not known when compiling"),
                        },
                    }
                }
                match hist {
                    Some(h) => Ok(self.prefixed(&h, out, key(e))),
                    None => Ok(SV::list(out)),
                }
            }
            K::Struct { entries } => self.literal(e, entries, env, m),
            K::ListFor(f) => self.list_for(e, f, env, m),
            K::Match { subject, arms } => self.eval_match(subject, arms, env, m),
            K::Range { from, to } => {
                let a = self.eval(from, env, m)?;
                let b = match to {
                    Some(t) => self.eval(t, env, m)?,
                    None => return not_built(e.span, "a range with no end"),
                };
                match (a, b) {
                    (SV::Num(Num::Int(a)), SV::Num(Num::Int(b))) => Ok(SV::list((a..b).map(|i| SV::Num(Num::Int(i))).collect())),
                    _ => not_built(e.span, "a range whose ends are not known when compiling"),
                }
            }
            K::In(x) => {
                // `in xs` as a value: the set of the members, kept as the list
                self.eval(x, env, m)
            }
            K::Slice { base, from, to } => self.slice(base, from.as_deref(), to.as_deref(), env, m, e.span),
            K::Subject => match self.subjects.borrow().last() {
                Some(v) => Ok(v.clone()),
                None => not_built(e.span, "a section's subject outside a test"),
            },
            _ => not_built(e.span, "this expression"),
        }
    }

    /// `(format: { text, with }).value`: Rust's `format!`.
    fn format(&self, base: &'a ast::Expr, env: &Env<'a>, m: &Moment<'a>) -> R<Option<SV<'a>>> {
        let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &base.kind else { return Ok(None) };
        let ast::ExprKind::Name(n) = &left.kind else { return Ok(None) };
        if n.name != "format" || !matches!(self.m.defs("format", env_is_lib(env)), Some((_, true))) {
            return Ok(None);
        }
        let ast::ExprKind::Struct { entries } = &right.kind else { return Ok(None) };
        let mut text = None;
        let mut with = None;
        for en in entries {
            if let ast::Entry::Statement(st) = en {
                match st.left.as_name().map(|n| n.name.as_str()) {
                    Some("text") => text = Some(&st.right),
                    Some("with") => with = Some(&st.right),
                    _ => {}
                }
            }
        }
        let (Some(text), Some(with)) = (text, with) else { return Ok(None) };
        let ast::ExprKind::Text(t) = &text.kind else { return not_built(text.span, "a format whose text is worked out") };
        let ast::ExprKind::List { items, rest: None } = &with.kind else { return not_built(with.span, "a format's values not written as a list") };
        let mut args = Vec::new();
        let mut all_known = true;
        for x in items {
            let v = self.eval(x, env, m)?;
            all_known &= matches!(v, SV::Text(_) | SV::Num(Num::Int(_)));
            args.push(v);
        }
        if all_known && !t.contains(':') {
            let mut out = String::new();
            let mut it = args.iter();
            let mut chars = t.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '{' && chars.peek() == Some(&'}') {
                    chars.next();
                    match it.next() {
                        Some(SV::Text(s)) => out.push_str(s),
                        Some(SV::Num(Num::Int(i))) => out.push_str(&i.to_string()),
                        _ => {}
                    }
                } else if (c == '{' || c == '}') && chars.peek() == Some(&c) {
                    chars.next();
                    out.push(c);
                } else {
                    out.push(c);
                }
            }
            return Ok(Some(SV::Text(Rc::from(out.as_str()))));
        }
        // each value put in its hole, a plain name written inside it
        let mut fmt = String::new();
        let mut rest_args = Vec::new();
        let mut it = args.iter();
        let mut chars = t.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '{' && chars.peek() != Some(&'{') {
                let mut spec = String::new();
                for d in chars.by_ref() {
                    if d == '}' {
                        break;
                    }
                    spec.push(d);
                }
                let Some(a) = it.next() else { return not_built(text.span, "a format with more holes than values") };
                let r = self.text_arg(a, text.span)?;
                match (&r, spec.is_empty() || spec.starts_with(':')) {
                    (Arg::Ident(i), true) => fmt.push_str(&format!("{{{i}{spec}}}")),
                    (Arg::Lit(s) | Arg::Float(s, _), true) if spec.is_empty() => fmt.push_str(&s.replace('{', "{{").replace('}', "}}")),
                    _ => {
                        fmt.push_str(&format!("{{{spec}}}"));
                        rest_args.push(r.tokens());
                    }
                }
            } else if c == '{' {
                chars.next();
                fmt.push_str("{{");
            } else if c == '}' && chars.peek() == Some(&'}') {
                chars.next();
                fmt.push_str("}}");
            } else {
                fmt.push(c);
            }
        }
        Ok(Some(SV::rust(quote!(format!(#fmt #(, #rest_args)*)), Ty::Str)))
    }

    /// A value put in a hole of a format: a plain name is written inside the hole.
    fn text_arg(&self, v: &SV<'a>, at: Span) -> R<Arg> {
        match v {
            SV::Text(s) => Ok(Arg::Lit(s.to_string())),
            SV::Num(Num::Int(i)) => Ok(Arg::Lit(i.to_string())),
            SV::Rust(r) if matches!(r.ty, Ty::Texts(_)) => {
                let ts = &r.ts;
                Ok(Arg::Expr(quote!(#ts.as_str())))
            }
            // a float known when compiling: written as Rust writes it
            SV::Rust(r) if r.ty == Ty::F64 && lit_f64(v).is_some() => Ok(Arg::Float(format!("{}", lit_f64(v).unwrap()), r.ts.clone())),
            SV::Rust(r) => {
                let s = r.ts.to_string();
                if s.chars().all(|c| c.is_alphanumeric() || c == '_') && !s.is_empty() {
                    Ok(Arg::Ident(s))
                } else {
                    Ok(Arg::Expr(r.ts.clone()))
                }
            }
            other => {
                let ty = self.ty_of_value(other, at)?;
                Ok(Arg::Expr(self.to_rust(other, &ty, at)?))
            }
        }
    }

    fn binary(&self, e: &'a ast::Expr, op: ast::BinOp, left: &'a ast::Expr, right: &'a ast::Expr, env: &Env<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        use ast::BinOp as B;
        match op {
            B::Both => return self.narrow(e, env, m),
            B::Either => {
                return not_built(e.span, "a set used as a value (`A | B`)");
            }
            _ => {}
        }
        if let Some(v) = self.parity(op, left, right, env, m)? {
            return Ok(v);
        }
        let a = self.eval(left, env, m)?;
        if op == B::Otherwise {
            return match &a {
                SV::NoneV => self.eval(right, env, m),
                SV::Rust(r) => match &r.ty {
                    Ty::Opt(inner) => {
                        let inner = (**inner).clone();
                        let b = self.eval(right, env, m)?;
                        let bt = self.to_rust(&b, &inner, right.span)?;
                        let at = &r.ts;
                        Ok(SV::rust(quote!(#at.unwrap_or(#bt)), inner))
                    }
                    _ => Ok(a.clone()),
                },
                SV::Cases(_) => not_built(e.span, "`??` after a value chosen as the program runs"),
                _ => Ok(a.clone()),
            };
        }
        if matches!(op, B::And | B::Or) {
            if let SV::Bool(x) = a {
                return match (op, x) {
                    (B::And, false) => Ok(SV::Bool(false)),
                    (B::Or, true) => Ok(SV::Bool(true)),
                    _ => self.eval(right, env, m),
                };
            }
        }
        let b = self.eval(right, env, m)?;
        // a side the Rust cannot have here: so is the result (what reads it is not written)
        for x in [&a, &b] {
            if let SV::Unknown(w) = x {
                return Ok(SV::Unknown(w));
            }
        }
        // floats known when compiling: worked out now, as Rust would at run time
        if let (Some(x), Some(y)) = (lit_f64(&a), lit_f64(&b)) {
            if [&a, &b].iter().any(|v| matches!(v, SV::Rust(r) if r.ty == Ty::F64)) {
                use ast::Compare as C;
                let folded = match op {
                    B::Compare(c) => Some(SV::Bool(match c {
                        C::Eq => x == y,
                        C::Ne => x != y,
                        C::Lt => x < y,
                        C::Le => x <= y,
                        C::Gt => x > y,
                        C::Ge => x >= y,
                    })),
                    B::Add | B::Sub | B::Mul | B::Div => {
                        let r = match op {
                            B::Add => x + y,
                            B::Sub => x - y,
                            B::Mul => x * y,
                            _ => x / y,
                        };
                        r.is_finite().then(|| SV::rust(Literal::f64_unsuffixed(r).into_token_stream(), Ty::F64))
                    }
                    _ => None,
                };
                if let Some(v) = folded {
                    return Ok(v);
                }
            }
        }
        match (op, &a, &b) {
            (B::Compare(c), x, y) if x.is_static() && y.is_static() => {
                if let Some(r) = static_compare(c, x, y) {
                    return Ok(SV::Bool(r));
                }
            }
            (_, SV::Num(x), SV::Num(y)) => {
                if let Some(v) = static_arith(op, *x, *y) {
                    return Ok(SV::Num(v));
                }
            }
            (B::And | B::Or, _, SV::Bool(y)) => {
                return Ok(match (op, y) {
                    (B::And, true) | (B::Or, false) => a.clone(),
                    (B::And, false) => SV::Bool(false),
                    _ => SV::Bool(true),
                });
            }
            _ => {}
        }
        if matches!(a, SV::Obj(_)) || matches!(b, SV::Obj(_)) {
            return self.operator(e, op, a, b, m);
        }
        match op {
            B::And | B::Or => {
                let x = self.to_rust(&a, &Ty::Bool, left.span)?;
                let y = self.to_rust(&b, &Ty::Bool, right.span)?;
                Ok(SV::rust(if op == B::And { quote!(#x && #y) } else { quote!(#x || #y) }, Ty::Bool))
            }
            B::Compare(c) => {
                // (two of one type are compared as they are: no widening)
                let ty = match (self.ty_of_value(&a, e.span), self.ty_of_value(&b, e.span)) {
                    (Ok(x), Ok(y)) if x == y && !a.is_static() && !b.is_static() => x,
                    _ => self.common_ty(&a, &b, e.span)?,
                };
                if ty == Ty::Numeric {
                    return self.numeric_compare(c, &a, &b, e.span);
                }
                let x = operand(&self.to_rust(&a, &ty, left.span)?, 8, false);
                let y = operand(&self.to_rust(&b, &ty, right.span)?, 8, true);
                let o = compare_op(c);
                Ok(SV::rust(quote!(#x #o #y), Ty::Bool))
            }
            B::Add | B::Sub | B::Mul | B::Div | B::Rem => {
                let ty = self.common_ty(&a, &b, e.span)?;
                if matches!(ty, Ty::Str) && op == B::Add {
                    let x = self.to_rust(&a, &Ty::Str, left.span)?;
                    let y = self.borrowed(&b, right.span)?;
                    return Ok(SV::rust(quote!(#x + #y), Ty::Str));
                }
                let x = self.to_rust(&a, &ty, left.span)?;
                let y = self.to_rust(&b, &ty, right.span)?;
                if ty == Ty::Numeric {
                    // `None` where a `Float32` meets a `Float64`: the value has none
                    let m = match op {
                        B::Add => quote!(plus),
                        B::Sub => quote!(minus),
                        B::Mul => quote!(times),
                        _ => return not_built(e.span, "a division of numbers of the library's `Numeric`"),
                    };
                    self.fallible.set(true);
                    self.fallible_why.borrow_mut().insert("a `Float32` met a `Float64`");
                    return Ok(SV::rust(quote!(#x.#m(#y)?), ty));
                }
                let p = if matches!(op, B::Add | B::Sub) { 9 } else { 10 };
                // whole numbers are exact: Rust's operation where the operands' ranges say the
                // result is an `Int64`, else a checked one, and no value past it (a refusal)
                if ty == Ty::I64 {
                    let (ra, rb) = (self.range(&a), self.range(&b));
                    let r = match (op, ra, rb) {
                        (B::Add | B::Sub | B::Mul, Some(x), Some(y)) => interval(op, x, y),
                        // `rem_euclid` by a known number other than 0 and -1: within it
                        (B::Rem, _, Some((y, y2))) if y == y2 && y != 0 && y != -1 => Some((0, y.abs() - 1)),
                        _ => None,
                    };
                    let fits = r.is_some_and(|(lo, hi)| lo >= i128::from(i64::MIN) && hi <= i128::from(i64::MAX));
                    let ts = if fits {
                        let (x, y) = (operand(&x, p, false), operand(&y, p, true));
                        match op {
                            B::Add => quote!(#x + #y),
                            B::Sub => quote!(#x - #y),
                            B::Mul => quote!(#x * #y),
                            B::Rem => quote!(#x.rem_euclid(#y)),
                            _ => return not_built(e.span, "a division of whole numbers"),
                        }
                    } else {
                        let x = operand(&x, 11, false);
                        let m = match op {
                            B::Add => quote!(checked_add),
                            B::Sub => quote!(checked_sub),
                            B::Mul => quote!(checked_mul),
                            B::Rem => quote!(checked_rem_euclid),
                            _ => return not_built(e.span, "a division of whole numbers"),
                        };
                        self.refuse_none(quote!(#x.#m(#y)), "a whole number past `Int64`", e.span)?
                    };
                    return Ok(SV::Rust(Rc::new(RustV { ts, ty, place: false, range: r.filter(|_| fits), shape: None })));
                }
                let (x, y) = (operand(&x, p, false), operand(&y, p, true));
                let ts = match op {
                    B::Add => quote!(#x + #y),
                    B::Sub => quote!(#x - #y),
                    B::Mul => quote!(#x * #y),
                    B::Div if ty == Ty::F64 => quote!(#x / #y),
                    _ => return not_built(e.span, "a division of whole numbers"),
                };
                Ok(SV::rust(ts, ty))
            }
            _ => not_built(e.span, format!("the operator `{}`", op.text())),
        }
    }

    /// `a + b` where a side is a struct: the field `add` of the sides
    /// (`(a.add: { left: a, right: b }).value`). Both sides are asked: one that has it answers,
    /// and two that have it must have the same.
    fn operator(&self, e: &'a ast::Expr, op: ast::BinOp, a: SV<'a>, b: SV<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        use ast::BinOp as B;
        let name = match op {
            B::Add => "add",
            B::Sub => "sub",
            B::Mul => "mul",
            B::Div => "div",
            B::Rem => "rem",
            _ => return not_built(e.span, format!("the operator `{}` of a struct", op.text())),
        };
        let has = |v: &SV<'a>| match v {
            SV::Obj(o) => self.field_def(o, name).map(|d| d.piece().map(|p| key(p.lit))),
            _ => None,
        };
        let (ha, hb) = (has(&a), has(&b));
        let from = match (&ha, &hb) {
            (Some(x), Some(y)) if x != y => return not_built(e.span, format!("two sides with different `{name}`s")),
            (Some(_), _) => &a,
            (_, Some(_)) => &b,
            _ => return not_built(e.span, format!("an operator of a struct with no `{name}`")),
        };
        let SV::Obj(f) = self.field(from, name, e.span, m)? else {
            return not_built(e.span, format!("a `{name}` that is not a struct"));
        };
        let given = vec![("left".to_string(), a.clone()), ("right".to_string(), b.clone())];
        let o = Rc::new(Obj { pieces: f.pieces.clone(), thing: StdCell::new(None), given });
        self.obj_field(&o, "value", e.span, m)
    }

    /// The whole numbers a value worked out at run time can be: from what is known of it (a
    /// test that chose the arm it is in, the operation that made it), else from its Rust type.
    fn range(&self, v: &SV<'a>) -> Option<(i128, i128)> {
        match v {
            SV::Num(Num::Int(i)) => Some((*i, *i)),
            SV::Rust(r) => {
                if let Some(x) = r.range {
                    return Some(x);
                }
                let key = r.ts.to_string();
                if let Some((_, lo, hi)) = self.facts.borrow().iter().rev().find(|(k, _, _)| *k == key) {
                    return Some((*lo, *hi));
                }
                Some(match r.ty {
                    Ty::I32 => (i128::from(i32::MIN), i128::from(i32::MAX)),
                    Ty::I64 => (i128::from(i64::MIN), i128::from(i64::MAX)),
                    Ty::U16 => (0, i128::from(u16::MAX)),
                    Ty::U32 => (0, i128::from(u32::MAX)),
                    // a length, as a count of events, is at most `COUNT_MOST`
                    Ty::Usize => (0, COUNT_MOST),
                    _ => return None,
                })
            }
            SV::Cases(c) => {
                let mut out: Option<(i128, i128)> = None;
                for (_, _, x) in &c.arms {
                    let (lo, hi) = self.range(x)?;
                    out = Some(out.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
                }
                out
            }
            _ => None,
        }
    }

    /// `opt`, an `Option` that is `None` where the value has none, as the value: in a
    /// machine's step, the step has none (`?`: from then on every event is refused); else
    /// the handled event is refused, with a refusal named for the field being worked out.
    fn refuse_none(&self, opt: TokenStream, why: &'static str, at: Span) -> R<TokenStream> {
        if self.in_step.get() {
            self.fallible.set(true);
            self.fallible_why.borrow_mut().insert(why);
            return Ok(quote!(#opt?));
        }
        let (thing, field) = match self.fields_at.borrow().last() {
            Some((t, f)) => (self.m.things[*t].name.to_string(), f.clone()),
            None => ("program".to_string(), "value".to_string()),
        };
        let name = format_ident!("{}_{}_NONE", crate::upper_snake(&thing), crate::upper_snake(&field));
        let mut rs = self.refusals.borrow_mut();
        if !rs.iter().any(|r| r.0 == name) {
            let (line, col) = ast::line_col(at);
            rs.push((name.clone(), thing, field, why, line as u32, col as u32));
        }
        Ok(quote!(#opt.ok_or(#name)?))
    }

    /// `h.len % 2` matched on: whether `h` has an odd number of members, kept as one `bool`
    /// flipped by each (rule 14), matched as `0` (`false`) or `1` (`true`).
    fn parity_subject(&self, subject: &'a ast::Expr, env: &Env<'a>, m: &Moment<'a>) -> R<Option<SV<'a>>> {
        if matches!(m, Moment::Init | Moment::Step { .. }) {
            return Ok(None);
        }
        let ast::ExprKind::Binary { op: ast::BinOp::Rem, left: l, right: two, .. } = &subject.kind else { return Ok(None) };
        let ast::ExprKind::Field { base, name } = &l.kind else { return Ok(None) };
        if name.name != "len" || !matches!(self.eval(two, env, m)?, SV::Num(Num::Int(2))) {
            return Ok(None);
        }
        let SV::Hist(h) = self.eval(base, env, m)? else { return Ok(None) };
        let init = SV::Bool(h.prefix.len() % 2 == 1);
        let hh = h.clone();
        let v = self.keep_form(&h, "odd", move || What::Odd(hh), Ty::Bool, init, subject.span)?;
        Ok(Some(match v {
            SV::Rust(r) => SV::Rust(Rc::new(RustV { ts: r.ts.clone(), ty: Ty::Odd, place: r.place, range: None, shape: None })),
            SV::Bool(b) => SV::Num(Num::Int(i128::from(b))),
            other => other,
        }))
    }

    /// `h.len % 2 == r` over a history (`r` 0 or 1): whether it has an odd number of members,
    /// kept as one `bool` flipped by each member, not as a count.
    fn parity(&self, op: ast::BinOp, left: &'a ast::Expr, right: &'a ast::Expr, env: &Env<'a>, m: &Moment<'a>) -> R<Option<SV<'a>>> {
        let ast::BinOp::Compare(c @ (ast::Compare::Eq | ast::Compare::Ne)) = op else { return Ok(None) };
        if matches!(m, Moment::Init | Moment::Step { .. }) {
            return Ok(None);
        }
        let ast::ExprKind::Binary { op: ast::BinOp::Rem, left: l, right: two, .. } = &left.kind else { return Ok(None) };
        let ast::ExprKind::Field { base, name } = &l.kind else { return Ok(None) };
        if name.name != "len" || !matches!(self.eval(two, env, m)?, SV::Num(Num::Int(2))) {
            return Ok(None);
        }
        let odd = match self.eval(right, env, m)? {
            SV::Num(Num::Int(1)) => true,
            SV::Num(Num::Int(0)) => false,
            _ => return Ok(None),
        };
        let SV::Hist(h) = self.eval(base, env, m)? else { return Ok(None) };
        let init = SV::Bool(h.prefix.len() % 2 == 1);
        let hh = h.clone();
        let v = self.keep_form(&h, "odd", move || What::Odd(hh), Ty::Bool, init, left.span)?;
        let SV::Rust(r) = &v else { return Ok(Some(v)) };
        let ts = &r.ts;
        Ok(Some(if odd == (c == ast::Compare::Eq) { v.clone() } else { SV::rust(quote!(!#ts), Ty::Bool) }))
    }

    /// `a op b` where one of the two is a `Numeric` worked out at run time and the other an
    /// exact number known when compiling: compared exactly, a NaN comparing as nothing.
    fn numeric_compare(&self, c: ast::Compare, a: &SV<'a>, b: &SV<'a>, at: Span) -> R<SV<'a>> {
        use ast::Compare as C;
        let (x, k, c) = match (a, b) {
            (SV::Num(k), x) => (x, *k, match c { C::Lt => C::Gt, C::Le => C::Ge, C::Gt => C::Lt, C::Ge => C::Le, o => o }),
            (x, SV::Num(k)) => (x, *k, c),
            _ => return not_built(at, "a comparison of two numbers of the library's `Numeric` worked out at run time"),
        };
        let xs = match x {
            SV::Rust(r) => r.ts.clone(),
            other => self.to_rust(other, &Ty::Numeric, at)?,
        };
        let (n, d) = k.parts();
        let (n, d) = (Literal::i128_unsuffixed(n), Literal::i128_unsuffixed(d));
        let o = quote!(::core::cmp::Ordering);
        let pat = match c {
            C::Eq => quote!(Some(#o::Equal)),
            C::Lt => quote!(Some(#o::Less)),
            C::Le => quote!(Some(#o::Less | #o::Equal)),
            C::Gt => quote!(Some(#o::Greater)),
            C::Ge => quote!(Some(#o::Greater | #o::Equal)),
            C::Ne => return Ok(SV::rust(quote!(!matches!(#xs.cmp_ratio(#n, #d), Some(#o::Equal))), Ty::Bool)),
        };
        Ok(SV::rust(quote!(matches!(#xs.cmp_ratio(#n, #d), #pat)), Ty::Bool))
    }

    /// The Rust type two operands are worked out in.
    fn common_ty(&self, a: &SV<'a>, b: &SV<'a>, at: Span) -> R<Ty> {
        let ta = self.ty_of_value(a, at).ok();
        let tb = self.ty_of_value(b, at).ok();
        // an exact number known when compiling that meets a float is a float of that kind
        match (a, b, &ta, &tb) {
            (SV::Num(_), _, _, Some(Ty::F64)) | (_, SV::Num(_), Some(Ty::F64), _) => return Ok(Ty::F64),
            _ => {}
        }
        Ok(match (ta, tb) {
            (Some(Ty::Numeric), _) | (_, Some(Ty::Numeric)) => Ty::Numeric,
            (Some(Ty::F64), _) | (_, Some(Ty::F64)) => Ty::F64,
            (Some(Ty::Str), _) | (_, Some(Ty::Str)) => Ty::Str,
            (Some(Ty::I32), Some(Ty::I32)) => Ty::I64,
            (Some(t), None) | (None, Some(t)) => t,
            (Some(Ty::I64 | Ty::I32), Some(Ty::I64 | Ty::I32)) => Ty::I64,
            (Some(t), Some(u)) if t == u => t,
            (Some(Ty::Opt(t)), Some(u)) | (Some(u), Some(Ty::Opt(t))) if *t == u => Ty::Opt(t),
            (Some(t), Some(_)) => t,
            (None, None) => return not_built(at, "an operation on two values whose types are not known"),
        })
    }

    fn rust_num(&self, v: &SV<'a>, at: Span) -> R<(TokenStream, Ty)> {
        let ty = self.ty_of_value(v, at)?;
        Ok((self.to_rust(v, &ty, at)?, ty))
    }

    /// `A: { … }`: an event of a kind, a value of a definition.
    fn narrow(&self, e: &'a ast::Expr, env: &Env<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        // the leftmost operand
        let mut ops = Vec::new();
        flatten_both(e, &mut ops);
        let first = self.eval(ops[0], env, m)?;
        match first {
            SV::Kind(k) => {
                let mut fields: Vec<(String, SV<'a>)> = Vec::new();
                let mut to = None;
                // inside the braces, the kind's own fields hide the names outside
                let mut names: Vec<String> = self.m.kinds[k].fields.iter().map(|(f, _)| f.to_string()).collect();
                names.extend(["id".to_string(), "to".to_string()]);
                let env = &env.push(FrameKind::Names(names));
                for x in &ops[1..] {
                    let ast::ExprKind::Struct { entries } = &x.kind else {
                        return not_built(x.span, "an event narrowed by something other than braces");
                    };
                    for en in entries {
                        match en {
                            ast::Entry::Statement(st) => {
                                let Some(n) = st.left.as_name() else { continue };
                                let v = self.eval(&st.right, env, m)?;
                                if n.name == "to" {
                                    to = Some(v);
                                } else if n.name != "id" {
                                    fields.retain(|(f, _)| *f != n.name);
                                    fields.push((n.name.clone(), v));
                                }
                            }
                            ast::Entry::Copy { span, .. } => return not_built(*span, "a copy inside an event narrowed by its kind"),
                        }
                    }
                }
                Ok(SV::Event(Rc::new(EventV { kind: k, fields: self.kind_order(k, fields), to })))
            }
            _ => {
                let mut pieces = Vec::new();
                let mut given = Vec::new();
                for x in &ops {
                    // an operand worked out to a struct value (`(volts - zero) / sensitivity`,
                    // `{ ..a, … }`): its pieces and the fields given it
                    let written = match &x.kind {
                        ast::ExprKind::Name(_) => true,
                        ast::ExprKind::Struct { entries } => !entries.iter().any(|en| matches!(en, ast::Entry::Copy { .. })),
                        _ => false,
                    };
                    if !written {
                        match self.eval(x, env, m)? {
                            SV::Obj(o) => {
                                pieces.extend(o.pieces.iter().cloned());
                                given.extend(o.given.iter().cloned());
                                continue;
                            }
                            other => return not_built(x.span, format!("a struct narrowed by {}", describe(&other))),
                        }
                    }
                    let mut lits = Vec::new();
                    self.m.literals(x, env_is_lib(env), &mut lits, 0);
                    for (l, origin, lib) in lits {
                        let mut p = Piece::of(l, origin, lib);
                        if origin.is_none() {
                            p.env = env.clone();
                        }
                        pieces.push(p);
                    }
                }
                Ok(SV::Obj(Rc::new(Obj { pieces, thing: StdCell::new(None), given })))
            }
        }
    }

    /// An event's fields in the order its kind writes them.
    fn kind_order(&self, k: usize, mut fields: Vec<(String, SV<'a>)>) -> Vec<(String, SV<'a>)> {
        let mut out = Vec::new();
        for (f, _) in &self.m.kinds[k].fields {
            if let Some(i) = fields.iter().position(|(n, _)| n == f) {
                out.push(fields.remove(i));
            }
        }
        out.extend(fields);
        out
    }

    /// `{ … }`: a copy of an event or of a state with fields written over it, or a struct.
    fn literal(&self, e: &'a ast::Expr, entries: &'a [ast::Entry], env: &Env<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        let copy = entries.iter().find_map(|en| match en {
            ast::Entry::Copy { from, .. } => Some(from),
            _ => None,
        });
        if let Some(from) = copy {
            let base = self.eval(from, env, m)?;
            // inside the braces, every field copied is a name (`^x` the one it hides), except
            // one of the spelling of the name written after `..`, which keeps the meaning it
            // has outside them (OPEN_QUESTIONS 101)
            let root = from.root_name().map(|n| n.name.as_str());
            let not_root = |f: &str| Some(f) != root;
            let inner = match &base {
                SV::Thing(_) | SV::Obj(_) => {
                    let o = match &base {
                        SV::Thing(t) => self.m.things[*t].obj.clone(),
                        SV::Obj(o) => o.clone(),
                        _ => unreachable!(),
                    };
                    let hides = root.filter(|r| self.has_field(&o, r));
                    let inner = env.push(FrameKind::Obj(o));
                    match hides {
                        Some(r) => {
                            let outer = match &from.kind {
                                ast::ExprKind::Name(_) => base.clone(),
                                _ => self.lookup(r, env, from.span, m, 0)?,
                            };
                            inner.locals(vec![(r.to_string(), outer)])
                        }
                        None => inner,
                    }
                }
                SV::Event(ev) => {
                    let mut binds: Vec<(String, SV<'a>)> = ev.fields.clone();
                    binds.push(("id".into(), SV::Kind(ev.kind)));
                    if let Some(t) = &ev.to {
                        binds.push(("to".into(), t.clone()));
                    }
                    binds.retain(|(f, _)| not_root(f));
                    env.locals(binds)
                }
                SV::State(sv) => {
                    let names: Vec<String> = self.states.borrow()[sv.state].fields.iter().map(|(f, _)| f.clone()).collect();
                    let mut binds = Vec::new();
                    for f in names.into_iter().filter(|f| not_root(f)) {
                        let v = self.state_field(sv, &f, e.span)?;
                        binds.push((f, v));
                    }
                    env.locals(binds)
                }
                SV::Rust(r) if matches!(r.ty, Ty::Plain(_)) => {
                    let Ty::Plain(p) = r.ty else { unreachable!() };
                    let names: Vec<String> = self.plains.borrow()[p].fields.iter().map(|(f, _)| f.clone()).collect();
                    let mut binds = Vec::new();
                    for f in names.into_iter().filter(|f| not_root(f)) {
                        let v = self.field(&base, &f, e.span, m)?;
                        binds.push((f, v));
                    }
                    env.locals(binds)
                }
                _ => env.clone(),
            };
            let mut over = Vec::new();
            let mut to = None;
            for en in entries {
                if let ast::Entry::Statement(st) = en {
                    let Some(n) = st.left.as_name() else { continue };
                    let v = self.eval(&st.right, &inner, m)?;
                    if n.name == "to" {
                        to = Some(v);
                    } else {
                        over.push((n.name.clone(), v));
                    }
                }
            }
            return match base {
                SV::Event(ev) => {
                    let mut fields = ev.fields.clone();
                    for (n, v) in over {
                        match fields.iter_mut().find(|(f, _)| *f == n) {
                            Some(slot) => slot.1 = v,
                            None => fields.push((n, v)),
                        }
                    }
                    Ok(SV::Event(Rc::new(EventV { kind: ev.kind, fields, to: to.or_else(|| ev.to.clone()) })))
                }
                SV::State(s) => {
                    let mut o = s.over.clone();
                    o.extend(over);
                    Ok(SV::State(Rc::new(StateV { ts: s.ts.clone(), state: s.state, over: o })))
                }
                // the value itself over its history without the newest member: the value
                // one member earlier (`before`)
                SV::Thing(_) | SV::Obj(_) => {
                    let o = match &base {
                        SV::Thing(t) => self.m.things[*t].obj.clone(),
                        SV::Obj(o) => o.clone(),
                        _ => unreachable!(),
                    };
                    if let [(f, SV::Shorter(h, marker))] = over.as_slice() {
                        if let SV::Hist(h0) = self.field(&base, f, e.span, &Moment::Init)? {
                            if h0.key == h.key && h0.owner == h.owner {
                                return self.before(&o, f, marker, e.span, m);
                            }
                        }
                    }
                    if matches!(base, SV::Thing(_)) {
                        return not_built(e.span, "a copy of a thing with fields written over it");
                    }
                    // a struct value: the same pieces, the fields written given over them
                    let mut given = o.given.clone();
                    given.extend(over);
                    Ok(SV::Obj(Rc::new(Obj { pieces: o.pieces.clone(), thing: StdCell::new(None), given })))
                }
                // a struct the program defines, worked out at run time: Rust's struct update
                SV::Rust(r) if matches!(r.ty, Ty::Plain(_)) => {
                    let Ty::Plain(p) = r.ty else { unreachable!() };
                    let (name, fields) = {
                        let ps = self.plains.borrow();
                        (ps[p].name.clone(), ps[p].fields.clone())
                    };
                    let mut fs = Vec::new();
                    for (f, x) in &over {
                        let Some((_, fty)) = fields.iter().find(|(n, _)| n == f) else {
                            return not_built(e.span, format!("a copy of a `{name}` with `{f}`, which it has not"));
                        };
                        let xs = self.to_rust_in(x, fty, m, e.span)?;
                        let fi = field_ident(f);
                        fs.push(quote!(#fi: #xs));
                    }
                    if fields.iter().all(|(f, _)| over.iter().any(|(n, _)| n == f)) {
                        return Ok(SV::rust(quote!(#name { #(#fs),* }), r.ty.clone()));
                    }
                    let b = self.to_rust(&SV::Rust(r.clone()), &r.ty, e.span)?;
                    let mut set = Vec::new();
                    for (f, x) in &over {
                        let fty = fields.iter().find(|(n, _)| n == f).map(|(_, t)| t.clone()).unwrap();
                        set.push((field_ident(f), self.to_rust_in(x, &fty, m, e.span)?));
                    }
                    let shape = Some(Rc::new(Shape::Update { base: b.to_string(), over: set }));
                    Ok(SV::Rust(Rc::new(RustV { ts: quote!(#name { #(#fs,)* ..#b }), ty: r.ty.clone(), place: false, range: None, shape })))
                }
                SV::NoneV => not_built(e.span, "a copy of `None`"),
                _ => not_built(e.span, "a copy of this value"),
            };
        }
        let piece = Piece { lit: e, entries, env: env.clone(), origin: None, lib: env_is_lib(env) };
        Ok(SV::Obj(Rc::new(Obj { pieces: vec![piece], thing: StdCell::new(None), given: Vec::new() })))
    }

    fn prefixed(&self, h: &Rc<Hist<'a>>, first: Vec<SV<'a>>, k: usize) -> SV<'a> {
        let mut prefix = first;
        prefix.extend(h.prefix.iter().cloned());
        SV::Hist(Rc::new(Hist { owner: h.owner, stages: h.stages.clone(), prefix, key: k }))
    }

    fn list_for(&self, e: &'a ast::Expr, f: &'a ast::For, env: &Env<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        if f.fields || f.clauses.len() != 1 {
            return not_built(e.span, "a `for` of several parts, or over a struct's fields");
        }
        let c = &f.clauses[0];
        // `[body for n in 0..h.len]`: one member per member of `h`, made as it arrives
        if let (ast::ExprKind::Range { from, to: Some(to) }, ast::PatternKind::Name(n)) = (&c.list.kind, &c.pattern.kind) {
            if let ast::ExprKind::Field { base, name } = &to.kind {
                if name.name == "len" && c.member.is_none() && matches!(self.eval(from, env, m)?, SV::Num(Num::Int(0))) {
                    if let SV::Hist(h) = self.eval(base, env, m)? {
                        let mut prefix = Vec::new();
                        for x in &h.prefix {
                            let at = SV::At(Rc::new(AtV { base: h.key, owner: h.owner, member: x.clone(), newest_of: None }));
                            prefix.push(self.eval(&f.body, &env.locals(vec![(n.name.clone(), at)]), m)?);
                        }
                        let mut stages = h.stages.clone();
                        stages.push(Stage::At { name: n.name.as_str(), body: &f.body, env: env.clone(), base: h.key, owner: h.owner });
                        return Ok(SV::Hist(Rc::new(Hist { owner: h.owner, stages, prefix, key: key(e) })));
                    }
                }
            }
        }
        let list = self.eval(&c.list, env, m)?;
        // over a list, `x: P in xs` is the member narrowed
        let cpat: &'a ast::Pattern = c.member.as_ref().unwrap_or(&c.pattern);
        let body = match (&f.body.kind, &cpat.kind) {
            (ast::ExprKind::Name(b), ast::PatternKind::Name(p)) if b.name == p.name => None,
            (ast::ExprKind::Name(b), ast::PatternKind::Within { pattern, .. }) if matches!(&pattern.kind, ast::PatternKind::Name(p) if p.name == b.name) => None,
            _ => Some(&*f.body),
        };
        if let Some(it) = self.run_list(&list) {
            return self.iter_for(it, cpat, body, env, m, c.span);
        }
        match list {
            SV::Hist(h) => {
                let mut prefix = Vec::new();
                for x in &h.prefix {
                    match self.pat(x, cpat, env, m)? {
                        PatR::Yes(b) => prefix.push(match body {
                            Some(bd) => self.eval(bd, &env.locals(b), m)?,
                            None => x.clone(),
                        }),
                        PatR::No => {}
                        PatR::Rust { .. } => return not_built(c.span, "a member chosen as the program runs"),
                    }
                }
                let mut stages = h.stages.clone();
                stages.push(Stage::Fit(cpat, body, env.clone()));
                Ok(SV::Hist(Rc::new(Hist { owner: h.owner, stages, prefix, key: key(e) })))
            }
            SV::List(xs) => {
                let mut out = Vec::new();
                for x in xs.iter() {
                    match self.pat(x, cpat, env, m)? {
                        PatR::Yes(b) => out.push(match body {
                            Some(bd) => self.eval(bd, &env.locals(b), m)?,
                            None => x.clone(),
                        }),
                        PatR::No => {}
                        PatR::Rust { .. } => return not_built(c.span, "a member chosen as the program runs"),
                    }
                }
                Ok(SV::list(out))
            }
            _ => not_built(c.list.span, "a `for` over a list not known when compiling"),
        }
    }

    /// A list worked out at run time, as the start of a walk over it.
    fn run_list(&self, v: &SV<'a>) -> Option<IterV> {
        match v {
            SV::Rust(r) => match &r.ty {
                Ty::Vec(e) => Some(IterV { src: r.ts.clone(), owned: !r.place, elem: (**e).clone(), steps: Vec::new(), in_place: Vec::new() }),
                _ => None,
            },
            SV::Iter(it) => Some((**it).clone()),
            _ => None,
        }
    }

    /// `[body for p in xs]` over a list worked out at run time: a member that fits `p` only by
    /// a test made then is kept by a `.filter`, and `body` is a `.map`.
    #[allow(clippy::too_many_arguments)]
    fn iter_for(&self, mut it: IterV, cpat: &'a ast::Pattern, body: Option<&'a ast::Expr>, env: &Env<'a>, m: &Moment<'a>, at: Span) -> R<SV<'a>> {
        // the member's name in the closures: the pattern's, else `x`
        let name = match &cpat.kind {
            ast::PatternKind::Name(n) if !self.names_something(&n.name, env) => n.name.clone(),
            ast::PatternKind::Within { pattern, .. } => match &pattern.kind {
                ast::PatternKind::Name(n) => n.name.clone(),
                _ => "x".to_string(),
            },
            _ => "x".to_string(),
        };
        let n = field_ident(&name);
        // a test sees the member lent; a map has it as the walk gives it
        let tested = SV::place(quote!(#n), it.elem.clone());
        let given = if it.lent() { SV::place(quote!(#n), it.elem.clone()) } else { SV::rust(quote!(#n), it.elem.clone()) };
        match self.pat(&tested, cpat, env, m)? {
            PatR::No => return Ok(SV::list(Vec::new())),
            PatR::Yes(_) => {}
            PatR::Rust { pat, guard: None, .. } if pat.to_string() == "_" => {}
            PatR::Rust { pat, guard, .. } => {
                let cond = match (pat.to_string().as_str(), guard) {
                    ("_", Some(g)) => g,
                    (_, Some(g)) => quote!(matches!(#n, #pat if #g)),
                    (_, None) => quote!(matches!(#n, #pat)),
                };
                it.steps.push((false, quote!(.filter(|#n| #cond))));
                it.in_place.push(Some((n.clone(), cond)));
            }
        }
        let Some(b) = body else { return Ok(SV::Iter(Rc::new(it))) };
        let binds = match self.pat(&given, cpat, env, m)? {
            PatR::Yes(b) | PatR::Rust { binds: b, .. } => b,
            PatR::No => Vec::new(),
        };
        let v = self.eval(b, &env.locals(binds), m)?;
        let ty = match &v {
            SV::Obj(_) => it.elem.clone(),
            other => self.ty_of_value(other, at)?,
        };
        let ts = self.to_rust_in(&v, &ty, m, at)?;
        let param = if mentions(&ts, &name) { quote!(#n) } else { quote!(_) };
        it.steps.push((true, quote!(.map(|#param| #ts))));
        it.in_place.push(self.member_in_place(&v, &name).map(|b| (n.clone(), b)));
        it.elem = ty;
        Ok(SV::Iter(Rc::new(it)))
    }

    /// A member's new value (`v`, from the member named `name`) as statements changing the
    /// member in place: itself is nothing, a copy of it with fields set sets them, a choice
    /// between those chooses.
    fn member_in_place(&self, v: &SV<'a>, name: &str) -> Option<TokenStream> {
        match v {
            SV::Rust(r) if r.ts.to_string() == name => Some(quote!()),
            SV::Rust(r) => match r.shape.as_deref() {
                Some(Shape::Update { base, over }) if base == name => {
                    let n = field_ident(name);
                    let sets = over.iter().map(|(f, x)| quote!(#n.#f = #x;));
                    Some(quote!(#(#sets)*))
                }
                _ => None,
            },
            SV::Cases(c) => {
                let mut bodies = Vec::new();
                for (_, _, x) in &c.arms {
                    bodies.push(self.member_in_place(x, name)?);
                }
                Some(branch(c, bodies))
            }
            _ => None,
        }
    }

    /// `v` as Rust of type `ty`, where a struct written in place (`{ number: n, … }`) is a
    /// value of a struct the program defines, its fields worked out at moment `m`.
    fn to_rust_in(&self, v: &SV<'a>, ty: &Ty, m: &Moment<'a>, at: Span) -> R<TokenStream> {
        match (v, ty) {
            (SV::Obj(o), Ty::Plain(p)) => {
                let (name, fields) = {
                    let ps = self.plains.borrow();
                    (ps[*p].name.clone(), ps[*p].fields.clone())
                };
                let mut fs = Vec::new();
                for (f, fty) in &fields {
                    let x = self.obj_field(o, f, at, m)?;
                    let xs = self.to_rust_in(&x, fty, m, at)?;
                    let fi = field_ident(f);
                    fs.push(if xs.to_string() == fi.to_string() { quote!(#fi) } else { quote!(#fi: #xs) });
                }
                Ok(quote!(#name { #(#fs),* }))
            }
            (SV::Cases(c), t) => self.cases(c, |x| self.to_rust_in(x, t, m, at)),
            _ => self.to_rust(v, ty, at),
        }
    }

    /// A list of members known when compiling and lists worked out at run time, in order
    /// (`[..before.todos, new]`): one `Vec`, the first list's (moved where it is owned), the
    /// others pushed or extended onto it.
    fn run_concat(&self, parts: Vec<(bool, SV<'a>)>, m: &Moment<'a>, at: Span) -> R<SV<'a>> {
        let elem = parts
            .iter()
            .find_map(|(many, v)| if *many { self.run_list(v).map(|it| it.elem) } else { None })
            .ok_or(())
            .or_else(|_| not_built(at, "a list whose members' type is not known"))?;
        let mut code = Vec::new();
        let mut first = true;
        let mut base = None;
        let mut then = Vec::new();
        for (many, v) in &parts {
            if *many {
                let xs = match self.run_list(v) {
                    Some(it) => it.collect(),
                    None => self.to_rust_in(v, &Ty::Vec(Box::new(elem.clone())), m, at)?,
                };
                if first {
                    base = Some(xs.to_string());
                } else {
                    then.push(quote!(extend(#xs)));
                }
                code.push(if first { quote!(let mut v = #xs;) } else { quote!(v.extend(#xs);) });
            } else {
                let x = self.to_rust_in(v, &elem, m, at)?;
                then.push(quote!(push(#x)));
                code.push(if first { quote!(let mut v = vec![#x];) } else { quote!(v.push(#x);) });
            }
            first = false;
        }
        let shape = base.map(|base| Rc::new(Shape::Grown { base, then }));
        Ok(SV::Rust(Rc::new(RustV { ts: quote!({ #(#code)* v }), ty: Ty::Vec(Box::new(elem)), place: false, range: None, shape })))
    }

    /// `xs[from..to]`. Over a list known when compiling, its part; over a history, from its
    /// start to one before its end (`h[0..h.len - 1]`, the end worked out from the same
    /// history), the history without its newest member.
    fn slice(&self, base: &'a ast::Expr, from: Option<&'a ast::Expr>, to: Option<&'a ast::Expr>, env: &Env<'a>, m: &Moment<'a>, at: Span) -> R<SV<'a>> {
        let b = self.eval(base, env, m)?;
        let start = match from {
            Some(x) => match self.eval(x, env, m)? {
                SV::Num(Num::Int(i)) => i,
                _ => return not_built(x.span, "a part of a list from a position worked out as the program runs"),
            },
            None => 0,
        };
        match &b {
            SV::List(xs) => {
                let n = xs.len() as i128;
                let end = match to {
                    Some(x) => match self.eval(x, env, m)? {
                        SV::Num(Num::Int(i)) => i,
                        _ => return not_built(x.span, "a part of a list to a position worked out as the program runs"),
                    },
                    None => n,
                };
                let clamp = |i: i128| if i < 0 { (n + i).max(0) } else { i.min(n) };
                let (a, z) = (clamp(start), clamp(end));
                Ok(SV::list(if a < z { xs[a as usize..z as usize].to_vec() } else { Vec::new() }))
            }
            SV::Hist(h) if start == 0 => {
                let Some(to) = to else { return Ok(b.clone()) };
                // the end: the position of the newest member of a history read from this one
                // (`events[0..k]`, `k` of `fit[-1]`): the history before that member arrived
                if let SV::At(a) = self.eval(to, env, m)? {
                    if a.base == h.key && a.owner == h.owner {
                        if let Some(marker) = &a.newest_of {
                            return Ok(SV::Shorter(h.clone(), marker.clone()));
                        }
                    }
                }
                // the end: the same history's `len`, less one
                let ast::ExprKind::Binary { op: ast::BinOp::Sub, left, right, .. } = &to.kind else {
                    return not_built(to.span, "a part of a history other than all but its newest member");
                };
                let one = matches!(self.eval(right, env, m)?, SV::Num(Num::Int(1)));
                let same = match &left.kind {
                    ast::ExprKind::Field { base: lb, name } if name.name == "len" => {
                        matches!(self.eval(lb, env, m)?, SV::Hist(h2) if h2.key == h.key && h2.owner == h.owner)
                    }
                    _ => false,
                };
                if one && same {
                    Ok(SV::Shorter(h.clone(), h.clone()))
                } else {
                    not_built(to.span, "a part of a history other than all but its newest member")
                }
            }
            _ => not_built(at, "a part of this list"),
        }
    }

    fn index(&self, b: &SV<'a>, i: &SV<'a>, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        match (b, i) {
            // `h[n]` at the position a member of `h` arrived at: that member
            (SV::Hist(h), SV::At(a)) if a.base == h.key && a.owner == h.owner => return Ok(a.member.clone()),
            // `id[k]`: an id per key
            (SV::NewId, _) => return Ok(SV::NewId),
            (SV::Made, _) => return Err(Error::new(MADE, at, "made")),
            _ => {}
        }
        let SV::Num(Num::Int(i)) = i else { return not_built(at, "a position worked out as the program runs") };
        let i = *i;
        match b {
            SV::Hist(h) => {
                if i == -1 {
                    self.newest(h, at, m)
                } else {
                    not_built(at, "a member of a history other than the newest")
                }
            }
            SV::List(xs) => {
                let n = xs.len() as i128;
                let j = if i < 0 { n + i } else { i };
                Ok(if (0..n).contains(&j) { xs[j as usize].clone() } else { SV::NoneV })
            }
            SV::NoneV => Ok(SV::NoneV),
            _ => not_built(at, "a position of this value"),
        }
    }

    /// `h is [.._, P, .._]`: whether a member fitting `P` has arrived.
    fn any(&self, h: &Rc<Hist<'a>>, p: &'a ast::Pattern, env: &Env<'a>, at: Span, m: &Moment<'a>) -> R<SV<'a>> {
        let ast::PatternKind::Seq { parts } = &p.kind else { return not_built(at, "a test of a whole history") };
        let one = match parts.as_slice() {
            [ast::Part::Spread(a), ast::Part::One(x), ast::Part::Spread(b)]
                if matches!(a.kind, ast::PatternKind::Any) && matches!(b.kind, ast::PatternKind::Any) =>
            {
                x
            }
            _ => return not_built(at, "a test of a history other than `[.._, P, .._]`"),
        };
        let mut init = false;
        for x in &h.prefix {
            if matches!(self.pat(x, one, env, m)?, PatR::Yes(_)) {
                init = true;
            }
        }
        match m {
            Moment::Init => Ok(SV::Bool(init)),
            Moment::Step { .. } => not_built(at, "a test of a history in a machine's step"),
            _ => {
                let hh = h.clone();
                let env2 = env.clone();
                self.keep_form(h, "any", move || What::Any(hh, one, env2), Ty::Bool, SV::Bool(init), at)
            }
        }
    }

    // ------------------------------------------------------------ match and patterns

    fn eval_match(&self, subject: &'a ast::Expr, arms: &'a [ast::Arm], env: &Env<'a>, m: &Moment<'a>) -> R<SV<'a>> {
        if let Some(v) = self.checked_match(subject, arms, env, m)? {
            return Ok(v);
        }
        let s = match self.parity_subject(subject, env, m)? {
            Some(v) => v,
            None => self.eval(subject, env, m)?,
        };
        let mut out: Vec<(TokenStream, Option<TokenStream>, SV<'a>)> = Vec::new();
        for arm in arms {
            match self.pat(&s, &arm.pattern, env, m)? {
                PatR::No => {}
                PatR::Yes(binds) => {
                    let mark = self.facts.borrow().len();
                    self.arm_facts(subject, &s, &arm.pattern, &quote!(_), &out, env, m);
                    let v = self.eval(&arm.result, &env.locals(binds), m);
                    self.facts.borrow_mut().truncate(mark);
                    let v = v?;
                    if out.is_empty() {
                        return Ok(v);
                    }
                    out.push((quote!(_), None, v));
                    break;
                }
                PatR::Rust { pat, guard, binds } => {
                    let mark = self.facts.borrow().len();
                    if guard.is_none() {
                        self.arm_facts(subject, &s, &arm.pattern, &pat, &out, env, m);
                    }
                    let v = self.eval(&arm.result, &env.locals(binds), m);
                    self.facts.borrow_mut().truncate(mark);
                    out.push((pat, guard, v?));
                }
            }
        }
        if out.is_empty() {
            return not_built(subject.span, "a `match` none of whose arms fits");
        }
        let scrut = self.scrutinee(&s, subject.span)?;
        Ok(SV::Cases(Rc::new(Cases { scrut, arms: out })))
    }

    /// What choosing an arm says of the whole numbers in the subject: `match n > 0 { true =>
    /// … }` that `n` is at least 1 there (and the arm after it, at most 0); `> 127 => …` that
    /// the subject is at least 128.
    #[allow(clippy::too_many_arguments)]
    fn arm_facts(&self, subject: &'a ast::Expr, s: &SV<'a>, p: &'a ast::Pattern, pat: &TokenStream, before: &[(TokenStream, Option<TokenStream>, SV<'a>)], env: &Env<'a>, m: &Moment<'a>) {
        use ast::Compare as C;
        let narrow = |(lo, hi): (i128, i128), c: C, k: i128| -> Option<(i128, i128)> {
            Some(match c {
                C::Gt => (lo.max(k.checked_add(1)?), hi),
                C::Ge => (lo.max(k), hi),
                C::Lt => (lo, hi.min(k.checked_sub(1)?)),
                C::Le => (lo, hi.min(k)),
                C::Eq => (k, k),
                C::Ne => (lo, hi),
            })
        };
        let not = |c: C| match c {
            C::Gt => C::Le,
            C::Ge => C::Lt,
            C::Lt => C::Ge,
            C::Le => C::Gt,
            C::Eq => C::Ne,
            C::Ne => C::Eq,
        };
        let push = |v: &SV<'a>, c: C, k: i128| {
            let SV::Rust(r) = v else { return };
            if let Some(range) = self.range(v).and_then(|x| narrow(x, c, k)) {
                self.facts.borrow_mut().push((r.ts.to_string(), range.0, range.1));
            }
        };
        // a subject that is a whole number, tested against a bound
        if let ast::PatternKind::Test(e) = &p.kind {
            if let ast::ExprKind::Bound { op, value, .. } = &e.kind {
                if let Ok(SV::Num(Num::Int(k))) = self.eval(value, env, m) {
                    push(s, *op, k);
                }
                return;
            }
        }
        // a subject that is a comparison: `true`, or `false` (or what is left after `true`)
        let p = pat.to_string();
        let earlier: Vec<String> = before.iter().filter(|(_, g, _)| g.is_none()).map(|(q, _, _)| q.to_string()).collect();
        let truth = match (p.as_str(), earlier.iter().map(String::as_str).collect::<Vec<_>>().as_slice()) {
            ("true", _) | ("_", ["false"]) => true,
            ("false", _) | ("_", ["true"]) => false,
            _ => return,
        };
        let ast::ExprKind::Binary { op: ast::BinOp::Compare(c), left, right, .. } = &subject.kind else { return };
        let c = if truth { *c } else { not(*c) };
        let (Ok(a), Ok(b)) = (self.eval(left, env, m), self.eval(right, env, m)) else { return };
        match (&a, &b) {
            (x, SV::Num(Num::Int(k))) => push(x, c, *k),
            (SV::Num(Num::Int(k)), x) => push(x, match c { C::Gt => C::Lt, C::Ge => C::Le, C::Lt => C::Gt, C::Le => C::Ge, o => o }, *k),
            _ => {}
        }
    }

    /// `match a + b { t: Int64 => …, _ => … }`, with `a` and `b` whole numbers worked out as
    /// the program runs and the set tested the widest of their types: whether the exact
    /// result is in the set is Rust's checked operation, `a.checked_add(b)`, `Some(t)` when
    /// it is.
    fn checked_match(&self, subject: &'a ast::Expr, arms: &'a [ast::Arm], env: &Env<'a>, m: &Moment<'a>) -> R<Option<SV<'a>>> {
        use ast::PatternKind as P;
        let ast::ExprKind::Binary { op, left, right, .. } = &subject.kind else { return Ok(None) };
        let method = match op {
            ast::BinOp::Add => quote!(checked_add),
            ast::BinOp::Sub => quote!(checked_sub),
            ast::BinOp::Mul => quote!(checked_mul),
            _ => return Ok(None),
        };
        // the first arm tests a whole-number set and names the value
        let Some(first) = arms.first() else { return Ok(None) };
        let P::Within { pattern, set } = &first.pattern.kind else { return Ok(None) };
        let P::Name(bind) = &pattern.kind else { return Ok(None) };
        let ast::ExprKind::Name(set_name) = &set.kind else { return Ok(None) };
        if !matches!(self.m.defs(&set_name.name, env_is_lib(env)), Some((_, true))) {
            return Ok(None);
        }
        let ty = match set_name.name.as_str() {
            "Int32" => Ty::I32,
            "Int64" => Ty::I64,
            _ => return Ok(None),
        };
        let a = self.eval(left, env, m)?;
        let b = self.eval(right, env, m)?;
        let width = |t: &Ty| match t {
            Ty::U16 => Some(1),
            Ty::I32 => Some(2),
            Ty::U32 => Some(3),
            Ty::I64 => Some(4),
            _ => None,
        };
        let (Ok(ta), Ok(tb)) = (self.ty_of_value(&a, left.span), self.ty_of_value(&b, right.span)) else { return Ok(None) };
        let (Some(wa), Some(wb)) = (width(&ta), width(&tb)) else { return Ok(None) };
        if a.is_static() && b.is_static() || wa.max(wb) != width(&ty).unwrap() || matches!(ta, Ty::U16 | Ty::U32) && matches!(tb, Ty::U16 | Ty::U32) {
            return Ok(None);
        }
        let x = self.to_rust(&a, &ty, left.span)?;
        let y = self.to_rust(&b, &ty, right.span)?;
        let t = format_ident!("{}", bind.name);
        let mut out = vec![(quote!(Some(#t)), None, self.eval(&first.result, &env.locals(vec![(bind.name.clone(), SV::rust(quote!(#t), ty.clone()))]), m)?)];
        for arm in &arms[1..] {
            match &arm.pattern.kind {
                P::Any => out.push((quote!(None), None, self.eval(&arm.result, env, m)?)),
                _ => return Ok(None),
            }
            break;
        }
        Ok(Some(SV::Cases(Rc::new(Cases { scrut: quote!(#x.#method(#y)), arms: out }))))
    }

    /// The Rust a value is matched on: its parts worked out at run time, a tuple of several.
    fn scrutinee(&self, s: &SV<'a>, at: Span) -> R<TokenStream> {
        let parts = match s {
            SV::List(xs) => xs.iter().filter(|x| !x.is_static()).cloned().collect::<Vec<_>>(),
            other => vec![other.clone()],
        };
        let mut ts = Vec::new();
        for p in &parts {
            ts.push(match p {
                SV::Rust(r) => r.ts.clone(),
                SV::State(st) if st.over.is_empty() => st.ts.clone(),
                other => {
                    let ty = self.ty_of_value(other, at)?;
                    self.to_rust(other, &ty, at)?
                }
            });
        }
        Ok(if ts.len() == 1 { ts.remove(0) } else { quote!((#(#ts),*)) })
    }

    fn pat(&self, v: &SV<'a>, p: &'a ast::Pattern, env: &Env<'a>, m: &Moment<'a>) -> R<PatR<'a>> {
        use ast::PatternKind as P;
        if let Some(r) = self.state_as_value(v) {
            return self.pat(&r, p, env, m);
        }
        match &p.kind {
            P::Any => Ok(if v.is_static() { PatR::Yes(Vec::new()) } else { PatR::rust(quote!(_)) }),
            P::Name(n) if self.names_something(&n.name, env) => {
                let s = self.lookup(&n.name, env, p.span, m, 0)?;
                self.is_value(v, &s, p.span)
            }
            P::Name(n) => Ok(if v.is_static() {
                PatR::Yes(vec![(n.name.clone(), v.clone())])
            } else {
                PatR::Rust { pat: quote!(_), guard: None, binds: vec![(n.name.clone(), v.clone())] }
            }),
            P::Within { pattern, set } => {
                // a binding of an event chosen at run time: the variant with its fields
                if let (SV::Rust(r), P::Name(n)) = (v, &pattern.kind) {
                    if let Ty::Steps(s) = r.ty {
                        if let SV::Kind(k) = self.eval(set, env, m)? {
                            return self.steps_variant(s, k, Some(&n.name));
                        }
                    }
                }
                let a = self.test(v, set, env, m)?;
                let b = self.pat(v, pattern, env, m)?;
                Ok(a.and(b))
            }
            P::Test(e) => self.test(v, e, env, m),
            P::List { items, rest } => {
                if let SV::Hist(h) = v {
                    return self.hist_len_fits(h, items.len(), rest.is_some(), items, env, p.span, m);
                }
                // `[]` over a list worked out as the program runs: whether it is empty
                if let (SV::Rust(r), [], None) = (v, items.as_slice(), rest) {
                    if matches!(r.ty, Ty::Vec(_) | Ty::Store(..)) {
                        let ts = &r.ts;
                        return Ok(PatR::Rust { pat: quote!(_), guard: Some(quote!(#ts.is_empty())), binds: Vec::new() });
                    }
                }
                let SV::List(xs) = v else {
                    return Ok(if v.is_static() { PatR::No } else { return not_built(p.span, "a list pattern over a list worked out as the program runs") });
                };
                if rest.is_none() && xs.len() != items.len() || xs.len() < items.len() {
                    return Ok(PatR::No);
                }
                if rest.is_some() {
                    return not_built(p.span, "a list pattern with a rest");
                }
                let mut binds = Vec::new();
                let mut pats = Vec::new();
                let mut guards = Vec::new();
                for (x, ip) in xs.iter().zip(items) {
                    match self.pat(x, ip, env, m)? {
                        PatR::No => return Ok(PatR::No),
                        PatR::Yes(b) => {
                            binds.extend(b);
                            if !x.is_static() {
                                pats.push(quote!(_));
                            }
                        }
                        PatR::Rust { pat, guard, binds: b } => {
                            binds.extend(b);
                            pats.push(pat);
                            guards.extend(guard);
                        }
                    }
                }
                if xs.iter().all(SV::is_static) {
                    return Ok(PatR::Yes(binds));
                }
                let pat = if pats.len() == 1 { pats.remove(0) } else { quote!((#(#pats),*)) };
                let guard = if guards.is_empty() { None } else { Some(quote!(#(#guards)&&*)) };
                Ok(PatR::Rust { pat, guard, binds })
            }
            P::Struct { fields } => {
                let mut out = PatR::Yes(Vec::new());
                for fp in fields {
                    // a value with no such field does not fit
                    let has = match v {
                        SV::Thing(t) => Some(self.has_field(&self.m.things[*t].obj, &fp.field.name)),
                        SV::Obj(o) => Some(self.has_field(o, &fp.field.name)),
                        SV::Event(ev) => Some(fp.field.name == "id" || fp.field.name == "to" && ev.to.is_some() || self.m.kinds[ev.kind].fields.iter().any(|(f, _)| *f == fp.field.name)),
                        SV::Kind(k) => Some(fp.field.name == "id" || self.m.kinds[*k].fields.iter().any(|(f, _)| *f == fp.field.name)),
                        SV::NoneV | SV::Num(_) | SV::Text(_) | SV::Bool(_) | SV::Tag(_) | SV::List(_) | SV::Hist(_) => Some(false),
                        _ => None,
                    };
                    if has == Some(false) {
                        return Ok(PatR::No);
                    }
                    let x = self.field(v, &fp.field.name, fp.span, m)?;
                    let r = self.pat(&x, &fp.pattern, env, m)?;
                    out = out.and(self.field_test(&x, r, fp.span)?);
                }
                Ok(out)
            }
            P::Seq { .. } => not_built(p.span, "a pattern with `..` before its end"),
        }
    }

    /// `[p, q]` (or `[p, ..r]`) over a history: whether it has that many members, known
    /// when compiling where the moment says how many it has at least (its members written
    /// before it, and the newest one when it has just gained one). Where that is not enough,
    /// what reads it is kept.
    #[allow(clippy::too_many_arguments)]
    fn hist_len_fits(&self, h: &Rc<Hist<'a>>, n: usize, rest: bool, items: &'a [ast::Pattern], env: &Env<'a>, at: Span, m: &Moment<'a>) -> R<PatR<'a>> {
        let known = h.prefix.len();
        let (least, exact) = match m {
            Moment::Init => (known, true),
            Moment::Heard { thing, event, .. } if *thing == h.owner && self.member(h, event, m)?.is_some() => (known + 1, false),
            Moment::Step { state, .. } if self.states.borrow()[*state].hist.key == h.key || self.steps_with(*state, h) => (known + 1, false),
            _ => (known, false),
        };
        // too few members, or (with no rest) more than it can have
        if exact && (if rest { least < n } else { least != n }) || !rest && least > n {
            return Ok(PatR::No);
        }
        if exact {
            // the members are the ones written before it: each must fit
            let mut binds = Vec::new();
            for (x, ip) in h.prefix.iter().zip(items) {
                match self.pat(x, ip, env, m)? {
                    PatR::No => return Ok(PatR::No),
                    PatR::Yes(b) => binds.extend(b),
                    PatR::Rust { .. } => return not_built(at, "a list pattern over a history whose members are chosen as the program runs"),
                }
            }
            return Ok(PatR::Yes(binds));
        }
        match m {
            Moment::Now | Moment::Heard { .. } => {
                *self.signal.borrow_mut() = Some(NeedsKeeping { hist: h.clone() });
                Err(Error::new(KEEP, at, "kept"))
            }
            _ => not_built(at, "a list pattern over a history whose length is known only as the program runs"),
        }
    }

    /// What a pattern says of a field `x` of the value tested: where `x` is worked out as
    /// the program runs, a test of it (`!one.done`), since the value's own pattern cannot
    /// reach into it.
    fn field_test(&self, x: &SV<'a>, r: PatR<'a>, at: Span) -> R<PatR<'a>> {
        Ok(match r {
            PatR::Rust { pat, guard, binds } if !x.is_static() => {
                let xs = self.scrutinee(x, at)?;
                let g = match (pat.to_string().as_str(), guard) {
                    ("_", Some(g)) => g,
                    ("_", None) => quote!(true),
                    ("true", None) => xs,
                    ("false", None) => quote!(!#xs),
                    (_, Some(g)) => quote!(matches!(#xs, #pat if #g)),
                    (_, None) => quote!(matches!(#xs, #pat)),
                };
                PatR::Rust { pat: quote!(_), guard: Some(g), binds }
            }
            r => r,
        })
    }

    /// The variant of a state's events for kind `k`, its fields bound, as a pattern.
    fn steps_variant(&self, s: usize, k: usize, bind: Option<&str>) -> R<PatR<'a>> {
        let states = self.states.borrow();
        let st = &states[s];
        if !st.kinds.contains(&k) {
            return Ok(PatR::No);
        }
        let en = &st.event_name;
        let kd = &self.m.kinds[k];
        let v = format_ident!("{}", camel(kd.name));
        let mut fields = Vec::new();
        let mut evf = Vec::new();
        for (f, _) in &kd.fields {
            let ty = self.kind_field_ty(k, f, sp())?;
            let fi = field_ident(f);
            fields.push(quote!(#fi));
            evf.push((f.to_string(), SV::rust(quote!(#fi), ty)));
        }
        let pat = if fields.is_empty() { quote!(#en::#v) } else { quote!(#en::#v { #(#fields),* }) };
        let binds = match bind {
            Some(b) => vec![(b.to_string(), SV::Event(Rc::new(EventV { kind: k, fields: evf, to: None })))],
            None => Vec::new(),
        };
        Ok(PatR::Rust { pat, guard: None, binds })
    }

    /// Whether `v` is in the set `e` says.
    fn test(&self, v: &SV<'a>, e: &'a ast::Expr, env: &Env<'a>, m: &Moment<'a>) -> R<PatR<'a>> {
        use ast::ExprKind as K;
        match &e.kind {
            K::Binary { op: ast::BinOp::Either, left, right, .. } => {
                let a = self.test(v, left, env, m)?;
                let b = self.test(v, right, env, m)?;
                Ok(a.or(b))
            }
            K::Binary { op: ast::BinOp::Both, left, right, .. } => {
                let a = self.test(v, left, env, m)?;
                if matches!(a, PatR::No) {
                    return Ok(PatR::No);
                }
                let b = self.test(v, right, env, m)?;
                Ok(a.and(b))
            }
            K::Section(x) => {
                self.subjects.borrow_mut().push(v.clone());
                let r = self.eval(x, env, m);
                self.subjects.borrow_mut().pop();
                match r? {
                    SV::Bool(true) => Ok(PatR::Yes(Vec::new())),
                    SV::Bool(false) => Ok(PatR::No),
                    other => {
                        let g = self.to_rust(&other, &Ty::Bool, e.span)?;
                        Ok(PatR::Rust { pat: quote!(_), guard: Some(g), binds: Vec::new() })
                    }
                }
            }
            K::In(xs) => {
                let list = self.eval(xs, env, m)?;
                let SV::List(xs) = list else { return not_built(e.span, "`in` a list not known when compiling") };
                let mut out = PatR::No;
                for x in xs.iter() {
                    let r = self.is_value(v, x, e.span)?;
                    out = out.or(r);
                }
                Ok(out)
            }
            K::Bound { op, value, .. } => {
                let b = self.eval(value, env, m)?;
                if v.is_static() && b.is_static() {
                    return Ok(match static_compare(*op, v, &b) {
                        Some(true) => PatR::Yes(Vec::new()),
                        Some(false) => PatR::No,
                        None => return not_built(e.span, "a comparison of these values"),
                    });
                }
                let ty = self.common_ty(v, &b, e.span)?;
                let x = self.to_rust(v, &ty, e.span)?;
                let y = self.to_rust(&b, &ty, e.span)?;
                let o = compare_op(*op);
                Ok(PatR::Rust { pat: quote!(_), guard: Some(quote!(#x #o #y)), binds: Vec::new() })
            }
            K::Struct { .. } => {
                // a struct as a set: each field it says
                let ast::ExprKind::Struct { entries } = &e.kind else { unreachable!() };
                let mut out = PatR::Yes(Vec::new());
                for en in entries {
                    if let ast::Entry::Statement(st) = en {
                        let Some(n) = st.left.as_name() else { continue };
                        let x = self.field(v, &n.name, st.span, m)?;
                        let r = self.test(&x, &st.right, env, m)?;
                        out = out.and(self.field_test(&x, r, st.span)?);
                    }
                }
                Ok(out)
            }
            _ => {
                let s = self.eval(e, env, m)?;
                self.is_value(v, &s, e.span)
            }
        }
    }

    /// Whether `v` is the value (or in the set) `s`.
    fn is_value(&self, v: &SV<'a>, s: &SV<'a>, at: Span) -> R<PatR<'a>> {
        let yes = || Ok(PatR::Yes(Vec::new()));
        let no = || Ok(PatR::No);
        match (v, s) {
            (SV::Unknown(why), _) => not_built(at, *why),
            (_, SV::Set(name)) => match (*name, v) {
                ("Event", SV::Event(_) | SV::Kind(_)) => yes(),
                ("Event", SV::Rust(r)) if matches!(r.ty, Ty::Steps(_) | Ty::Event(_)) => yes(),
                ("Event", _) => no(),
                // the library's sets of numbers, by the Rust type a number is kept in
                ("Numeric" | "Rational" | "Float64" | "Int" | "Int64" | "Int32", SV::Obj(_) | SV::Text(_) | SV::Bool(_) | SV::NoneV | SV::Event(_) | SV::List(_)) => no(),
                ("Numeric", SV::Num(_)) | ("Rational", SV::Num(_)) | ("Int", SV::Num(Num::Int(_))) => yes(),
                ("Float64", SV::Num(_)) => no(),
                ("Numeric" | "Float64", SV::Rust(r)) if r.ty == Ty::F64 => yes(),
                ("Rational" | "Int" | "Int64" | "Int32", SV::Rust(r)) if r.ty == Ty::F64 => no(),
                _ => not_built(at, format!("a test against the library's `{name}`")),
            },
            (SV::Event(e), SV::Kind(k)) => if e.kind == *k { yes() } else { no() },
            (SV::Kind(a), SV::Kind(b)) => if a == b { yes() } else { no() },
            (SV::Rust(r), SV::Kind(k)) => match r.ty {
                Ty::Steps(s) => self.steps_variant(s, *k, None),
                Ty::KindId => {
                    self.kind_enum.set(true);
                    let v = format_ident!("{}", camel(self.m.kinds[*k].name));
                    Ok(PatR::rust(quote!(Kind::#v)))
                }
                _ => no(),
            },
            (_, SV::Kind(_)) => no(),
            (SV::Tag(a), SV::Tag(b)) => if a == b { yes() } else { no() },
            (SV::Rust(r), SV::Tag(t)) => self.tag_pat(&r.ty, *t),
            (_, SV::Tag(_)) => no(),
            (SV::NoneV, SV::NoneV) => yes(),
            (SV::Rust(r), SV::NoneV) => match r.ty {
                Ty::Opt(_) => Ok(PatR::rust(quote!(None))),
                _ => no(),
            },
            (_, SV::NoneV) => no(),
            // a value that may be `None`, tested against one that is not: `Some` of the test
            (SV::Rust(r), x) if matches!(r.ty, Ty::Opt(_)) && x.is_static() => {
                let Ty::Opt(inner) = &r.ty else { unreachable!() };
                let ts = &r.ts;
                match self.is_value(&SV::rust(quote!(#ts), (**inner).clone()), s, at)? {
                    PatR::Rust { pat, guard: None, binds } => Ok(PatR::Rust { pat: quote!(Some(#pat)), guard: None, binds }),
                    PatR::No => no(),
                    _ => not_built(at, "a test of a value that may be `None`"),
                }
            }
            (SV::Bool(a), SV::Bool(b)) => if a == b { yes() } else { no() },
            (SV::Rust(r), SV::Bool(b)) if r.ty == Ty::Bool => Ok(PatR::rust(if *b { quote!(true) } else { quote!(false) })),
            (SV::Num(a), SV::Num(b)) => if a.f() == b.f() { yes() } else { no() },
            (SV::Rust(r), SV::Num(n)) if r.ty == Ty::Odd => match n {
                Num::Int(0) => Ok(PatR::rust(quote!(false))),
                Num::Int(1) => Ok(PatR::rust(quote!(true))),
                _ => no(),
            },
            (SV::Rust(r), SV::Num(n)) if matches!(r.ty, Ty::I32 | Ty::I64) => {
                let Num::Int(i) = n else { return no() };
                let l = Literal::i128_unsuffixed(*i);
                Ok(PatR::rust(quote!(#l)))
            }
            (SV::Text(a), SV::Text(b)) => if a == b { yes() } else { no() },
            // a struct made by narrowing a definition is in it
            (SV::Obj(x), SV::Obj(set)) if set.given.is_empty() && set.pieces.iter().all(|p| x.pieces.iter().any(|q| key(q.lit) == key(p.lit))) => yes(),
            (SV::Rust(r), SV::Obj(_)) if matches!(r.ty, Ty::F64 | Ty::I32 | Ty::I64 | Ty::Bool | Ty::Str | Ty::Numeric) => no(),
            (SV::Num(_) | SV::Text(_) | SV::Bool(_) | SV::NoneV, SV::Obj(_)) => no(),
            (SV::Rust(r), SV::Text(t)) if matches!(r.ty, Ty::Texts(_)) => {
                let Ty::Texts(i) = r.ty else { unreachable!() };
                let te = &self.texts.borrow()[i];
                let n = &te.name;
                match te.variant(t) {
                    Some(v) => Ok(PatR::rust(quote!(#n::#v))),
                    None => no(),
                }
            }
            (SV::Rust(r), SV::Text(t)) if r.ty == Ty::Str => {
                let ts = &r.ts;
                let g = if t.is_empty() { quote!(#ts.is_empty()) } else { quote!(#ts == #t) };
                Ok(PatR::Rust { pat: quote!(_), guard: Some(g), binds: Vec::new() })
            }
            (SV::Thing(a), SV::Thing(b)) => if a == b { yes() } else { no() },
            (SV::Outside(a), SV::Outside(b)) => if a == b { yes() } else { no() },
            (SV::Cases(_), _) => not_built(at, "a test of a value chosen as the program runs"),
            _ => {
                if v.is_static() && s.is_static() {
                    no()
                } else {
                    not_built(at, "a test of this value")
                }
            }
        }
    }

    fn tag_pat(&self, ty: &Ty, t: usize) -> R<PatR<'a>> {
        match ty {
            Ty::Tags(e) => {
                let enums = self.enums.borrow();
                if !enums[*e].tags.contains(&t) {
                    return Ok(PatR::No);
                }
                let n = &enums[*e].name;
                let v = format_ident!("{}", self.m.tags[t]);
                Ok(PatR::rust(quote!(#n::#v)))
            }
            Ty::Opt(inner) if !matches!(**inner, Ty::Tags(_)) => Ok(PatR::rust(quote!(None))),
            Ty::Opt(inner) => match self.tag_pat(inner, t)? {
                PatR::Rust { pat, .. } => Ok(PatR::rust(quote!(Some(#pat)))),
                other => Ok(other),
            },
            _ => Ok(PatR::No),
        }
    }

    // ------------------------------------------------------------ types

    /// The Rust type of a set written for a field (`Int | None`, `Closed | Open | Locked`);
    /// a new `enum` of ids is named for where it is first written (`Door` and `state`:
    /// `DoorState`).
    fn ty_of_set(&self, e: &'a ast::Expr, env: &Env<'a>, place: &str, field: &str) -> R<Ty> {
        // a list of any length (`[Todo; _]`): a `Vec`
        if let ast::ExprKind::Repeat { group, count } = &e.kind {
            if let (ast::ExprKind::List { items, rest: None }, ast::ExprKind::Any) = (&group.kind, &count.kind) {
                if let [item] = items.as_slice() {
                    return Ok(Ty::Vec(Box::new(self.ty_of_set(item, env, place, field)?)));
                }
            }
        }
        let mut alts = Vec::new();
        flatten_either(e, &mut alts);
        let mut names = Vec::new();
        for a in alts {
            match &a.kind {
                ast::ExprKind::Name(n) => names.push(n),
                _ => return not_built(a.span, format!("the set of `{field}` in Rust")),
            }
        }
        self.ty_of_names(&names, e.span, env, place, field)
    }

    fn ty_of_src(&self, src: SetSrc<'a>, env: &Env<'a>, place: &str, field: &str) -> R<Ty> {
        match src {
            SetSrc::Expr(e) => self.ty_of_set(e, env, place, field),
            SetSrc::Name(n) => self.ty_of_names(&[n], n.span, env, place, field),
        }
    }

    /// The Rust type of a set written as names joined by `|`.
    fn ty_of_names(&self, alts: &[&ast::Name], at: Span, env: &Env<'a>, place: &str, field: &str) -> R<Ty> {
        let mut none = false;
        let mut tags = Vec::new();
        let mut others = Vec::new();
        for n in alts {
            {
                let lib = env_is_lib(env);
                if n.name == "None" && matches!(self.m.defs("None", lib), Some((_, true))) {
                    none = true;
                    continue;
                }
                if let Some(&t) = self.m.tag_of.get(n.name.as_str()) {
                    tags.push(t);
                    continue;
                }
                let ty = match n.name.as_str() {
                    "Int" | "Int64" => Some(Ty::I64),
                    "Int32" => Some(Ty::I32),
                    "UInt16" => Some(Ty::U16),
                    "Float64" => Some(Ty::F64),
                    "Numeric" => Some(Ty::Numeric),
                    "Str" => Some(Ty::Str),
                    "Bool" => Some(Ty::Bool),
                    "Id" => Some(Ty::Id),
                    _ => None,
                };
                if let Some(t) = ty {
                    if matches!(self.m.defs(&n.name, lib), Some((_, true)) | None) {
                        others.push(t);
                        continue;
                    }
                }
                if let Some(&k) = self.m.kind_of.get(n.name.as_str()) {
                    self.event_types.borrow_mut().insert(k);
                    others.push(Ty::Event(k));
                    continue;
                }
                // a struct the program defines by its fields' sets (`Todo: { number: Int32 }`)
                if let Some(p) = self.plain(&n.name)? {
                    others.push(Ty::Plain(p));
                    continue;
                }
                // a closed choice of texts the program names (`Filter: in ["all", "active"]`)
                if let Some((sts, false)) = self.m.defs(&n.name, false) {
                    if let ast::ExprKind::In(list) = &sts[0].right.kind {
                        if let ast::ExprKind::List { items, rest: None } = &list.kind {
                            let texts: Option<Vec<String>> = items.iter().map(|x| match &x.kind {
                                ast::ExprKind::Text(t) if !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !t.starts_with(|c: char| c.is_ascii_digit()) => Some(t.to_string()),
                                _ => None,
                            }).collect();
                            if let Some(texts) = texts {
                                let mut ts = self.texts.borrow_mut();
                                let i = match ts.iter().position(|x| x.name == n.name.as_str()) {
                                    Some(i) => i,
                                    None => {
                                        ts.push(TextEnum { name: format_ident!("{}", n.name), texts });
                                        ts.len() - 1
                                    }
                                };
                                others.push(Ty::Texts(i));
                                continue;
                            }
                        }
                    }
                }
                // a list of a set the program names: the Rust store it gives it, else a pool of
                // as many as the set holds at most (`[UInt16; <= 8]`: no heap), else a `Vec`
                {
                    if let Some((sts, false)) = self.m.defs(&n.name, false) {
                        if let ast::ExprKind::Repeat { group, count } = &sts[0].right.kind {
                            let ast::ExprKind::List { items, rest: None } = &group.kind else {
                                return not_built(n.span, format!("the set of `{field}` in Rust"));
                            };
                            let [item] = items.as_slice() else {
                                return not_built(n.span, format!("the set of `{field}` in Rust"));
                            };
                            let elem = self.ty_of_set(item, &Env::default(), place, field)?;
                            let max = Some(&**count).and_then(|l| match &l.kind {
                                ast::ExprKind::Bound { op: ast::Compare::Le, value, .. } => match &value.kind {
                                    ast::ExprKind::Number(x) => x.text.parse().ok(),
                                    _ => None,
                                },
                                _ => None,
                            });
                            if !self.m.exports.contains(n.name.as_str()) {
                                let Some(max) = max else {
                                    others.push(Ty::Vec(Box::new(elem)));
                                    continue;
                                };
                                let mut ds = self.default_stores.borrow_mut();
                                if !ds.iter().any(|(x, _, _)| x == &n.name) {
                                    ds.push((n.name.clone(), elem.clone(), max));
                                }
                            }
                            others.push(Ty::Store(Rc::from(n.name.as_str()), Box::new(elem), max));
                            continue;
                        }
                    }
                }
            }
            return not_built(n.span, format!("the set of `{field}` in Rust"));
        }
        let base = match (tags.is_empty(), others.len()) {
            (false, 0) => Ty::Tags(self.tag_enum(tags, place, field)),
            (true, 1) => others.remove(0),
            _ => return not_built(at, format!("the set of `{field}` in Rust: a choice of values of different kinds")),
        };
        Ok(if none { Ty::Opt(Box::new(base)) } else { base })
    }

    /// The struct the program's `name` defines by its fields' sets, if it does (each field
    /// says only a set, and it is no kind of event, thing or id).
    fn plain(&self, name: &str) -> R<Option<usize>> {
        if let Some(i) = self.plains.borrow().iter().position(|p| p.name == name) {
            return Ok(Some(i));
        }
        if self.m.kind_of.contains_key(name) || self.m.thing_of.contains_key(name) || self.m.tag_of.contains_key(name) || self.m.outside_of.contains_key(name) {
            return Ok(None);
        }
        let Some((sts, false)) = self.m.defs(name, false) else { return Ok(None) };
        let [st] = sts.as_slice() else { return Ok(None) };
        let ast::ExprKind::Struct { entries } = &st.right.kind else { return Ok(None) };
        let env = Env::default();
        let mut sets = Vec::new();
        for en in entries {
            let ast::Entry::Statement(fs) = en else { return Ok(None) };
            let Some(f) = fs.left.as_name() else { return Ok(None) };
            if !self.set_only(&fs.right, &env) {
                return Ok(None);
            }
            sets.push((f.name.as_str(), &fs.right));
        }
        if sets.is_empty() {
            return Ok(None);
        }
        let mut fields = Vec::new();
        for (f, set) in sets {
            fields.push((f.to_string(), self.ty_of_set(set, &env, name, f)?));
        }
        let mut ps = self.plains.borrow_mut();
        ps.push(PlainDef { name: format_ident!("{}", name), fields });
        Ok(Some(ps.len() - 1))
    }

    fn tag_enum(&self, mut tags: Vec<usize>, place: &str, field: &str) -> usize {
        let mut enums = self.enums.borrow_mut();
        let mut sorted = tags.clone();
        sorted.sort();
        if let Some(i) = enums.iter().position(|x| {
            let mut s = x.tags.clone();
            s.sort();
            s == sorted
        }) {
            return i;
        }
        tags.dedup();
        enums.push(TagEnum { name: format_ident!("{}{}", camel(place), camel(field)), tags });
        enums.len() - 1
    }

    fn kind_field_ty(&self, k: usize, f: &str, at: Span) -> R<Ty> {
        let kd = &self.m.kinds[k];
        let Some((_, set)) = kd.fields.iter().find(|(n, _)| *n == f) else {
            return not_built(at, format!("`{f}` of `{}`, which has no such field", kd.name));
        };
        let env = if kd.user { Env::default() } else { Env::lib() };
        self.ty_of_set(set, &env, kd.name, f)
    }

    /// The Rust type of a value.
    fn ty_of_value(&self, v: &SV<'a>, at: Span) -> R<Ty> {
        Ok(match v {
            SV::Num(Num::Int(_)) => Ty::I64,
            SV::Num(Num::Ratio(..)) => Ty::Numeric,
            SV::Text(_) => Ty::Str,
            SV::Bool(_) => Ty::Bool,
            SV::Rust(r) => r.ty.clone(),
            SV::Kind(_) => {
                self.kind_enum.set(true);
                Ty::KindId
            }
            SV::Tag(t) => Ty::Tags(self.tag_enum(vec![*t], self.m.tags[*t], "")),
            SV::State(s) => {
                let states = self.states.borrow();
                let st = &states[s.state];
                if st.fields.len() == 1 { st.fields[0].1.clone() } else { Ty::State(s.state) }
            }
            SV::Cases(c) => {
                // a value or one id: an `Option`
                let tag = c.arms.iter().any(|(_, _, x)| matches!(x, SV::Tag(_)));
                let other = c.arms.iter().find_map(|(_, _, x)| match x {
                    SV::Tag(_) => None,
                    x => self.ty_of_value(x, at).ok(),
                });
                if let (true, Some(t)) = (tag, &other) {
                    if !matches!(t, Ty::Tags(_) | Ty::Opt(_)) {
                        return Ok(Ty::Opt(Box::new(t.clone())));
                    }
                }
                let mut found = None;
                for (_, _, x) in &c.arms {
                    if let Ok(t) = self.ty_of_value(x, at) {
                        if matches!(x, SV::Rust(_)) || found.is_none() {
                            found = Some(t);
                        }
                    }
                }
                match found {
                    Some(t) => t,
                    None => return not_built(at, "the type of a value chosen as the program runs"),
                }
            }
            SV::Iter(it) => Ty::Vec(Box::new(it.elem.clone())),
            SV::Hist(h) => {
                let elem = match h.prefix.first() {
                    Some(x) => self.ty_of_value(x, at)?,
                    None => return not_built(at, "the type of a history's members"),
                };
                Ty::Vec(Box::new(elem))
            }
            other => return not_built(at, format!("the Rust type of {}", describe(other))),
        })
    }

    fn ty_tokens(&self, t: &Ty) -> TokenStream {
        match t {
            Ty::I32 => quote!(i32),
            Ty::I64 => quote!(i64),
            Ty::F64 => quote!(f64),
            Ty::Bool => quote!(bool),
            Ty::Str => quote!(String),
            Ty::Tags(e) => {
                let n = &self.enums.borrow()[*e].name;
                quote!(#n)
            }
            Ty::Opt(x) => {
                let x = self.ty_tokens(x);
                quote!(Option<#x>)
            }
            Ty::Event(k) => {
                let n = format_ident!("{}", camel(self.m.kinds[*k].name));
                quote!(#n)
            }
            Ty::Steps(s) => {
                let n = &self.states.borrow()[*s].event_name;
                quote!(#n)
            }
            Ty::State(s) => {
                let n = &self.states.borrow()[*s].ty_name;
                quote!(#n)
            }
            Ty::KindId => quote!(Kind),
            Ty::Numeric => quote!(::graph_std::Numeric),
            Ty::Id => {
                self.id_enum.set(true);
                quote!(Id)
            }
            Ty::Vec(x) => {
                let x = self.ty_tokens(x);
                quote!(Vec<#x>)
            }
            Ty::Row(c) => {
                let n = format_ident!("{}", camel(&self.m.colls[*c].def));
                quote!(#n)
            }
            Ty::U16 => quote!(u16),
            Ty::U32 => quote!(u32),
            Ty::Usize => quote!(usize),
            Ty::Store(n, _, _) => {
                let n = format_ident!("{}", &**n);
                quote!(#n)
            }
            Ty::Texts(i) => {
                let n = &self.texts.borrow()[*i].name;
                quote!(#n)
            }
            Ty::Odd => quote!(bool),
            Ty::Plain(i) => {
                let n = &self.plains.borrow()[*i].name;
                quote!(#n)
            }
        }
    }

    /// Whether a value of this type has Rust's `Default` (a `State` of such fields derives it).
    fn has_default(&self, t: &Ty) -> bool {
        match t {
            Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Str | Ty::Vec(_) | Ty::Opt(_) | Ty::U16 | Ty::U32 | Ty::Usize | Ty::Odd => true,
            Ty::State(s) => {
                let st = &self.states.borrow()[*s];
                if st.fields.len() == 1 { self.has_default(&st.fields[0].1) } else { st.fields.iter().all(|(_, t)| self.has_default(t)) }
            }
            _ => false,
        }
    }

    fn is_copy(&self, t: &Ty) -> bool {
        match t {
            Ty::Str | Ty::Vec(_) | Ty::Event(_) | Ty::Numeric | Ty::Row(_) | Ty::Store(..) => false,
            Ty::Opt(x) => self.is_copy(x),
            Ty::State(s) => self.states.borrow()[*s].fields.iter().all(|(_, t)| self.is_copy(t)),
            Ty::Plain(p) => self.plains.borrow()[*p].fields.iter().all(|(_, t)| self.is_copy(t)),
            _ => true,
        }
    }

    /// `v` as an owned Rust value of type `ty`.
    fn to_rust(&self, v: &SV<'a>, ty: &Ty, at: Span) -> R<TokenStream> {
        match (v, ty) {
            (SV::Rust(r), t) => {
                let ts = &r.ts;
                let own = match (r.place && !self.is_copy(&r.ty), &r.ty) {
                    // (a text lent as a `&str` too)
                    (true, Ty::Str) => quote!(#ts.to_owned()),
                    (true, _) => quote!(#ts.clone()),
                    _ => ts.clone(),
                };
                if r.ty == *t {
                    return Ok(own);
                }
                match (&r.ty, t) {
                    (x, Ty::Opt(inner)) if **inner == *x => Ok(quote!(Some(#own))),
                    // widening, which loses nothing (`as`: `From` is not `const`)
                    (Ty::I32 | Ty::U16 | Ty::U32, Ty::I64) => Ok(quote!(#own as i64)),
                    (Ty::I32 | Ty::U16 | Ty::U32, Ty::F64) => Ok(quote!(f64::from(#own))),
                    (Ty::I64 | Ty::Usize, Ty::F64) => Ok(quote!(#own as f64)),
                    (Ty::Usize, Ty::I64) => Ok(quote!(#own as i64)),
                    // a whole number into a narrower set: as it is where its range fits, else
                    // none past it
                    (Ty::I64 | Ty::Usize, Ty::I32) => {
                        let fits = self.range(v).is_some_and(|(lo, hi)| lo >= i128::from(i32::MIN) && hi <= i128::from(i32::MAX));
                        if fits {
                            let own = operand(&own, 11, false);
                            Ok(quote!(#own as i32))
                        } else {
                            self.refuse_none(quote!(i32::try_from(#own).ok()), "a whole number past `Int32`", at)
                        }
                    }
                    (Ty::Tags(a), Ty::Tags(b)) if a == b => Ok(own),
                    (Ty::Texts(_), Ty::Str) => Ok(quote!(String::from(#own.as_str()))),
                    (Ty::Odd, Ty::I64) => Ok(quote!(i64::from(#own))),
                    _ => not_built(at, format!("a value of Rust type {:?} where {:?} is wanted", r.ty, t)),
                }
            }
            (SV::Num(Num::Int(i)), Ty::Usize | Ty::U16 | Ty::U32) if *i >= 0 => Ok(Literal::i128_unsuffixed(*i).into_token_stream()),
            (SV::Num(n), Ty::I32 | Ty::I64) => match n {
                Num::Int(i) => Ok(Literal::i128_unsuffixed(*i).into_token_stream()),
                Num::Ratio(..) => not_built(at, "a number that is not whole where a whole number is wanted"),
            },
            (SV::Num(n), Ty::F64) => {
                let f = n.f();
                Ok(Literal::f64_unsuffixed(f).into_token_stream())
            }
            (SV::Num(n), Ty::Numeric) => {
                let (a, b) = n.parts();
                let (a, b) = (Literal::i128_unsuffixed(a), Literal::i128_unsuffixed(b));
                Ok(quote!(::graph_std::Numeric::ratio(#a, #b)))
            }
            (SV::Text(s), Ty::Str) => {
                if s.is_empty() {
                    Ok(quote!(String::new()))
                } else {
                    let s = s.to_string();
                    Ok(quote!(String::from(#s)))
                }
            }
            (SV::Bool(b), Ty::Bool) => Ok(if *b { quote!(true) } else { quote!(false) }),
            (SV::Text(t), Ty::Texts(i)) => {
                let te = &self.texts.borrow()[*i];
                let n = &te.name;
                match te.variant(t) {
                    Some(v) => Ok(quote!(#n::#v)),
                    None => not_built(at, format!("`{t}` where one of `{n}` is wanted")),
                }
            }
            (SV::NoneV, Ty::Opt(_)) => Ok(quote!(None)),
            // the one id of a value or that id (`Int32 | Nobody`)
            (SV::Tag(_), Ty::Opt(inner)) if !matches!(**inner, Ty::Tags(_)) => Ok(quote!(None)),
            (x, Ty::Opt(inner)) if !matches!(x, SV::Cases(_)) => {
                let i = self.to_rust(x, inner, at)?;
                Ok(quote!(Some(#i)))
            }
            (SV::Tag(t), Ty::Tags(e)) => {
                let enums = self.enums.borrow();
                if !enums[*e].tags.contains(t) {
                    return not_built(at, format!("`{}` where one of other ids is wanted", self.m.tags[*t]));
                }
                let n = &enums[*e].name;
                let v = format_ident!("{}", self.m.tags[*t]);
                Ok(quote!(#n::#v))
            }
            (SV::Thing(_) | SV::Outside(_), Ty::Id) => Ok(self.id_of(v)),
            (SV::Kind(k), Ty::KindId) => {
                self.kind_enum.set(true);
                let v = format_ident!("{}", camel(self.m.kinds[*k].name));
                Ok(quote!(Kind::#v))
            }
            (SV::Event(e), Ty::Event(k)) if e.kind == *k => {
                let n = format_ident!("{}", camel(self.m.kinds[*k].name));
                let fs = self.event_fields(e, at)?;
                Ok(quote!(#n { #(#fs),* }))
            }
            (SV::State(s), t) => {
                let states = self.states.borrow();
                let st = &states[s.state];
                if st.fields.len() == 1 {
                    let (f, fty) = st.fields[0].clone();
                    drop(states);
                    match s.over.iter().find(|(n, _)| *n == f) {
                        Some((_, x)) => self.to_rust(x, t, at),
                        None => {
                            let _ = fty;
                            Ok(s.ts.clone())
                        }
                    }
                } else {
                    let n = st.ty_name.clone();
                    let fields = st.fields.clone();
                    drop(states);
                    let mut fs = Vec::new();
                    for (f, fty) in &fields {
                        if let Some((_, x)) = s.over.iter().find(|(n, _)| n == f) {
                            let fi = field_ident(f);
                            let xv = self.to_rust(x, fty, at)?;
                            fs.push(quote!(#fi: #xv));
                        }
                    }
                    let base = &s.ts;
                    if fs.is_empty() {
                        Ok(base.clone())
                    } else {
                        Ok(quote!(#n { #(#fs,)* ..#base }))
                    }
                }
            }
            (SV::Obj(o), t) => {
                // a struct literal standing for a state: its fields
                let st = match t {
                    Ty::State(s) => Some(*s),
                    _ => None,
                };
                let _ = st;
                let _ = o;
                not_built(at, "a struct where a value is wanted")
            }
            (SV::Cases(c), t) => self.cases(c, |x| self.to_rust(x, t, at)),
            (SV::Iter(it), Ty::Vec(elem)) if it.elem == **elem => Ok(it.collect()),
            (SV::List(xs), Ty::Vec(elem)) => {
                let mut items = Vec::new();
                for x in xs.iter() {
                    items.push(self.to_rust(x, elem, at)?);
                }
                if items.is_empty() {
                    Ok(quote!(Vec::new()))
                } else {
                    Ok(quote!(vec![#(#items),*]))
                }
            }
            _ => not_built(at, format!("{} as Rust {:?}", describe(v), ty)),
        }
    }

    /// `v` lent: a text as `&str`.
    fn borrowed(&self, v: &SV<'a>, at: Span) -> R<TokenStream> {
        match v {
            SV::Text(s) => {
                let s = s.to_string();
                Ok(quote!(#s))
            }
            SV::Rust(r) => {
                let ts = &r.ts;
                Ok(quote!(&#ts))
            }
            other => self.to_rust(other, &Ty::Str, at),
        }
    }

    fn event_fields(&self, e: &EventV<'a>, at: Span) -> R<Vec<TokenStream>> {
        let mut out = Vec::new();
        for (f, _) in &self.m.kinds[e.kind].fields {
            let ty = self.kind_field_ty(e.kind, f, at)?;
            let v = e.fields.iter().find(|(n, _)| n == f).map(|(_, v)| v.clone()).unwrap_or(SV::NoneV);
            let fi = field_ident(f);
            let x = self.to_rust(&v, &ty, at)?;
            let xs = x.to_string();
            if xs == fi.to_string() || xs.strip_prefix("__in_") == Some(f) {
                // (a field of the handed-in event keeps its placeholder, named as the field)
                out.push(x);
            } else {
                out.push(quote!(#fi: #x));
            }
        }
        Ok(out)
    }
}

/// A set written for a field: an expression, or a name a pattern says (`{ value: Numeric }`).
#[derive(Clone, Copy)]
enum SetSrc<'a> {
    Expr(&'a ast::Expr),
    Name(&'a ast::Name),
}

/// What `field_def` finds, with the set its field is written with, if one is.
#[derive(Clone)]
enum FDef<'a> {
    Expr { expr: &'a ast::Expr, env: Env<'a>, piece: Piece<'a>, set: Option<(SetSrc<'a>, Env<'a>)> },
    /// A field taken apart from a value: `{ state: … }: match …`.
    Part { expr: &'a ast::Expr, field: String, env: Env<'a>, piece: Piece<'a>, set: Option<(SetSrc<'a>, Env<'a>)> },
    Given(SV<'a>),
}

impl<'a> FDef<'a> {
    fn with_set(mut self, s: Option<(SetSrc<'a>, Env<'a>)>) -> FDef<'a> {
        match &mut self {
            FDef::Expr { set, .. } | FDef::Part { set, .. } => {
                if set.is_none() {
                    *set = s;
                }
            }
            FDef::Given(_) => {}
        }
        self
    }
    fn piece(&self) -> Option<&Piece<'a>> {
        match self {
            FDef::Expr { piece, .. } | FDef::Part { piece, .. } => Some(piece),
            FDef::Given(_) => None,
        }
    }
    fn origin(&self) -> Option<&'a str> {
        self.piece().and_then(|p| p.origin)
    }
    fn set(&self) -> Option<(SetSrc<'a>, Env<'a>)> {
        match self {
            FDef::Expr { set, .. } | FDef::Part { set, .. } => set.clone(),
            FDef::Given(_) => None,
        }
    }
}

enum Arg {
    Ident(String),
    Lit(String),
    Expr(TokenStream),
    /// A float known when compiling: its text as Rust writes it, and the literal.
    Float(String, TokenStream),
}

impl Arg {
    fn tokens(&self) -> TokenStream {
        match self {
            Arg::Ident(i) => {
                let i = Ident::new(i, sp());
                quote!(#i)
            }
            Arg::Lit(s) => quote!(#s),
            Arg::Expr(t) | Arg::Float(_, t) => t.clone(),
        }
    }
}

/// What a pattern says of a value: it cannot fit, it fits (binding these names), or it is
/// tested at run time (a Rust pattern over the value's run-time parts, and a guard).
enum PatR<'a> {
    No,
    Yes(Vec<(String, SV<'a>)>),
    Rust { pat: TokenStream, guard: Option<TokenStream>, binds: Vec<(String, SV<'a>)> },
}

impl<'a> PatR<'a> {
    fn rust(pat: TokenStream) -> PatR<'a> {
        PatR::Rust { pat, guard: None, binds: Vec::new() }
    }
    fn and(self, o: PatR<'a>) -> PatR<'a> {
        match (self, o) {
            (PatR::No, _) | (_, PatR::No) => PatR::No,
            (PatR::Yes(mut a), PatR::Yes(b)) => {
                a.extend(b);
                PatR::Yes(a)
            }
            (PatR::Yes(a), PatR::Rust { pat, guard, mut binds }) | (PatR::Rust { pat, guard, mut binds }, PatR::Yes(a)) => {
                binds.extend(a);
                PatR::Rust { pat, guard, binds }
            }
            (PatR::Rust { pat: p1, guard: g1, binds: mut b1 }, PatR::Rust { pat: p2, guard: g2, binds: b2 }) => {
                b1.extend(b2);
                let underscore = |p: &TokenStream| p.to_string() == "_";
                let pat = if underscore(&p1) { p2 } else { p1 };
                let guard = match (g1, g2) {
                    (Some(a), Some(b)) => Some(quote!(#a && #b)),
                    (a, b) => a.or(b),
                };
                PatR::Rust { pat, guard, binds: b1 }
            }
        }
    }
    fn or(self, o: PatR<'a>) -> PatR<'a> {
        match (self, o) {
            (PatR::Yes(_), _) | (_, PatR::Yes(_)) => PatR::Yes(Vec::new()),
            (PatR::No, x) | (x, PatR::No) => x,
            (PatR::Rust { pat: p1, guard: None, .. }, PatR::Rust { pat: p2, guard: None, .. }) => PatR::rust(quote!(#p1 | #p2)),
            (PatR::Rust { pat: p1, guard: g1, .. }, PatR::Rust { pat: p2, guard: g2, .. }) => {
                let g1 = g1.unwrap_or(quote!(true));
                let g2 = g2.unwrap_or(quote!(true));
                let _ = (p1, p2);
                PatR::Rust { pat: quote!(_), guard: Some(quote!((#g1) || (#g2))), binds: Vec::new() }
            }
        }
    }
}

use quote::ToTokens;

fn flatten_both<'a>(e: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
            flatten_both(left, out);
            flatten_both(right, out);
        }
        _ => out.push(e),
    }
}

fn flatten_either<'a>(e: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Either, left, right, .. } => {
            flatten_either(left, out);
            flatten_either(right, out);
        }
        _ => out.push(e),
    }
}

fn left_names<'a>(l: &'a ast::Left) -> Vec<&'a str> {
    match l {
        ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(n), .. }) => vec![n.name.as_str()],
        ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Struct { fields }, .. }) => fields.iter().map(|f| f.field.name.as_str()).collect(),
        _ => Vec::new(),
    }
}

fn env_is_lib(env: &Env<'_>) -> bool {
    let mut cur = env.0.clone();
    while let Some(f) = cur {
        if let FrameKind::Lib = f.kind {
            return true;
        }
        cur = f.up.0.clone();
    }
    false
}

fn static_compare(c: ast::Compare, a: &SV<'_>, b: &SV<'_>) -> Option<bool> {
    use ast::Compare as C;
    let eq = match (a, b) {
        (SV::Num(x), SV::Num(y)) => {
            let (x, y) = (x.f(), y.f());
            return Some(match c {
                C::Eq => x == y,
                C::Ne => x != y,
                C::Lt => x < y,
                C::Le => x <= y,
                C::Gt => x > y,
                C::Ge => x >= y,
            });
        }
        (SV::Text(x), SV::Text(y)) => x == y,
        (SV::Bool(x), SV::Bool(y)) => x == y,
        (SV::Tag(x), SV::Tag(y)) => x == y,
        (SV::Kind(x), SV::Kind(y)) => x == y,
        (SV::NoneV, SV::NoneV) => true,
        (SV::Thing(x), SV::Thing(y)) => x == y,
        _ => return None,
    };
    match c {
        C::Eq => Some(eq),
        C::Ne => Some(!eq),
        _ => None,
    }
}

fn static_arith(op: ast::BinOp, a: Num, b: Num) -> Option<Num> {
    use ast::BinOp as B;
    let ((an, ad), (bn, bd)) = (a.parts(), b.parts());
    Some(match op {
        B::Add => Num::of(an.checked_mul(bd)?.checked_add(bn.checked_mul(ad)?)?, ad.checked_mul(bd)?),
        B::Sub => Num::of(an.checked_mul(bd)?.checked_sub(bn.checked_mul(ad)?)?, ad.checked_mul(bd)?),
        B::Mul => Num::of(an.checked_mul(bn)?, ad.checked_mul(bd)?),
        B::Div if bn != 0 => Num::of(an.checked_mul(bd)?, ad.checked_mul(bn)?),
        B::Rem if ad == 1 && bd == 1 && bn != 0 => Num::Int(an.rem_euclid(bn)),
        _ => return None,
    })
}

/// An operand of a Rust operator of precedence `prec` (`+` 9, `*` 10, a comparison 8), in
/// parentheses when it is an operation that binds less tightly (or as tightly, on the right).
fn operand(ts: &TokenStream, prec: u8, right: bool) -> TokenStream {
    use syn::BinOp as O;
    let Ok(syn::Expr::Binary(b)) = syn::parse2::<syn::Expr>(ts.clone()) else { return ts.clone() };
    let own = match b.op {
        O::Mul(_) | O::Div(_) | O::Rem(_) => 10,
        O::Add(_) | O::Sub(_) => 9,
        O::Eq(_) | O::Ne(_) | O::Lt(_) | O::Le(_) | O::Gt(_) | O::Ge(_) => 8,
        O::And(_) => 7,
        O::Or(_) => 6,
        _ => 0,
    };
    if own < prec || own == prec && right { quote!((#ts)) } else { ts.clone() }
}

fn compare_op(c: ast::Compare) -> TokenStream {
    use ast::Compare as C;
    match c {
        C::Eq => quote!(==),
        C::Ne => quote!(!=),
        C::Lt => quote!(<),
        C::Le => quote!(<=),
        C::Gt => quote!(>),
        C::Ge => quote!(>=),
    }
}

fn camel(s: &str) -> String {
    graph_compiler::book::lower::upper_camel(s)
}

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
];

fn field_ident(name: &str) -> Ident {
    if KEYWORDS.contains(&name) {
        Ident::new_raw(name, sp())
    } else {
        Ident::new(name, sp())
    }
}

// ---------------------------------------------------------------- writing the Rust

/// Where a handed-in event is addressed: a thing, or a channel someone listens to.
#[derive(Clone)]
enum Target {
    Thing(usize),
    Topic(String),
    /// A thing made while running, of this collection, by its key.
    Row(usize),
}

impl<'a> Lowering<'a> {
    /// The things that hear what is sent to `to`, in the order written.
    fn hearers(&self, to: &SV<'a>) -> R<Vec<usize>> {
        let mut out = Vec::new();
        for (i, t) in self.m.things.iter().enumerate() {
            if !t.receiver {
                continue;
            }
            let own = matches!(to, SV::Thing(x) if *x == i) && t.id;
            let listens = match self.thing_field(i, "listens_to", sp(), &Moment::Init)? {
                SV::List(xs) => xs.iter().any(|x| match (x, to) {
                    (SV::Text(a), SV::Text(b)) => a == b,
                    (SV::Thing(a), SV::Thing(b)) => a == b,
                    (SV::Outside(a), SV::Outside(b)) => a == b,
                    _ => false,
                }),
                SV::NoneV => false,
                _ => return not_built(sp(), format!("`{}.listens_to` not known when compiling", t.name)),
            };
            if listens && t.coll.is_some() {
                return not_built(sp(), format!("things made while running (`{}`) that listen to a channel or a thing", t.name));
            }
            if own || listens {
                out.push(i);
            }
        }
        Ok(out)
    }

    /// The channels some thing listens to.
    fn topics(&self) -> R<Vec<String>> {
        let mut out = Vec::new();
        for (i, t) in self.m.things.iter().enumerate() {
            if !t.receiver {
                continue;
            }
            if let SV::List(xs) = self.thing_field(i, "listens_to", sp(), &Moment::Init)? {
                for x in xs.iter() {
                    if let SV::Text(s) = x {
                        if !out.contains(&s.to_string()) {
                            out.push(s.to_string());
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// What `t` keeps changes when it hears `e`: the updates, in the order kept.
    fn updates(&self, t: usize, e: &SV<'a>, at: Span) -> R<Vec<TokenStream>> {
        use UpdateForm as F;
        let mut out = Vec::new();
        let n = self.kept.borrow().len();
        for k in 0..n {
            if self.kept.borrow()[k].thing != t {
                continue;
            }
            let name = self.kept_place(k);
            let m = Moment::Heard { thing: t, event: e.clone(), send: false };
            let (form, h) = {
                let kept = self.kept.borrow();
                match &kept[k].what {
                    What::Count(h) => (F::Count, h.clone()),
                    What::Odd(h) => (F::Odd, h.clone()),
                    What::Any(h, p, env) => (F::Any(p, env.clone()), h.clone()),
                    What::List(h) => (F::List, h.clone()),
                    What::Field(f, h) => (F::Field(f.clone()), h.clone()),
                    What::State(s) => (F::State(*s), self.states.borrow()[*s].hist.clone()),
                    What::Coll(c) => (F::Coll(*c), self.m.colls[*c].hist.clone()),
                    What::Made(_) => continue,
                }
            };
            self.guarding.set(true);
            self.member_guards.borrow_mut().clear();
            let r = self.update_one(k, t, form, &h, e, &m, name, at);
            self.guarding.set(false);
            let guards = std::mem::take(&mut *self.member_guards.borrow_mut());
            let Some(code) = r?.filter(|c| !c.is_empty()) else { continue };
            // (the test of a member is made once, however often the update reads the member)
            let mut gs: Vec<String> = Vec::new();
            let guards: Vec<TokenStream> = guards.into_iter().filter(|g| {
                let t = g.to_string();
                let new = !gs.contains(&t);
                gs.push(t);
                new
            }).collect();
            if guards.is_empty() {
                out.push(code);
            } else {
                out.push(quote!(if #(#guards)&&* { #code }));
            }
        }
        Ok(out)
    }

    /// The update of what is kept as `k` when `t` hears `e`, if `e` is a member of its history.
    #[allow(clippy::too_many_arguments)]
    fn update_one(&self, k: usize, t: usize, form: UpdateForm<'a>, h: &Rc<Hist<'a>>, e: &SV<'a>, m: &Moment<'a>, name: TokenStream, at: Span) -> R<Option<TokenStream>> {
        use UpdateForm as F;
        let m = m.clone();
        let mut out = Vec::new();
        {
            let Some(member) = self.member(h, e, &m)? else { return Ok(None) };
            self.written.borrow_mut().insert(self.kept.borrow()[k].name.to_string());
            match form {
                F::Count => out.push(quote!(#name += 1;)),
                F::Odd => out.push(quote!(#name = !#name;)),
                F::Any(p, env) => {
                    if matches!(self.pat(&member, p, &env, &m)?, PatR::Yes(_)) {
                        out.push(quote!(#name = true;));
                    }
                }
                F::List => {
                    let ty = self.kept.borrow()[k].ty.clone();
                    let Ty::Vec(elem) = ty else { return Ok(None) };
                    let x = self.to_rust(&member, &elem, at)?;
                    out.push(quote!(#name.push(#x);));
                }
                F::Field(f) => {
                    let ty = self.kept.borrow()[k].ty.clone();
                    let obj = self.m.things[t].obj.clone();
                    let Some(d) = self.field_def(&obj, &f) else { return Ok(None) };
                    let v = self.eval_def(&d, &m)?;
                    out.push(self.assign(name, &v, &ty, at)?);
                }
                F::Coll(c) => {
                    let made = self.make(c, &member, &m, at)?;
                    out.push(quote!(#name.push(#made);));
                }
                F::State(s) => {
                    let ev = if self.states.borrow()[s].params() {
                        let args = self.step_args(s, e, at)?;
                        quote!(#(#args),*)
                    } else {
                        self.as_steps(s, e, at)?
                    };
                    let (hosted, fallible, step_fn, copy) = {
                        let states = self.states.borrow();
                        let st = &states[s];
                        (st.hosted(), st.fallible, st.step_fn(), st.fields.iter().all(|(_, t)| self.is_copy(t)))
                    };
                    let keep_before = self.befores.borrow().contains(&t);
                    // (a state that is not `Copy` is moved into its step, which gives it back)
                    let takes = self.has_default(&Ty::State(s));
                    let now = if keep_before {
                        out.push(if copy { quote!(let before = #name;) } else { quote!(let before = #name.clone();) });
                        if copy { quote!(before) } else { quote!(before.clone()) }
                    } else if copy {
                        name.clone()
                    } else if takes {
                        quote!(::core::mem::take(&mut #name))
                    } else {
                        quote!(#name.clone())
                    };
                    let call = if hosted { quote!(#now.step(#ev)) } else { quote!(#step_fn(#now, #ev)) };
                    let enum_ev = !self.states.borrow()[s].params();
                    if fallible && !keep_before && enum_ev && self.m.things[t].coll.is_none() {
                        // a step that may have no value, of a thing's state: one method, each
                        // event's arm calling it
                        let r = self.refusal_name(t);
                        let m = format_ident!("{}_step", self.m.things[t].name);
                        let en = self.states.borrow()[s].event_name.clone();
                        let call = if hosted { quote!(#now.step(event)) } else { quote!(#step_fn(#now, event)) };
                        let doc = format!(" `{}` steps on `event`; once it has no value, every event is refused.", self.m.things[t].name);
                        self.step_methods.borrow_mut().insert(m.to_string(), quote! {
                            #[doc = #doc]
                            fn #m(&mut self, event: #en) -> Result<(), ::graph_runtime::Refusal> {
                                match #call {
                                    Some(v) => {
                                        #name = v;
                                        Ok(())
                                    }
                                    None => Err(*self.refused.insert(#r)),
                                }
                            }
                        });
                        out.push(quote!(self.#m(#ev)?;));
                    } else if fallible {
                        let r = self.refusal_name(t);
                        out.push(quote!(match #call { Some(v) => #name = v, None => return Err(*self.refused.insert(#r)) }));
                    } else {
                        out.push(quote!(#name = #call;));
                    }
                }
            }
        }
        Ok(Some(quote!(#(#out)*)))
    }

    /// A thing of collection `c` made from `member`, a new member of its grown list: what it
    /// keeps, each at its start, and what it reads of what it was made from worked out now.
    fn make(&self, c: usize, member: &SV<'a>, m: &Moment<'a>, at: Span) -> R<TokenStream> {
        let (path, thing) = (self.m.colls[c].path.clone(), self.m.colls[c].thing);
        let mut v = member.clone();
        for i in path {
            v = match v {
                SV::List(xs) => xs.get(i).cloned().unwrap_or(SV::NoneV),
                _ => return not_built(at, "a thing made while running, not where it was found"),
            };
        }
        let SV::Obj(made) = v else { return not_built(at, "a thing made while running that is no struct") };
        let mut fields = Vec::new();
        let n = self.kept.borrow().len();
        for k in 0..n {
            let (kt, name, ty, init, what) = {
                let kept = self.kept.borrow();
                let c = &kept[k];
                let w = if let What::Made(f) = &c.what { Some(f.clone()) } else { None };
                (c.thing, c.name.clone(), c.ty.clone(), c.init.clone(), w)
            };
            if kt != thing {
                continue;
            }
            let x = match what {
                Some(f) => {
                    let v = self.obj_field(&made, &f, at, m)?;
                    self.to_rust(&v, &ty, at)?
                }
                None => match &ty {
                    Ty::State(_) => return not_built(at, "a thing made while running that is a `Machine`"),
                    _ => self.to_rust(&init, &ty, at)?,
                },
            };
            if x.to_string() == name.to_string() || x.to_string().strip_prefix("__in_") == Some(&name.to_string()) {
                fields.push(x);
            } else {
                fields.push(quote!(#name: #x));
            }
        }
        let def = format_ident!("{}", camel(&self.m.colls[c].def));
        Ok(quote!(#def { #(#fields),* }))
    }

    /// The refusal a thing's state gives once it has no value (`ROOM_VALUE_NONE`).
    fn refusal_name(&self, t: usize) -> Ident {
        let thing = self.m.things[t].name;
        let fields = self.states.borrow().iter().find(|s| s.things.contains(&t)).map(|s| s.fields.iter().map(|(f, _)| f.clone()).collect::<Vec<_>>()).unwrap_or_default();
        let what = if fields.len() == 1 { format!("{thing}_{}", fields[0]) } else { thing.to_string() };
        format_ident!("{}_NONE", what.to_uppercase())
    }

    /// `place = v`, as Rust: a text set to `""` is cleared.
    fn assign(&self, place: TokenStream, v: &SV<'a>, ty: &Ty, at: Span) -> R<TokenStream> {
        if let (SV::Text(s), Ty::Str) = (v, ty) {
            if s.is_empty() {
                return Ok(quote!(#place.clear();));
            }
        }
        let x = self.to_rust(v, ty, at)?;
        Ok(quote!(#place = #x;))
    }

    /// An event of known kind as the arguments of the step of a state that steps on its kind
    /// alone: its fields, each lent where it is not `Copy`.
    fn step_args(&self, s: usize, e: &SV<'a>, at: Span) -> R<Vec<TokenStream>> {
        let ev = match e {
            SV::Event(ev) => ev.clone(),
            SV::Kind(k) => Rc::new(EventV { kind: *k, fields: Vec::new(), to: None }),
            _ => return not_built(at, "a step on an event not known when compiling"),
        };
        let _ = s;
        let mut out = Vec::new();
        for (f, _) in &self.m.kinds[ev.kind].fields {
            let ty = self.kind_field_ty(ev.kind, f, at)?;
            let v = ev.fields.iter().find(|(n, _)| n == f).map(|(_, v)| v.clone()).unwrap_or(SV::NoneV);
            out.push(if self.is_copy(&ty) { self.to_rust(&v, &ty, at)? } else { self.lend(&v, &ty, at)? });
        }
        Ok(out)
    }

    /// `v` lent as a `&T` (a text as a `&str`).
    fn lend(&self, v: &SV<'a>, ty: &Ty, at: Span) -> R<TokenStream> {
        match v {
            SV::Rust(r) if r.ty == *ty => {
                let ts = &r.ts;
                Ok(quote!(&#ts))
            }
            SV::Text(t) if *ty == Ty::Str => {
                let t = t.to_string();
                Ok(quote!(#t))
            }
            other => {
                let x = self.to_rust(other, ty, at)?;
                Ok(quote!(&#x))
            }
        }
    }

    /// An event of known kind as a value of a state's events.
    fn as_steps(&self, s: usize, e: &SV<'a>, at: Span) -> R<TokenStream> {
        let SV::Event(ev) = e else {
            if let SV::Kind(k) = e {
                return self.as_steps(s, &SV::Event(Rc::new(EventV { kind: *k, fields: Vec::new(), to: None })), at);
            }
            return not_built(at, "a step on an event not known when compiling");
        };
        let en = self.states.borrow()[s].event_name.clone();
        let v = format_ident!("{}", camel(self.m.kinds[ev.kind].name));
        let fs = self.event_fields(ev, at)?;
        Ok(if fs.is_empty() { quote!(#en::#v) } else { quote!(#en::#v { #(#fs),* }) })
    }

    /// Hands `e` (sent by `from`) to where it goes, as Rust; `flow` says what that does.
    /// Inline, the events are handled in the log's order worked out when compiling: an event
    /// to a thing inside is its hearers' updates, and what they send goes at the end of a
    /// queue kept while compiling, so every answer to one event comes after every event
    /// already sent (breadth first); with a run-time queue (`queued`), an event a thing sends
    /// to a thing inside is put at the end of that queue, as the log would hold it.
    fn deliver(&self, e: &SV<'a>, from: Option<usize>, at: Span, flow: &mut Flow) -> R<TokenStream> {
        let q = VecDeque::from([Pending { e: e.clone(), from, chain: Rc::new(Vec::new()), writes_at: 0 }]);
        self.drain(q, 0, at, flow)
    }

    /// Handles the events of a queue kept while compiling, in order, as Rust. `writes` counts
    /// the updates written so far on this path: an event whose fields read what the program
    /// keeps, delivered after an update written since it was sent, would read the value after
    /// it, so the program needs a run-time queue.
    fn drain(&self, mut q: VecDeque<Pending<'a>>, mut writes: usize, at: Span, flow: &mut Flow) -> R<TokenStream> {
        let mut code = Vec::new();
        while let Some(p) = q.pop_front() {
            let ev = match &p.e {
                SV::Event(ev) => ev.clone(),
                SV::Kind(k) => Rc::new(EventV { kind: *k, fields: Vec::new(), to: None }),
                _ => return not_built(at, "sending something that is not an event of a known kind"),
            };
            let e = SV::Event(ev.clone());
            let from = p.from;
            let to = match &ev.to {
                Some(t) => t.clone(),
                None => match from {
                    Some(f) if self.m.things[f].id => match self.m.things[f].coll {
                        Some(_) => return not_built(at, "an event with no `to` sent by a thing made while running"),
                        None => SV::Thing(f),
                    },
                    _ => return not_built(at, "an event with no `to`, sent by a thing with no id"),
                },
            };
            // its fields read what the program keeps: worked out where it is delivered
            let reads = self.event_fields(&ev, at).map(|fs| fs.iter().any(|t| mentions(t, "self") || mentions(t, "row"))).unwrap_or(true);
            if reads && writes > p.writes_at && !self.queued.get() {
                return Err(Error::new(QUEUE, at, "a run-time queue"));
            }
            let queue = self.queued.get() && from.is_some();
            let depth = p.chain.len();
            match &to {
                SV::Outside(o) => {
                    flow.outs.add(depth);
                    if reads {
                        flow.touch.add(depth);
                    }
                    flow.out = true;
                    flow.sub_out |= from.is_some();
                    self.note_out(ev.kind, Some(*o), from, false);
                    let v = format_ident!("{}", camel(self.m.kinds[ev.kind].name));
                    let mut fs = self.event_fields(&ev, at)?;
                    if self.outs.borrow().iter().any(|x| x.kind == ev.kind && x.dynamic) {
                        let id = self.id_of(&to);
                        fs.insert(0, quote!(to: #id));
                    }
                    code.push(if fs.is_empty() { quote!(out.push(Out::#v);) } else { quote!(out.push(Out::#v { #(#fs),* });) });
                }
                SV::Rust(r) if r.ty == Ty::Id => {
                    // an id chosen at run time: a receiver of the program, or out; what is
                    // still to be handled follows in each arm
                    self.note_out(ev.kind, None, from, true);
                    flow.out = true;
                    flow.outs.add(depth);
                    flow.touch.add(depth);
                    flow.sub_out |= from.is_some();
                    let mut arms = Vec::new();
                    for (i, t) in self.m.things.iter().enumerate() {
                        if !t.id || !t.receiver || t.coll.is_some() {
                            continue;
                        }
                        let e2 = SV::Event(Rc::new(EventV { kind: ev.kind, fields: ev.fields.clone(), to: Some(SV::Thing(i)) }));
                        let mut q2 = q.clone();
                        q2.push_front(Pending { e: e2, from, chain: p.chain.clone(), writes_at: p.writes_at });
                        let body = self.drain(q2, writes, at, flow)?;
                        let tv = format_ident!("{}", camel(t.name));
                        arms.push(quote!(Id::#tv => { #body }));
                    }
                    let v = format_ident!("{}", camel(self.m.kinds[ev.kind].name));
                    let fs = self.event_fields(&ev, at)?;
                    let ts = &r.ts;
                    self.id_enum.set(true);
                    let rest = self.drain(q, writes, at, flow)?;
                    if arms.is_empty() {
                        code.push(quote!(out.push(Out::#v { to: #ts #(, #fs)* }); #rest));
                    } else {
                        code.push(quote!(match #ts { #(#arms)* to => { out.push(Out::#v { to #(, #fs)* }); #rest } }));
                    }
                    return Ok(quote!(#(#code)*));
                }
                SV::Thing(_) | SV::Text(_) => {
                    let hs = self.hearers(&to)?;
                    if hs.is_empty() {
                        if let SV::Thing(t) = &to {
                            if !self.m.things[*t].receiver {
                                return not_built(at, "an event to a thing that does not receive");
                            }
                        }
                        continue;
                    }
                    flow.inner = true;
                    flow.sub_in |= from.is_some();
                    if queue {
                        flow.touch.add(depth);
                        flow.writes = true;
                        let to_ts = match &to {
                            SV::Thing(t) => {
                                let tv = format_ident!("{}", camel(self.m.things[*t].name));
                                quote!(To::#tv)
                            }
                            SV::Text(s) => {
                                let s = s.to_string();
                                quote!(To::Topic(String::from(#s)))
                            }
                            _ => unreachable!(),
                        };
                        code.push(self.enqueue(&ev, to_ts, at)?);
                        continue;
                    }
                    // an event caused by one of its own kind to the same hearer: events that may
                    // answer each other without end
                    if hs.iter().any(|h| p.chain.contains(&(ev.kind, *h))) {
                        return Err(Error::new(QUEUE, at, "a run-time queue"));
                    }
                    let mut sends = Vec::new();
                    for &h in &hs {
                        // what it sends is worked out first (it may read its state before the
                        // event: `let before`), then its updates
                        if self.m.things[h].sender && self.answers(h, &e)? {
                            let m = Moment::Heard { thing: h, event: e.clone(), send: true };
                            let v = self.thing_field(h, "events_out", at, &m)?;
                            if self.reads_kept(&v, at) {
                                flow.touch.add(depth);
                            }
                            sends.push((h, v));
                        }
                        let u = self.updates(h, &e, at)?;
                        if !u.is_empty() {
                            flow.touch.add(depth);
                            flow.writes = true;
                            flow.write.add(depth);
                            writes += 1;
                        }
                        code.extend(u);
                    }
                    let rest = self.enqueue_sends(&sends, q, writes, &p.chain, ev.kind, at, flow)?;
                    code.push(rest);
                    return Ok(quote!(#(#code)*));
                }
                SV::Row(c, key) => {
                    // a thing made while running, reached by its key: nobody hears a key with no
                    // thing
                    let co = &self.m.colls[*c];
                    let r = co.thing;
                    if self.m.things[r].sender {
                        return not_built(at, format!("things made while running that send (`{}`)", self.m.things[r].name));
                    }
                    if queue {
                        flow.inner = true;
                        flow.writes = true;
                        let tv = format_ident!("{}", camel(self.m.things[r].name));
                        let key = &**key;
                        code.push(self.enqueue(&ev, quote!(To::#tv(#key)), at)?);
                        continue;
                    }
                    let u = self.updates(r, &e, at)?;
                    if u.is_empty() {
                        continue;
                    }
                    flow.inner = true;
                    flow.sub_in |= from.is_some();
                    flow.writes = true;
                    flow.touch.add(depth);
                    flow.write.add(depth);
                    writes += 1;
                    let field = format_ident!("{}_{}", self.m.things[co.owner].name, co.field);
                    let key = &**key;
                    code.push(quote!(if let Some(row) = self.#field.get_mut(#key) { #(#u)* }));
                }
                SV::NoneV => return not_built(at, "an event whose `to` is `None`"),
                _ => return not_built(at, "an event whose `to` is chosen as the program runs"),
            }
        }
        Ok(quote!(#(#code)*))
    }

    /// What the hearers of one event send (each `(hearer, events_out)`), put at the end of the
    /// queue in order, then the queue handled. Where what is sent is chosen at run time (a
    /// `match`), the rest of the queue is handled inside each arm.
    #[allow(clippy::too_many_arguments)]
    fn enqueue_sends(&self, sends: &[(usize, SV<'a>)], mut q: VecDeque<Pending<'a>>, writes: usize, chain: &Rc<Vec<(usize, usize)>>, kind: usize, at: Span, flow: &mut Flow) -> R<TokenStream> {
        for (i, (h, v)) in sends.iter().enumerate() {
            let mut ch = (**chain).clone();
            ch.push((kind, *h));
            let ch = Rc::new(ch);
            match v {
                SV::List(xs) => {
                    for x in xs.iter() {
                        q.push_back(Pending { e: x.clone(), from: Some(*h), chain: ch.clone(), writes_at: writes });
                    }
                }
                SV::NoneV => {}
                SV::Cases(c) => {
                    if c.arms.iter().all(|(_, _, x)| matches!(x, SV::List(l) if l.is_empty())) {
                        continue;
                    }
                    let mut bodies = Vec::new();
                    for (_, _, x) in &c.arms {
                        let mut rest = vec![(*h, x.clone())];
                        rest.extend(sends[i + 1..].iter().cloned());
                        bodies.push(self.enqueue_sends(&rest, q.clone(), writes, chain, kind, at, flow)?);
                    }
                    return Ok(branch(c, bodies));
                }
                _ => return not_built(at, "events sent as a list not known when compiling"),
            }
        }
        self.drain(q, writes, at, flow)
    }

    /// Whether what a sender sends reads what the program keeps (to choose, or in an event's
    /// fields).
    fn reads_kept(&self, v: &SV<'a>, at: Span) -> bool {
        let ts_reads = |ts: &TokenStream| mentions(ts, "self") || mentions(ts, "row");
        match v {
            SV::List(xs) => xs.iter().any(|x| self.reads_kept(x, at)),
            SV::Event(ev) => self.event_fields(ev, at).map(|fs| fs.iter().any(ts_reads)).unwrap_or(true),
            SV::Cases(c) => ts_reads(&c.scrut) || c.arms.iter().any(|(_, g, x)| g.as_ref().is_some_and(ts_reads) || self.reads_kept(x, at)),
            SV::Rust(r) => ts_reads(&r.ts),
            _ => false,
        }
    }

    /// `ev` put at the end of the run-time queue, to `to`: an `In`, as Rust would hand it in.
    fn enqueue(&self, ev: &EventV<'a>, to: TokenStream, at: Span) -> R<TokenStream> {
        if !self.m.kinds[ev.kind].user {
            return not_built(at, format!("the library's `{}` sent inside the program with a run-time queue", self.m.kinds[ev.kind].name));
        }
        let v = format_ident!("{}", camel(self.m.kinds[ev.kind].name));
        let fs = self.event_fields(ev, at)?;
        Ok(quote!(queue.push_back(In::#v { to: #to #(, #fs)* });))
    }

    /// Whether sender `t` answers `e` when it hears it: whether its `handled` (the library's
    /// `Handling`: a `Machine`'s steps, else what it receives) gains a member for it.
    fn answers(&self, t: usize, e: &SV<'a>) -> R<bool> {
        match self.thing_field(t, "handled", sp(), &Moment::Init)? {
            SV::Hist(h) => {
                let m = Moment::Heard { thing: t, event: e.clone(), send: false };
                Ok(h.owner == t && self.member(&h, e, &m)?.is_some())
            }
            SV::List(_) => Ok(false),
            SV::NoneV => Ok(true),
            _ => not_built(sp(), format!("what `{}` answers, not known when compiling", self.m.things[t].name)),
        }
    }

    /// What the senders send at the start: each answers the newest of what it handles when
    /// that is there before any event (a `Machine`'s `Init`), in the log's order.
    fn start(&self) -> R<TokenStream> {
        let mut sends = Vec::new();
        for t in 0..self.m.things.len() {
            if !self.m.things[t].sender {
                continue;
            }
            let SV::Hist(h) = self.thing_field(t, "handled", sp(), &Moment::Init)? else { continue };
            if h.prefix.is_empty() {
                continue;
            }
            sends.push((t, self.thing_field(t, "events_out", sp(), &Moment::Init)?));
        }
        // (`Start` itself is no event of the program's: a kind no event has)
        self.enqueue_sends(&sends, VecDeque::new(), 0, &Rc::new(Vec::new()), usize::MAX, sp(), &mut Flow::default())
    }

    fn note_out(&self, kind: usize, to: Option<usize>, from: Option<usize>, dynamic: bool) {
        let mut outs = self.outs.borrow_mut();
        let from = from.filter(|f| self.m.things[*f].id);
        match outs.iter_mut().find(|o| o.kind == kind) {
            Some(o) => {
                if o.to != to {
                    o.to = None;
                    o.dynamic = true;
                }
                o.dynamic |= dynamic;
                if !o.from.contains(&from) {
                    o.from.push(from);
                }
            }
            None => outs.push(OutV { kind, to, from: vec![from], dynamic }),
        }
    }

    /// The `Id` of a thing the program names.
    fn id_of(&self, v: &SV<'a>) -> TokenStream {
        self.id_enum.set(true);
        let name = match v {
            SV::Thing(t) => self.m.things[*t].name,
            SV::Outside(o) => self.m.outside[*o],
            _ => "",
        };
        let n = format_ident!("{}", camel(name));
        quote!(Id::#n)
    }

    /// An event of `kind` handed in to `target`, its fields bound by name.
    fn handed_in(&self, kind: usize, target: &Target) -> R<SV<'a>> {
        let mut fields = Vec::new();
        for (f, _) in &self.m.kinds[kind].fields {
            let ty = self.kind_field_ty(kind, f, sp())?;
            let fi = format_ident!("__in_{}", f);
            fields.push((f.to_string(), SV::rust(quote!(#fi), ty)));
        }
        let to = match target {
            Target::Thing(t) => SV::Thing(*t),
            Target::Topic(s) => SV::Text(Rc::from(s.as_str())),
            Target::Row(c) => SV::Row(*c, Rc::new(quote!(n))),
        };
        Ok(SV::Event(Rc::new(EventV { kind, fields, to: Some(to) })))
    }

    /// The arms of `handle`, the watches and the states' steps, once.
    fn pass(&self) -> R<Pass> {
        self.in_step.set(false);
        self.fallible_why.borrow_mut().clear();
        let mut arms: Vec<(String, TokenStream, Vec<TokenStream>)> = Vec::new();
        // the arm of each kind handed to each thing, with its code and the fields it reads
        let mut to_thing: Vec<(usize, usize, usize, TokenStream, Vec<String>)> = Vec::new();
        let topics = self.topics()?;
        let mut targets: Vec<Target> = self
            .m
            .things
            .iter()
            .enumerate()
            .filter(|(_, t)| t.id)
            .map(|(i, t)| match t.coll {
                Some(c) => Target::Row(c),
                None => Target::Thing(i),
            })
            .collect();
        targets.extend(topics.iter().map(|s| Target::Topic(s.clone())));
        let kinds: Vec<usize> = (0..self.m.kinds.len()).filter(|k| self.m.kinds[*k].user).collect();
        for target in &targets {
            for &k in &kinds {
                self.befores.borrow_mut().clear();
                let e = self.handed_in(k, target)?;
                // twice: the first finds whether `before` is read while sending
                let _ = self.deliver(&e, None, sp(), &mut Flow::default())?;
                let code = self.deliver(&e, None, sp(), &mut Flow::default())?;
                if code.is_empty() {
                    continue;
                }
                let (code, bound) = bind_inputs(code);
                let v = format_ident!("{}", camel(self.m.kinds[k].name));
                let to_pat = match target {
                    Target::Thing(t) => {
                        let tv = format_ident!("{}", camel(self.m.things[*t].name));
                        quote!(To::#tv)
                    }
                    Target::Topic(_) => quote!(To::Topic(topic)),
                    Target::Row(c) => {
                        let tv = format_ident!("{}", camel(self.m.things[self.m.colls[*c].thing].name));
                        quote!(To::#tv(n))
                    }
                };
                let all = self.m.kinds[k].fields.len();
                let rest = if bound.len() < all { quote!(, ..) } else { quote!() };
                let bound_ids: Vec<Ident> = bound.iter().map(|b| field_ident(b)).collect();
                let pat = quote!(In::#v { to: #to_pat #(, #bound_ids)* #rest });
                let guard = match target {
                    Target::Topic(s) => quote!(if topic == #s),
                    _ => quote!(),
                };
                let key = format!("{code}{guard}");
                let at = match arms.iter_mut().position(|(c, _, _)| *c == key) {
                    Some(i) if guard.is_empty() => {
                        arms[i].2.push(pat);
                        i
                    }
                    _ => {
                        let body = arm_body(code.clone());
                        arms.push((key, quote!(#guard => #body), vec![pat]));
                        arms.len() - 1
                    }
                };
                if let Target::Thing(t) = target {
                    to_thing.push((*t, k, at, code, bound));
                }
            }
        }
        // the watches
        struct W<'a> {
            name: Ident,
            ty: Ty,
            now: TokenStream,
            body: TokenStream,
            uses_old: bool,
            first: SV<'a>,
            ev_first: SV<'a>,
            doc: String,
            flow: Flow,
            /// What its event (and what that causes) changes of what the program keeps.
            written: BTreeSet<String>,
        }
        let mut found: Vec<W<'a>> = Vec::new();
        let mut methods: Vec<TokenStream> = Vec::new();
        for (t, thing) in self.m.things.iter().enumerate() {
            for f in self.field_names(&thing.obj) {
                let Some(d) = self.field_def(&thing.obj, &f) else { continue };
                if !self.is_watch(&d) {
                    continue;
                }
                if thing.coll.is_some() {
                    return not_built(sp(), format!("a watch of things made while running (`{}`)", thing.name));
                }
                let w = self.eval_def(&d, &Moment::Init)?;
                let SV::Obj(wo) = w else { continue };
                let value = self.obj_field(&wo, "value", sp(), &Moment::Now)?;
                let first = self.obj_field(&wo, "value", sp(), &Moment::Init)?;
                let on_change = self.obj_field(&wo, "on_change", sp(), &Moment::Init)?;
                let SV::Kind(kind) = on_change else {
                    return not_built(sp(), format!("the watch `{}.{f}`, whose `on_change` is not a kind of event", thing.name));
                };
                if !thing.id {
                    return Err(Error::new(
                        "E-EVENTS",
                        sp(),
                        format!("the watch `{}.{f}` sends what changed to the thing that declared it, and `{}` has no id: give it `{{ id }}`", thing.name, thing.name),
                    ));
                }
                let ty = self.ty_of_value(&value, sp())?;
                let now = self.to_rust(&value, &ty, sp())?;
                let name = format_ident!("{}_{}", thing.name, f);
                let ev = SV::Event(Rc::new(EventV {
                    kind,
                    fields: self.kind_order(kind, vec![("old".into(), SV::rust(quote!(old), Ty::Opt(Box::new(ty.clone())))), ("new".into(), SV::place(quote!(new), ty.clone()))]),
                    to: Some(SV::Thing(t)),
                }));
                let mut flow = Flow::default();
                self.written.borrow_mut().clear();
                let body = self.deliver(&ev, None, sp(), &mut flow)?;
                let written = std::mem::take(&mut *self.written.borrow_mut());
                // its first look, at the start: from `None` to the value then
                let ev_first = SV::Event(Rc::new(EventV {
                    kind,
                    fields: self.kind_order(kind, vec![("old".into(), SV::NoneV), ("new".into(), first.clone())]),
                    to: Some(SV::Thing(t)),
                }));
                // the same handling as the arm of this kind handed to this thing: written once, a
                // method named for the thing, both calling it
                let body = match to_thing.iter().find(|(x, k, _, code, _)| *x == t && *k == kind && code.to_string() == body.to_string()) {
                    Some((_, _, at, code, bound)) if worth_a_method(code) && !self.queued.get() => {
                        let mname = field_ident(thing.name);
                        let mut params = Vec::new();
                        let mut args = Vec::new();
                        for (fname, _) in &self.m.kinds[kind].fields {
                            if bound.iter().any(|b| b == fname) {
                                let fi = field_ident(fname);
                                let tt = self.ty_tokens(&self.kind_field_ty(kind, fname, sp())?);
                                params.push(quote!(#fi: #tt));
                                args.push(quote!(#fi));
                            }
                        }
                        let me = if written.is_empty() { quote!(&self) } else { quote!(&mut self) };
                        let (op, oa, ow) = if mentions(code, "out") { (quote!(, out: &mut Vec<Out>), quote!(, &mut out), quote!(, out)) } else { (quote!(), quote!(), quote!()) };
                        let doc = format!(" What `{}` does with a `{}`.", thing.name, self.m.kinds[kind].name);
                        let rest = &arms[*at].1;
                        let guard: Vec<TokenTree> = rest.clone().into_iter().take_while(|t| !matches!(t, TokenTree::Punct(p) if p.as_char() == '=')).collect();
                        arms[*at].1 = quote!(#(#guard)* => self.#mname(#(#args),* #oa),);
                        methods.push(quote!(#[doc = #doc] fn #mname(#me #(, #params)* #op) { #code }));
                        quote!(self.#mname(#(#args),* #ow);)
                    }
                    _ => body,
                };
                let uses_old = mentions(&body, "old");
                found.push(W { name, ty, now, body, uses_old, first, ev_first, doc: format!("`{}.{f}`", thing.name), flow, written });
            }
        }
        let queued = self.queued.get();
        // all the watches look before any of their events is handled; each event (and what it
        // causes) is handled before the next watch's, which is the log's order when nothing
        // one causes deeper in the log than something a later one does meets it (reads what
        // it writes, writes what it reads, or is sent out too)
        for (i, a) in found.iter().enumerate() {
            for b in &found[i + 1..] {
                let (x, y) = (&a.flow, &b.flow);
                if !queued && (x.write.deeper_than(&y.touch) || x.touch.deeper_than(&y.write) || x.outs.deeper_than(&y.outs)) {
                    return Err(Error::new(QUEUE, sp(), "a run-time queue"));
                }
            }
        }
        // a watch whose event changes what a watch reads: the watches look again until nothing
        // changes, which ends when no watch's event leads back to itself (else only the limit
        // stops it: a run-time queue)
        let n = found.len();
        let edge = |i: usize, j: usize| found[i].written.iter().any(|k| mentions(&found[j].now, k));
        let again = (0..n).any(|i| (0..n).any(|j| edge(i, j)));
        if again && !queued {
            // a cycle: some watch reaches itself
            let reaches_itself = (0..n).any(|s| {
                let mut seen = vec![false; n];
                let mut stack: Vec<usize> = (0..n).filter(|&j| edge(s, j)).collect();
                while let Some(x) = stack.pop() {
                    if x == s {
                        return true;
                    }
                    if !std::mem::replace(&mut seen[x], true) {
                        stack.extend((0..n).filter(|&j| edge(x, j)));
                    }
                }
                false
            });
            if reaches_itself {
                return Err(Error::new(QUEUE, sp(), "a run-time queue"));
            }
        }
        let arms: Vec<TokenStream> = arms
            .into_iter()
            .map(|(_, rest, pats)| {
                let body = rest;
                quote!(#(#pats)|* #body)
            })
            .collect();
        let start = self.start()?;
        // where every watch's first look is known when compiling (its value then is, and
        // nothing is sent before it), what it remembers is a plain value: its start, and the
        // first look's events are handled by `new`
        let plain = !queued && start.is_empty() && found.iter().all(|w| known(&w.first));
        let mut watches = Vec::new();
        let mut looks = Vec::new();
        let mut watch_fields = Vec::new();
        let mut first_look = Vec::new();
        let mut changes = Vec::new();
        for (i, w) in found.iter().enumerate() {
            let (name, body) = (&w.name, &w.body);
            let tyt = self.ty_tokens(&w.ty);
            let copy = self.is_copy(&w.ty);
            let keep = if copy { quote!(new) } else { quote!(new.clone()) };
            let wv = format_ident!("w{}", i);
            let (cmp, store) = if plain {
                let init = self.to_rust(&w.first, &w.ty, sp())?;
                watch_fields.push((name.clone(), tyt, format!("{}: the value it last saw", w.doc), init));
                first_look.push(self.deliver(&w.ev_first, None, sp(), &mut Flow::default())?);
                let store = if w.uses_old { quote!(let old = Some(::core::mem::replace(&mut self.#name, #keep));) } else { quote!(self.#name = #keep;) };
                (quote!(self.#name != #wv), store)
            } else {
                watch_fields.push((name.clone(), quote!(Option<#tyt>), format!("{}: the value it last saw", w.doc), quote!(None)));
                let cmp = if copy { quote!(self.#name != Some(#wv)) } else { quote!(self.#name.as_ref() != Some(&#wv)) };
                let store = if w.uses_old { quote!(let old = ::core::mem::replace(&mut self.#name, Some(#keep));) } else { quote!(self.#name = Some(#keep);) };
                (cmp, store)
            };
            let now = &w.now;
            looks.push(quote!(let #wv = #now;));
            if queued {
                // every watch looks before any of their events is handled
                watches.push(quote! {
                    if #cmp {
                        let new = #wv;
                        #store
                        changed += 1;
                        #body
                    }
                });
            } else if again {
                let cv = format_ident!("c{}", i);
                changes.push((cv.clone(), cmp));
                watches.push(quote! {
                    if #cv {
                        let new = #wv;
                        #store
                        #body
                    }
                });
            } else {
                watches.push(quote! {
                    let #wv = #now;
                    if #cmp {
                        let new = #wv;
                        #store
                        #body
                    }
                });
            }
        }
        let watches = if watches.is_empty() {
            watches
        } else if queued {
            vec![quote!(#(#looks)* let mut changed = 0; #(#watches)* changed)]
        } else if again {
            // look again until a look changes nothing
            let cs = changes.iter().map(|(c, cmp)| quote!(let #c = #cmp;));
            let none = changes.iter().map(|(c, _)| quote!(!#c));
            vec![quote!(loop { #(#looks)* #(#cs)* if #(#none)&&* { return; } #(#watches)* })]
        } else {
            watches
        };
        // (the first look's code runs in `new`, on the app being made; then the watches look
        // again when its events changed what they read)
        let first_look = as_app(quote!(#(#first_look)*));
        // the states' steps
        let mut steps = Vec::new();
        let ns = self.states.borrow().len();
        for s in 0..ns {
            steps.push(self.state_items(s)?);
        }
        Ok(Pass { arms, watches, watch_fields, steps, start, first_look, plain, again, methods })
    }

    fn is_watch(&self, d: &FDef<'a>) -> bool {
        let FDef::Expr { expr, env, .. } = d else { return false };
        let mut lits = Vec::new();
        self.m.literals(expr, env_is_lib(env), &mut lits, 0);
        lits.iter().any(|(l, _, _)| key(l) == self.m.watch)
    }

    /// A state's type, its `INIT` and its `step`.
    /// One step of a state whose fields are taken apart from one value (`{ p, smooth }: match
    /// event { … }`): that value worked out once, each arm the state's struct, and a field the
    /// arm's other fields read a `let` before it.
    fn step_whole(&self, s: usize, obj: &Rc<Obj<'a>>, fields: &[(String, Ty)], ty_name: &Ident, m: &Moment<'a>) -> R<Option<TokenStream>> {
        let mut expr = None;
        let counter = |f: &str| f == "steps" && self.field_def(obj, f).and_then(|d| d.piece().map(|p| p.lib)).unwrap_or(false);
        for (f, _) in fields {
            if counter(f) {
                continue;
            }
            match self.field_def(obj, f) {
                Some(FDef::Part { expr: x, env, .. }) if expr.as_ref().is_none_or(|(y, _): &(&ast::Expr, Env<'a>)| key(y) == key(x)) => expr = Some((x, env)),
                _ => return Ok(None),
            }
        }
        let Some((expr, env)) = expr else { return Ok(None) };
        let v = self.eval(expr, &env, m)?;
        fn arm<'a>(l: &Lowering<'a>, v: &SV<'a>, s: usize, fields: &[(String, Ty)], ty_name: &Ident, expr: &ast::Expr, m: &Moment<'a>) -> R<TokenStream> {
            let me = |x: &SV<'a>| arm(l, x, s, fields, ty_name, expr, m);
            if let SV::Cases(c) = v {
                return l.cases(c, me);
            }
            let SV::Obj(o) = v else { return l.to_rust(v, &Ty::State(s), expr.span) };
            let Some(last) = o.pieces.last() else { return l.to_rust(v, &Ty::State(s), expr.span) };
            // what this arm reads of the value before that it does not keep: its own `let`s
            let mark = l.step_lets.borrow().len();
            // the fields the others read, in the order written: a `let` each
            let written: Vec<(&str, &ast::Expr)> = last
                .entries
                .iter()
                .filter_map(|en| match en {
                    ast::Entry::Statement(st) => st.left.as_name().map(|n| (n.name.as_str(), &st.right)),
                    _ => None,
                })
                .collect();
            let mut given = o.given.clone();
            let mut lets = Vec::new();
            for (f, _) in &written {
                let read = written.iter().any(|(g, x)| g != f && {
                    let mut found = false;
                    x.each(&mut |e| found |= matches!(&e.kind, ast::ExprKind::Name(n) if n.name == *f));
                    found
                });
                let Some((_, ty)) = fields.iter().find(|(n, _)| n == f) else { continue };
                if read {
                    let cur = Rc::new(Obj { pieces: o.pieces.clone(), thing: StdCell::new(None), given: given.clone() });
                    let x = l.obj_field(&cur, f, expr.span, m)?;
                    let ts = l.to_rust(&x, ty, expr.span)?;
                    let fi = field_ident(f);
                    lets.push(quote!(let #fi = #ts;));
                    given.push((f.to_string(), SV::rust(quote!(#fi), ty.clone())));
                }
            }
            let cur = Rc::new(Obj { pieces: o.pieces.clone(), thing: StdCell::new(None), given });
            let mut fs = Vec::new();
            for (f, ty) in fields {
                // (the count of steps is set after the step)
                if f == "steps" && !l.has_field(o, f) {
                    fs.push(quote!(steps: self.steps));
                    continue;
                }
                let x = l.obj_field(&cur, f, expr.span, m)?;
                let ts = l.to_rust_in(&x, ty, m, expr.span)?;
                let fi = field_ident(f);
                fs.push(if ts.to_string() == fi.to_string() { quote!(#fi) } else { quote!(#fi: #ts) });
            }
            let own: Vec<TokenStream> = l.step_lets.borrow_mut().split_off(mark).into_iter().map(|(n, ts)| quote!(let #n = #ts;)).collect();
            let lets: Vec<TokenStream> = own.into_iter().chain(lets).collect();
            Ok(if lets.is_empty() { quote!(#ty_name { #(#fs),* }) } else { quote!({ #(#lets)* #ty_name { #(#fs),* } }) })
        }
        Ok(Some(arm(self, &v, s, fields, ty_name, expr, m)?))
    }

    /// One step of a state of several fields as changes in place (`mut self`), where each
    /// arm's new value of each field is the value before (nothing), that list grown at its
    /// end (`push`), kept by a test (`retain`) or changed member by member (`for one in &mut
    /// …`), or any value that does not read it; and no field is read after an earlier one in
    /// the arm changed. Else `None`: the step makes a new value.
    fn step_in_place(&self, obj: &Rc<Obj<'a>>, fields: &[(String, Ty)], m: &Moment<'a>) -> R<Option<TokenStream>> {
        let counter = |f: &str| f == "steps" && self.field_def(obj, f).and_then(|d| d.piece().map(|p| p.lib)).unwrap_or(false);
        let mut expr = None;
        for (f, _) in fields {
            if counter(f) {
                continue;
            }
            match self.field_def(obj, f) {
                Some(FDef::Part { expr: x, env, .. }) if expr.as_ref().is_none_or(|(y, _): &(&ast::Expr, Env<'a>)| key(y) == key(x)) => expr = Some((x, env)),
                _ => return Ok(None),
            }
        }
        let Some((expr, env)) = expr else { return Ok(None) };
        let kept: Vec<(String, Ty)> = fields.iter().filter(|(f, _)| !counter(f)).cloned().collect();
        let v = self.eval(expr, &env, m)?;
        self.arm_in_place(&v, &kept, expr.span, m)
    }

    fn arm_in_place(&self, v: &SV<'a>, fields: &[(String, Ty)], at: Span, m: &Moment<'a>) -> R<Option<TokenStream>> {
        match v {
            SV::Cases(c) => {
                let mut bodies = Vec::new();
                for (_, _, x) in &c.arms {
                    let Some(b) = self.arm_in_place(x, fields, at, m)? else { return Ok(None) };
                    bodies.push(b);
                }
                Ok(Some(branch(c, bodies)))
            }
            SV::State(st) if st.over.is_empty() => Ok(Some(quote!())),
            SV::Obj(o) => {
                let mark = self.step_lets.borrow().len();
                let mut stmts = Vec::new();
                let mut changed: Vec<String> = Vec::new();
                for (f, ty) in fields {
                    let x = self.obj_field(o, f, at, m)?;
                    let fi = field_ident(f);
                    let place = quote!(self.#fi);
                    let Some(st) = self.field_in_place(&x, &place, ty, m, at)? else { return Ok(None) };
                    let text = st.to_string();
                    if changed.iter().any(|c| text.contains(c.as_str())) {
                        return Ok(None);
                    }
                    if !st.is_empty() {
                        changed.push(place.to_string());
                    }
                    stmts.push(st);
                }
                let lets: Vec<TokenStream> = self.step_lets.borrow_mut().split_off(mark).into_iter().map(|(n, ts)| quote!(let #n = #ts;)).collect();
                Ok(Some(quote!(#(#lets)* #(#stmts)*)))
            }
            _ => Ok(None),
        }
    }

    /// The new value `x` of the field at `place` as statements changing it in place.
    fn field_in_place(&self, x: &SV<'a>, place: &TokenStream, ty: &Ty, m: &Moment<'a>, at: Span) -> R<Option<TokenStream>> {
        let p = place.to_string();
        match x {
            SV::Rust(r) if r.ts.to_string() == p => Ok(Some(quote!())),
            SV::Rust(r) if matches!(r.shape.as_deref(), Some(Shape::Grown { base, .. }) if *base == p) => {
                let Some(Shape::Grown { then, .. }) = r.shape.as_deref() else { unreachable!() };
                Ok(Some(quote!(#(#place.#then;)*)))
            }
            SV::Iter(it) if it.src.to_string() == p && it.owned && it.in_place.len() == it.steps.len() && it.in_place.iter().all(Option::is_some) => {
                let mut out = Vec::new();
                for ((map, _), ip) in it.steps.iter().zip(&it.in_place) {
                    let (n, b) = ip.as_ref().unwrap();
                    if !*map {
                        out.push(quote!(#place.retain(|#n| #b);));
                    } else if !b.is_empty() {
                        out.push(quote!(for #n in &mut #place { #b }));
                    }
                }
                Ok(Some(quote!(#(#out)*)))
            }
            SV::Cases(c) => {
                let mut bodies = Vec::new();
                for (_, _, y) in &c.arms {
                    let Some(b) = self.field_in_place(y, place, ty, m, at)? else { return Ok(None) };
                    bodies.push(b);
                }
                Ok(Some(branch(c, bodies)))
            }
            // any other value, where it does not read the field (which it would move)
            other => {
                let ts = self.to_rust_in(other, ty, m, at)?;
                if ts.to_string().contains(p.as_str()) {
                    return Ok(None);
                }
                Ok(Some(quote!(#place = #ts;)))
            }
        }
    }

    /// A value chosen at run time, each arm's value written by `body`: a `match`, or an `if`
    /// when the arms only test conditions (`_ if c => a, _ => b`).
    fn cases(&self, c: &Cases<'a>, mut body: impl FnMut(&SV<'a>) -> R<TokenStream>) -> R<TokenStream> {
        let guards_only = c.arms.iter().all(|(p, _, _)| p.to_string() == "_") && c.arms.last().is_some_and(|(_, g, _)| g.is_none());
        if guards_only && c.arms.len() > 1 {
            // a body that is a block already is not put in another
            let block = |ts: TokenStream| {
                let mut it = ts.clone().into_iter();
                match (it.next(), it.next()) {
                    (Some(TokenTree::Group(g)), None) if g.delimiter() == proc_macro2::Delimiter::Brace => ts,
                    _ => quote!({ #ts }),
                }
            };
            let mut out = block(body(&c.arms.last().unwrap().2)?);
            for (_, g, x) in c.arms[..c.arms.len() - 1].iter().rev() {
                let a = block(body(x)?);
                let g = g.as_ref().unwrap();
                out = quote!({ if #g #a else #out });
            }
            let inner: TokenStream = match out.clone().into_iter().next() {
                Some(TokenTree::Group(g)) => g.stream(),
                _ => out,
            };
            return Ok(inner);
        }
        let mut arms = Vec::new();
        for (p, g, x) in &c.arms {
            let b = body(x)?;
            let g = g.as_ref().map(|g| quote!(if #g));
            arms.push(quote!(#p #g => #b,));
        }
        let scrut = &c.scrut;
        Ok(quote!(match #scrut { #(#arms)* }))
    }

    fn state_items(&self, s: usize) -> R<TokenStream> {
        let (t0, fields, ty_name, event_name, kinds) = {
            let states = self.states.borrow();
            let st = &states[s];
            (st.things[0], st.fields.clone(), st.ty_name.clone(), st.event_name.clone(), st.kinds.clone())
        };
        let obj = self.m.things[t0].obj.clone();
        self.fallible.set(false);
        let params = self.states.borrow()[s].params();
        // stepping on one kind: that kind's fields, each a parameter (lent where it is not
        // `Copy`); else one `enum` of the kinds
        let (ev, decls) = if params {
            let k = kinds[0];
            let mut evf = Vec::new();
            let mut decls = Vec::new();
            for (f, _) in &self.m.kinds[k].fields {
                let ty = self.kind_field_ty(k, f, sp())?;
                let fi = field_ident(f);
                let tt = self.ty_tokens(&ty);
                if self.is_copy(&ty) {
                    decls.push(quote!(#fi: #tt));
                    evf.push((f.to_string(), SV::rust(quote!(#fi), ty)));
                } else {
                    decls.push(if ty == Ty::Str { quote!(#fi: &str) } else { quote!(#fi: &#tt) });
                    evf.push((f.to_string(), SV::place(quote!(#fi), ty)));
                }
            }
            (SV::Event(Rc::new(EventV { kind: k, fields: evf, to: None })), decls)
        } else {
            (SV::rust(quote!(event), Ty::Steps(s)), vec![quote!(event: #event_name)])
        };
        // a step of one field that is no method is given the value before by the field's name
        if fields.len() == 1 && !kinds.iter().any(|k| self.m.kinds[*k].fields.iter().any(|(f, _)| *f == fields[0].0)) {
            self.states.borrow_mut()[s].before_name = field_ident(&fields[0].0);
        }
        let m = Moment::Step { state: s, event: ev };
        self.step_lets.borrow_mut().clear();
        // the start, and one step
        let mut init = Vec::new();
        let mut next = Vec::new();
        // the count of the steps taken, kept where a step reads it (`steps.len`)
        let counts = fields.iter().any(|(f, _)| f == "steps") && self.field_def(&obj, "steps").and_then(|d| d.piece().map(|p| p.lib)).unwrap_or(false);
        for (f, ty) in &fields {
            if counts && f == "steps" {
                let start = self.states.borrow()[s].hist.prefix.len();
                init.push(Literal::usize_unsuffixed(start).into_token_stream());
                next.push(quote!(self.steps));
                continue;
            }
            let Some(d) = self.field_def(&obj, f) else { return not_built(sp(), format!("the state's field `{f}`")) };
            let v0 = self.eval_def(&d, &Moment::Init)?;
            if std::env::var_os("GRAPH_APP_DEBUG").is_some() {
                eprintln!("state {f}: init {} ty {:?}", describe(&v0), ty);
            }
            init.push(self.to_rust(&v0, ty, sp())?);
            self.in_step.set(true);
            let v = self.eval_def(&d, &m)?;
            next.push(self.to_rust_in(&v, ty, &m, sp())?);
            // the whole numbers it can be: its start's and its step's from what it was
            if let (Some((a, b)), Some((c, e))) = (self.range(&v0), self.range(&v)) {
                let mut states = self.states.borrow_mut();
                let rs = &mut states[s].ranges;
                let (lo, hi) = (a.min(c), b.max(e));
                match rs.iter_mut().find(|(n, _, _)| n == f) {
                    Some((_, r, grew)) if (lo, hi) != *r && (lo < r.0 || hi > r.1) => {
                        *grew += 1;
                        // (still growing: what its type holds)
                        *r = if *grew > 3 { self.range(&SV::rust(quote!(__type_range), ty.clone())).unwrap_or((lo.min(r.0), hi.max(r.1))) } else { (lo.min(r.0), hi.max(r.1)) };
                    }
                    Some(_) => {}
                    None => rs.push((f.clone(), (lo, hi), 0)),
                }
            }
            // every thing of the state steps the same way
            for &t in &self.states.borrow()[s].things[1..] {
                let o = self.m.things[t].obj.clone();
                if let Some(d2) = self.field_def(&o, f) {
                    let v2 = self.eval_def(&d2, &m)?;
                    if self.to_rust(&v2, ty, sp())?.to_string() != next.last().unwrap().to_string() {
                        return not_built(sp(), format!("things of one definition whose steps differ (`{}`)", self.m.things[t].name));
                    }
                }
            }
        }
        self.in_step.set(true);
        // (what the fields one by one read of the value before; each arm's own below)
        let field_lets = std::mem::take(&mut *self.step_lets.borrow_mut());
        // a state holding a list: its step changes it in place where each arm says how
        let in_place = if fields.len() > 1 && !fields.iter().all(|(_, t)| self.is_copy(t)) { self.step_in_place(&obj, &fields, &m)? } else { None };
        let whole = if in_place.is_none() && fields.len() > 1 { self.step_whole(s, &obj, &fields, &ty_name, &m)? } else { None };
        if in_place.is_none() && whole.is_none() {
            *self.step_lets.borrow_mut() = field_lets;
        }
        self.in_step.set(false);
        let variants: Vec<TokenStream> = kinds
            .iter()
            .map(|k| {
                let v = format_ident!("{}", camel(self.m.kinds[*k].name));
                let fs: Vec<TokenStream> = self.m.kinds[*k]
                    .fields
                    .iter()
                    .map(|(f, _)| {
                        let ty = self.kind_field_ty(*k, f, sp()).map(|t| self.ty_tokens(&t)).unwrap_or(quote!(()));
                        let fi = field_ident(f);
                        quote!(#fi: #ty)
                    })
                    .collect();
                if fs.is_empty() { quote!(#v) } else { quote!(#v { #(#fs),* }) }
            })
            .collect();
        let copy_ev = kinds.iter().all(|k| self.m.kinds[*k].fields.iter().all(|(f, _)| self.kind_field_ty(*k, f, sp()).is_ok_and(|t| self.is_copy(&t))));
        let ev_derive = if copy_ev { quote!(#[derive(Clone, Copy, Debug, PartialEq)]) } else { quote!(#[derive(Clone, Debug, PartialEq)]) };
        let def = self.states.borrow()[s].def.clone();
        let doc_ev = format!(" The kinds a `{def}` steps on.");
        let fields_copy = fields.iter().all(|(_, t)| self.is_copy(t));
        let all_copy = fields_copy && copy_ev;
        let fallible = self.fallible.get();
        let hosted = self.states.borrow()[s].hosted();
        let cnst = if all_copy && !fallible { quote!(const) } else { quote!() };
        let (ty_item, init_v, next_v) = if fields.len() == 1 {
            (quote!(), init.remove(0), next.remove(0))
        } else {
            let fs: Vec<TokenStream> = fields
                .iter()
                .map(|(f, t)| {
                    let fi = field_ident(f);
                    let tt = self.ty_tokens(t);
                    quote!(pub #fi: #tt)
                })
                .collect();
            let names: Vec<Ident> = fields.iter().map(|(f, _)| field_ident(f)).collect();
            let derive = if fields.iter().all(|(_, t)| self.is_copy(t)) {
                quote!(#[derive(Clone, Copy, Debug, PartialEq)])
            } else if fields.iter().all(|(_, t)| self.has_default(t)) {
                // (moved into its step: `take` leaves its default)
                quote!(#[derive(Clone, Debug, Default, PartialEq)])
            } else {
                quote!(#[derive(Clone, Debug, PartialEq)])
            };
            let doc = format!(" What a `{def}` keeps.");
            (
                quote!(#[doc = #doc] #derive pub struct #ty_name { #(#fs),* }),
                quote!(#ty_name { #(#names: #init),* }),
                whole.unwrap_or_else(|| quote!(#ty_name { #(#names: #next),* })),
            )
        };
        // what the step reads of the value before that it does not keep, worked out first; the
        // count of steps, one more
        let lets: Vec<TokenStream> = self.step_lets.borrow_mut().drain(..).map(|(n, ts)| quote!(let #n = #ts;)).collect();
        let next_v = if let Some(body) = &in_place {
            let count = if counts { quote!(self.steps += 1; let steps = self.steps;) } else { quote!() };
            quote!({ #(#lets)* #count #body self })
        } else if counts {
            quote!({ #(#lets)* let steps = self.steps + 1; let mut next = #next_v; next.steps = steps; next })
        } else if lets.is_empty() {
            next_v
        } else {
            quote!({ #(#lets)* #next_v })
        };
        let host = if fields.len() == 1 { self.ty_tokens(&fields[0].1) } else { quote!(#ty_name) };
        let me = if hosted { quote!(Self) } else { host.clone() };
        let (ret, next_v) = if fallible { (quote!(Option<#me>), quote!(Some(#next_v))) } else { (me, next_v) };
        {
            let mut states = self.states.borrow_mut();
            states[s].fallible = fallible;
            states[s].init = if fields_copy && hosted { None } else { Some(init_v.clone()) };
        }
        let doc_step = if params { " One step: the value after the event, from the value before it." } else { " One step: the value after `event`, from the value before it." };
        let before_name = self.states.borrow()[s].before_name.clone();
        let me_param = if in_place.is_some() { quote!(mut self) } else { quote!(self) };
        let items = if hosted {
            let init_item = if fields_copy {
                quote!(#[doc = " The start: `Init`'s arm."] pub const INIT: Self = #init_v;)
            } else {
                quote!()
            };
            quote! {
                impl #host {
                    #init_item
                    #[doc = #doc_step]
                    #[must_use]
                    pub #cnst fn step(#me_param, #(#decls),*) -> #ret {
                        #next_v
                    }
                }
            }
        } else {
            let f = self.states.borrow()[s].step_fn();
            let doc = format!(" One step of a `{def}`: the value after `event`, from the value before it.");
            quote! {
                #[doc = #doc]
                #[must_use]
                pub #cnst fn #f(#before_name: #host, #(#decls),*) -> #ret {
                    #next_v
                }
            }
        };
        let ev_item = if params { quote!() } else { quote!(#[doc = #doc_ev] #ev_derive pub enum #event_name { #(#variants),* }) };
        Ok(quote! {
            #ev_item

            #ty_item

            #items
        })
    }

    /// The things made while running: in a field of a thing (or a field of a struct there), a
    /// list grown from a history (`[… for n in 0..h.len]`) whose member holds a thing that
    /// receives or sends. One is found per place its id is written, however many lists show
    /// it.
    fn discover(&self) -> R<Vec<Found<'a>>> {
        let mut out: Vec<Found<'a>> = Vec::new();
        let mut seen: Vec<usize> = Vec::new();
        for t in 0..self.m.things.len() {
            let obj = self.m.things[t].obj.clone();
            for f in self.field_names(&obj) {
                let Some(d) = self.field_def(&obj, &f) else { continue };
                if d.piece().is_some_and(|p| p.lib) || matches!(f.as_str(), "events_in" | "events_out" | "listens_to" | "id") || self.is_watch(&d) {
                    continue;
                }
                let Ok(v) = self.eval_def(&d, &Moment::Init) else { continue };
                self.discover_in(t, &f, &v, 0, &mut seen, &mut out);
            }
        }
        Ok(out)
    }

    fn discover_in(&self, owner: usize, field: &str, v: &SV<'a>, depth: usize, seen: &mut Vec<usize>, out: &mut Vec<Found<'a>>) {
        if depth > 3 {
            return;
        }
        match v {
            SV::Obj(o) => {
                for f in self.field_names(o) {
                    if let Ok(x) = self.obj_field(o, &f, sp(), &Moment::Init) {
                        self.discover_in(owner, field, &x, depth + 1, seen, out);
                    }
                }
            }
            SV::Hist(h) => {
                let Some(Stage::At { name, body, env, base, owner: ho }) = h.stages.last() else { return };
                let at = SV::At(Rc::new(AtV { base: *base, owner: *ho, member: SV::Made, newest_of: None }));
                let Ok(member) = self.eval(body, &env.locals(vec![(name.to_string(), at)]), &Moment::Init) else { return };
                let found = match &member {
                    SV::Obj(o) => Some((Vec::new(), o.clone())),
                    SV::List(xs) => xs.iter().enumerate().find_map(|(i, x)| match x {
                        SV::Obj(o) if self.live_obj(o) => Some((vec![i], o.clone())),
                        _ => None,
                    }),
                    _ => None,
                };
                let Some((path, o)) = found else { return };
                if !self.live_obj(&o) {
                    return;
                }
                // one per place its id is written
                let Some(id_lit) = o.pieces.iter().find(|p| own_id(p.lit)).map(|p| key(p.lit)) else { return };
                if seen.contains(&id_lit) {
                    return;
                }
                seen.push(id_lit);
                let def = o.pieces.iter().rev().find_map(|p| if p.lib { None } else { p.origin }).unwrap_or(field).to_string();
                out.push(Found { owner, field: field.to_string(), def, hist: h.clone(), path, obj: o });
            }
            _ => {}
        }
    }

    /// Whether a struct value receives or sends.
    fn live_obj(&self, o: &Obj<'a>) -> bool {
        o.pieces.iter().any(|p| key(p.lit) == self.m.receiver || key(p.lit) == self.m.sender)
    }

    /// Every field of every thing that reads its history, kept (what the thing is).
    fn keep_all(&self) {
        for t in 0..self.m.things.len() {
            let obj = self.m.things[t].obj.clone();
            for f in self.field_names(&obj) {
                let Some(d) = self.field_def(&obj, &f) else { continue };
                // the runtime's fields, and the library's own
                if d.piece().is_some_and(|p| p.lib) || matches!(f.as_str(), "events_in" | "events_out" | "listens_to" | "id") || self.is_watch(&d) {
                    continue;
                }
                let before = self.kept.borrow().len();
                match self.thing_field(t, &f, sp(), &Moment::Now) {
                    Ok(SV::Hist(h)) => {
                        // a list made from the history: kept when its members are not events
                        // (a list of things made while running is the things themselves)
                        if h.stages.iter().any(|s| matches!(s, Stage::At { .. })) {
                            continue;
                        }
                        let Some(x) = h.prefix.first().cloned().or_else(|| self.sample(&h)) else { continue };
                        if matches!(x, SV::Event(_)) {
                            continue;
                        }
                        let Ok(elem) = self.ty_of_value(&x, sp()) else { continue };
                        let hh = h.clone();
                        let _ = self.keep_form(&h, &f, move || What::List(hh), Ty::Vec(Box::new(elem)), SV::list(Vec::new()), sp());
                    }
                    Ok(_) => {}
                    Err(e) => {
                        if std::env::var_os("GRAPH_APP_DEBUG").is_some() {
                            eprintln!("keep_all {}.{f}: {}", self.m.things[t].name, e.message);
                        }
                        self.kept.borrow_mut().truncate(before)
                    }
                }
            }
        }
    }

    /// A member of a history, from its first kind.
    fn sample(&self, h: &Hist<'a>) -> Option<SV<'a>> {
        for k in 0..self.m.kinds.len() {
            // an event of the kind, its fields not known
            let fields = self.m.kinds[k].fields.iter().map(|(f, _)| (f.to_string(), SV::Unknown("a probe"))).collect();
            let e = SV::Event(Rc::new(EventV { kind: k, fields, to: None }));
            if let Ok(Some(v)) = self.member(h, &e, &Moment::Init) {
                return Some(v);
            }
        }
        None
    }

    fn write(&self) -> R<TokenStream> {
        self.keep_all();
        if std::env::var_os("GRAPH_APP_DEBUG").is_some() {
            for c in self.kept.borrow().iter() {
                eprintln!("kept {} of {}: {:?}", c.name, self.m.things[c.thing].name, c.ty);
            }
        }
        // until nothing new is kept; with a run-time queue where inline is not the log's order
        let run = || match self.pass() {
            Err(e) if e.code == QUEUE && !self.queued.get() => {
                self.queued.set(true);
                self.pass()
            }
            r => r,
        };
        let mut pass = run()?;
        let shape = |l: &Lowering<'a>| {
            (
                l.kept.borrow().len(),
                l.states.borrow().iter().map(|s| s.fields.len() + 100 * usize::from(s.fallible)).sum::<usize>(),
                l.states.borrow().iter().map(|s| s.ranges.clone()).collect::<Vec<_>>(),
                l.outs.borrow().iter().map(|o| (o.kind, o.to, o.dynamic, o.from.len())).collect::<Vec<_>>(),
            )
        };
        for _ in 0..8 {
            let before = shape(self);
            pass = run()?;
            if before == shape(self) {
                break;
            }
        }
        let things = &self.m.things;
        // To
        let mut to_vs: Vec<TokenStream> = things
            .iter()
            .filter(|t| t.id)
            .map(|t| {
                let v = format_ident!("{}", camel(t.name));
                match t.coll {
                    Some(c) => {
                        let co = &self.m.colls[c];
                        let doc = format!(" `{}.{}`: the one made with key `n`", things[co.owner].name, co.field);
                        quote!(#[doc = #doc] #v(usize))
                    }
                    None => {
                        let doc = format!(" `{}`", t.name);
                        quote!(#[doc = #doc] #v)
                    }
                }
            })
            .collect();
        to_vs.push(quote!(#[doc = " A channel."] Topic(String)));
        // In
        let mut in_vs = Vec::new();
        for (k, kd) in self.m.kinds.iter().enumerate() {
            if !kd.user {
                continue;
            }
            let v = format_ident!("{}", camel(kd.name));
            let mut fs = vec![quote!(to: To)];
            for (f, _) in &kd.fields {
                let ty = self.kind_field_ty(k, f, sp())?;
                let tt = self.ty_tokens(&ty);
                let fi = field_ident(f);
                fs.push(quote!(#fi: #tt));
            }
            in_vs.push(quote!(#v { #(#fs),* }));
        }
        // Out
        let mut out_vs = Vec::new();
        let mut from_arms = Vec::new();
        let outs = self.outs.borrow();
        let all_from = !outs.is_empty() && outs.iter().all(|o| o.from.len() == 1 && o.from[0].is_some());
        for o in outs.iter() {
            let kd = &self.m.kinds[o.kind];
            let v = format_ident!("{}", camel(kd.name));
            let mut fs = Vec::new();
            if o.dynamic {
                self.id_enum.set(true);
                fs.push(quote!(to: Id));
            }
            for (f, _) in &kd.fields {
                let ty = self.kind_field_ty(o.kind, f, sp())?;
                let tt = self.ty_tokens(&ty);
                let fi = field_ident(f);
                fs.push(quote!(#fi: #tt));
            }
            let doc = match o.to {
                Some(x) => format!(" `{}`, to `{}`.", kd.name, self.m.outside[x]),
                None => format!(" `{}`.", kd.name),
            };
            let pat = if fs.is_empty() { quote!(Out::#v) } else { quote!(Out::#v { .. }) };
            out_vs.push(if fs.is_empty() { quote!(#[doc = #doc] #v) } else { quote!(#[doc = #doc] #v { #(#fs),* }) });
            if all_from {
                let f = o.from[0].unwrap();
                let tv = format_ident!("{}", camel(things[f].name));
                from_arms.push((pat, quote!(To::#tv)));
            }
        }
        drop(outs);
        let from_fn = if all_from {
            let pats: Vec<TokenStream> = from_arms.iter().map(|(p, t)| quote!(#p => #t,)).collect();
            quote! {
                impl Out {
                    /// Who sent it: where an answer goes.
                    #[must_use]
                    pub const fn from(&self) -> To {
                        match self { #(#pats)* }
                    }
                }
            }
        } else {
            quote!()
        };
        // kinds used as types
        let mut type_items = Vec::new();
        for &k in self.event_types.borrow().iter() {
            let kd = &self.m.kinds[k];
            let n = format_ident!("{}", camel(kd.name));
            let mut fs = Vec::new();
            for (f, _) in &kd.fields {
                let ty = self.kind_field_ty(k, f, sp())?;
                let tt = self.ty_tokens(&ty);
                let fi = field_ident(f);
                fs.push(quote!(pub #fi: #tt));
            }
            let doc = format!(" `{}`, as a value.", kd.name);
            type_items.push(quote!(#[doc = #doc] #[derive(Clone, Debug, PartialEq)] pub struct #n { #(#fs),* }));
        }
        // the enums of ids
        let mut enum_items = Vec::new();
        for en in self.enums.borrow().iter() {
            let n = &en.name;
            let vs: Vec<Ident> = en.tags.iter().map(|t| format_ident!("{}", self.m.tags[*t])).collect();
            let doc = format!(" {}", en.tags.iter().map(|t| format!("`{}`", self.m.tags[*t])).collect::<Vec<_>>().join(" | "));
            enum_items.push(quote!(#[doc = #doc] #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum #n { #(#vs),* }));
        }
        for pd in self.plains.borrow().iter() {
            let n = &pd.name;
            let fs: Vec<TokenStream> = pd.fields.iter().map(|(f, t)| {
                let fi = field_ident(f);
                let tt = self.ty_tokens(t);
                quote!(pub #fi: #tt)
            }).collect();
            let copy = pd.fields.iter().all(|(_, t)| self.is_copy(t));
            let derive = if copy { quote!(#[derive(Clone, Copy, Debug, PartialEq)]) } else { quote!(#[derive(Clone, Debug, PartialEq)]) };
            let doc = format!(" `{n}`.");
            enum_items.push(quote!(#[doc = #doc] #derive pub struct #n { #(#fs),* }));
        }
        for te in self.texts.borrow().iter() {
            let n = &te.name;
            let vs: Vec<Ident> = te.texts.iter().map(|t| format_ident!("{}", camel(t))).collect();
            let ts = &te.texts;
            let doc = format!(" `{n}`: one of {}.", te.texts.iter().map(|t| format!("`\"{t}\"`")).collect::<Vec<_>>().join(", "));
            enum_items.push(quote! {
                #[doc = #doc]
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub enum #n { #(#vs),* }
                impl #n {
                    /// The text it is.
                    #[must_use]
                    pub const fn as_str(self) -> &'static str {
                        match self { #(#n::#vs => #ts),* }
                    }
                }
            });
        }
        if self.id_enum.get() {
            let mut vs: Vec<TokenStream> = Vec::new();
            for t in self.m.things.iter().filter(|t| t.id && t.coll.is_none()) {
                let v = format_ident!("{}", camel(t.name));
                vs.push(quote!(#v));
            }
            // the things outside the program writes (`client: Entity: { id }`); kinds are no ids
            // of things
            for o in &self.m.outside {
                if self.m.user.contains_key(o) {
                    let v = format_ident!("{}", camel(o));
                    vs.push(quote!(#v));
                }
            }
            vs.push(quote!(#[doc = " One the host made while running (a connection, a tab): its own number for it."] Host(u64)));
            enum_items.push(quote!(#[doc = " An id: of a thing the program names, or of one the host made."] #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum Id { #(#vs),* }));
        }
        if self.kind_enum.get() {
            let vs: Vec<Ident> = self.m.kinds.iter().filter(|k| k.user).map(|k| format_ident!("{}", camel(k.name))).collect();
            enum_items.push(quote!(#[doc = " The kinds of event: what `e.id` is."] #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum Kind { #(#vs),* }));
        }
        // the stores of lists the program gives none
        for (n, elem, max) in self.default_stores.borrow().iter() {
            let name = format_ident!("{}", n);
            let len = format_ident!("{}_LEN", crate::upper_snake(n));
            let et = self.ty_tokens(elem);
            let max = Literal::usize_unsuffixed(*max as usize);
            let doc = format!(" `{n}`: a pool of as many as it holds at most.");
            let ldoc = format!(" The most members `{n}` holds.");
            enum_items.push(quote!(#[doc = #doc] pub type #name = ::graph_std::PoolVec<#et, #len>; #[doc = #ldoc] pub const #len: usize = #max;));
        }
        // App
        let mut fields = Vec::new();
        let mut inits = Vec::new();
        // what each thing made while running keeps: a struct per collection
        let mut row_items = Vec::new();
        for (ci, co) in self.m.colls.iter().enumerate() {
            let n = format_ident!("{}", camel(&co.def));
            let mut fs = Vec::new();
            let mut copy = true;
            for c in self.kept.borrow().iter().filter(|c| c.thing == co.thing) {
                let fname = &c.name;
                let ty = self.ty_tokens(&c.ty);
                copy &= self.is_copy(&c.ty);
                let doc = format!(" {}", c.doc);
                fs.push(quote!(#[doc = #doc] pub #fname: #ty));
            }
            let _ = ci;
            let derive = if copy { quote!(#[derive(Clone, Copy, Debug, PartialEq)]) } else { quote!(#[derive(Clone, Debug, PartialEq)]) };
            let doc = format!(" A `{}`: what it keeps.", co.def);
            row_items.push(quote!(#[doc = #doc] #derive pub struct #n { #(#fs),* }));
        }
        for c in self.kept.borrow().iter() {
            if self.m.things[c.thing].coll.is_some() {
                continue;
            }
            let n = &c.name;
            let ty = match &c.what {
                What::State(s) => {
                    let st = &self.states.borrow()[*s];
                    if st.fields.len() == 1 { self.ty_tokens(&st.fields[0].1) } else { let n = &st.ty_name; quote!(#n) }
                }
                _ => self.ty_tokens(&c.ty),
            };
            let doc = format!(" {}", c.doc);
            fields.push(quote!(#[doc = #doc] #n: #ty));
            let init = match &c.what {
                What::State(s) => {
                    let st = &self.states.borrow()[*s];
                    let host = if st.fields.len() == 1 { self.ty_tokens(&st.fields[0].1) } else { let n = &st.ty_name; quote!(#n) };
                    match &st.init {
                        Some(i) => i.clone(),
                        None => quote!(#host::INIT),
                    }
                }
                _ => self.to_rust(&c.init, &c.ty, sp())?,
            };
            inits.push(quote!(#n: #init));
        }
        for (n, ty, doc, init) in &pass.watch_fields {
            let doc = format!(" {doc}");
            fields.push(quote!(#[doc = #doc] #n: #ty));
            inits.push(quote!(#n: #init));
        }
        // a state that may have no value: once it has none, every event is refused
        let mut refusals = Vec::new();
        let state_fallible = self.states.borrow().iter().any(|s| s.fallible);
        // a handled event whose values have none (a whole number past `Int64`): refused
        let mut fallible = state_fallible;
        for (n, thing, field, why, line, col) in self.refusals.borrow().iter() {
            let name = n.to_string();
            if pass.watches.iter().chain([&pass.start, &pass.first_look]).any(|w| mentions(w, &name)) {
                return not_built(sp(), format!("`{thing}.{field}`, which can have no value ({why}), worked out by a watch or at the start"));
            }
            if !pass.arms.iter().any(|a| mentions(a, &name)) {
                continue;
            }
            fallible = true;
            let reason = format!("`{field}` has no value: {why}");
            let doc = format!(" `{thing}.{field}` with no value: what `handle` gives for the event.");
            refusals.push(quote!(#[doc = #doc] pub const #n: ::graph_runtime::Refusal = ::graph_runtime::Refusal::new(#thing, #field, #reason, #line, #col);));
        }
        if state_fallible {
            let why = self.fallible_why.borrow().iter().copied().collect::<Vec<_>>().join(", or ");
            for st in self.states.borrow().iter().filter(|s| s.fallible) {
                for &t in &st.things {
                    let n = self.refusal_name(t);
                    let thing = self.m.things[t].name;
                    let fs = st.fields.iter().map(|(f, _)| format!("`{f}`")).collect::<Vec<_>>().join(", ");
                    let reason = format!("{fs} has no value: {why}");
                    let doc = format!(" `{thing}` with no value: what `handle` gives from the event that made it so on.");
                    let (line, col) = ast::line_col(self.m.things[t].span);
                    let (line, col) = (line as u32, col as u32);
                    refusals.push(quote!(#[doc = #doc] pub const #n: ::graph_runtime::Refusal = ::graph_runtime::Refusal::new(#thing, "events_in", #reason, #line, #col);));
                }
            }
            fields.push(quote!(#[doc = " The refusal every event gets once a value has none."] refused: Option<::graph_runtime::Refusal>));
            inits.push(quote!(refused: None));
        }
        if self.queued.get() {
            fields.push(quote!(#[doc = " How many events one handed-in event may cause (`set_limit`)."] limit: usize));
            inits.push(quote!(limit: ::graph_runtime::EVENT_LIMIT));
        }
        // (each field starting at its type's default: the struct's `Default`, README rule 9)
        let all_default = !inits.is_empty() && inits.iter().all(|i| starts_at_default(i));
        let app_struct = if fields.is_empty() {
            quote!(#[derive(Clone, Debug)] pub struct App;)
        } else if all_default {
            quote!(#[derive(Clone, Debug, Default)] pub struct App { #(#fields),* })
        } else {
            quote!(#[derive(Clone, Debug)] pub struct App { #(#fields),* })
        };
        let make = if fields.is_empty() {
            quote!(Self)
        } else if all_default {
            quote!(Self::default())
        } else {
            quote!(Self { #(#inits),* })
        };
        let has_watches = !pass.watches.is_empty();
        let has_start = !pass.start.is_empty();
        let queued = self.queued.get();
        let pushes = |ts: &TokenStream| mentions(ts, "out");
        let arms = &pass.arms;
        let arms_push = arms.iter().any(pushes);
        let (handle_ret, new_body, handle_body, start_fn, watches_fn, run_fn) = if queued {
            // a run-time queue: each event handled in the log's order, its answers after every
            // event already there, the watches looking again until nothing changes
            let q = quote!(::std::collections::VecDeque<In>);
            let err = if fallible { quote!(::graph_runtime::Stop) } else { quote!(::graph_runtime::Cascade) };
            let run_ok = if fallible { quote!(Ok(())) } else { quote!() };
            let run_ret = if fallible { quote!(-> Result<(), ::graph_runtime::Refusal>) } else { quote!() };
            let try_ = if fallible { quote!(?) } else { quote!() };
            let m = if arms.is_empty() { quote!(let _ = event;) } else { quote!(match event { #(#arms)* _ => {} }) };
            // (a parameter nothing here reads is named `_`)
            let used = |ts: &[TokenStream], n: &str| if ts.iter().any(|t| mentions(t, n)) { format_ident!("{}", n) } else { format_ident!("_{}", n) };
            let (rq, ro) = (used(arms, "queue"), used(arms, "out"));
            let run_fn = quote! {
                /// Handles one event: what each thing that hears it keeps, then what each sends,
                /// to the end of the queue (or out).
                fn run(&mut self, event: In, #rq: &mut #q, #ro: &mut Vec<Out>) #run_ret {
                    #m
                    #run_ok
                }
            };
            let (yes, no, drain_ret) = if fallible {
                (quote!(Ok(true)), quote!(Ok(false)), quote!(Result<bool, ::graph_runtime::Refusal>))
            } else {
                (quote!(true), quote!(false), quote!(bool))
            };
            let each = quote! {
                while let Some(e) = queue.pop_front() {
                    handled += 1;
                    self.run(e, queue, out)#try_;
                    if handled + queue.len() + out.len() > self.limit {
                        return #no;
                    }
                }
            };
            let body = if has_watches {
                quote! {
                    loop {
                        #each
                        let changed = self.watches(queue, out);
                        if changed == 0 {
                            return #yes;
                        }
                        handled += changed;
                        if handled + queue.len() + out.len() > self.limit {
                            return #no;
                        }
                    }
                }
            } else {
                quote!(#each #yes)
            };
            let drain = quote! {
                /// Handles the queue, and the watches, until nothing more happens; `false` once the
                /// events handled and sent go past the limit.
                fn drain(&mut self, queue: &mut #q, out: &mut Vec<Out>, mut handled: usize) -> #drain_ret {
                    #body
                }
                /// How many events one handed-in event may cause before `handle` stops.
                pub fn set_limit(&mut self, limit: usize) {
                    self.limit = limit;
                }
            };
            let refused = if state_fallible { quote!(if let Some(r) = self.refused { return Err(r.into()); }) } else { quote!() };
            let drained = if fallible { quote!(self.drain(&mut queue, &mut out, 0)?) } else { quote!(self.drain(&mut queue, &mut out, 0)) };
            let into = if fallible { quote!(.into()) } else { quote!() };
            let handle_body = quote! {
                #refused
                let handed = event.clone();
                let mut out = Vec::new();
                let mut queue = ::std::collections::VecDeque::from([event]);
                if #drained {
                    Ok(out)
                } else {
                    Err(::graph_runtime::Cascade { event: format!("{handed:?}"), limit: self.limit }#into)
                }
            };
            let s = if has_start { quote!(app.start(&mut queue, &mut out);) } else { quote!() };
            let done_ok = if fallible { quote!(!matches!(done, Ok(false))) } else { quote!(done) };
            // nothing sends at the start and nothing is watched: nothing to handle
            let new_body = if !has_start && !has_watches {
                quote!((#make, Vec::new()))
            } else {
                quote! {
                let mut app = #make;
                let mut out = Vec::new();
                let mut queue = ::std::collections::VecDeque::new();
                #s
                // (at the start, a cascade past the limit is a bug in the program)
                let done = app.drain(&mut queue, &mut out, 0);
                assert!(#done_ok, "the start caused more than {} events: a cascade that does not end", app.limit);
                (app, out)
                }
            };
            let start_fn = if has_start {
                let st = &pass.start;
                quote! {
                    /// At the start: what the senders send for what they handle before any event.
                    fn start(&mut self, queue: &mut #q, out: &mut Vec<Out>) {
                        #st
                    }
                }
            } else {
                quote!()
            };
            let watches_fn = if has_watches {
                let w = &pass.watches;
                let (wq, wo) = (used(w, "queue"), used(w, "out"));
                quote! {
                    /// After a run: each watch looks, then sends its event when its value changed;
                    /// how many did.
                    fn watches(&mut self, #wq: &mut #q, #wo: &mut Vec<Out>) -> usize {
                        #(#w)*
                    }
                }
            } else {
                quote!()
            };
            if !has_start && !has_watches && !fallible {
                // nothing to handle but the event handed in: the queue is `handle`'s own
                let set_limit = quote! {
                    /// How many events one handed-in event may cause before `handle` stops.
                    pub fn set_limit(&mut self, limit: usize) {
                        self.limit = limit;
                    }
                };
                let (mk_out, ret) = if arms_push { (quote!(let mut out = Vec::new();), quote!(Ok(out))) } else { (quote!(), quote!(Ok(Vec::new()))) };
                let past = if arms_push { quote!(handled + queue.len() + out.len() > self.limit) } else { quote!(handled + queue.len() > self.limit) };
                let handle_body = quote! {
                    let handed = event.clone();
                    #mk_out
                    let mut queue = ::std::collections::VecDeque::from([event]);
                    let mut handled = 0;
                    while let Some(event) = queue.pop_front() {
                        handled += 1;
                        match event { #(#arms)* _ => {} }
                        if #past {
                            return Err(::graph_runtime::Cascade { event: format!("{handed:?}"), limit: self.limit });
                        }
                    }
                    #ret
                };
                (quote!(Result<Vec<Out>, #err>), new_body, handle_body, quote!(), set_limit, quote!())
            } else {
                (quote!(Result<Vec<Out>, #err>), new_body, handle_body, start_fn, quote!(#watches_fn #drain), run_fn)
            }
        } else {
            let handle_body = {
                let call = if has_watches { quote!(self.watches(&mut out);) } else { quote!() };
                let m = if arms.is_empty() {
                    quote!(let _ = event;)
                } else {
                    quote!(match event { #(#arms)* _ => {} })
                };
                let body = if arms_push || has_watches {
                    quote!(let mut out = Vec::new(); #m #call)
                } else {
                    quote!(#m)
                };
                let out = if arms_push || has_watches { quote!(out) } else { quote!(Vec::new()) };
                if fallible {
                    let refused = if state_fallible { quote!(if let Some(r) = self.refused { return Err(r); }) } else { quote!() };
                    quote!(#refused #body Ok(#out))
                } else {
                    quote!(#body #out)
                }
            };
            let handle_ret = if fallible { quote!(Result<Vec<Out>, ::graph_runtime::Refusal>) } else { quote!(Vec<Out>) };
            let new_body = if pass.plain {
                // the first look, known when compiling
                let fl = &pass.first_look;
                if fl.is_empty() {
                    quote!((#make, Vec::new()))
                } else if mentions(fl, "app") {
                    // what the first look's events changed, the watches see when they look again
                    let w = if pass.again { quote!(app.watches(&mut out);) } else { quote!() };
                    quote!(let mut app = #make; let mut out = Vec::new(); #fl #w (app, out))
                } else if let Some(sent) = pushed_only(fl) {
                    quote!((#make, vec![#(#sent),*]))
                } else {
                    quote!(let mut out = Vec::new(); #fl (#make, out))
                }
            } else if has_watches || has_start {
                let s = if has_start { quote!(app.start(&mut out);) } else { quote!() };
                let w = if has_watches { quote!(app.watches(&mut out);) } else { quote!() };
                quote!(let mut app = #make; let mut out = Vec::new(); #s #w (app, out))
            } else {
                quote!((#make, Vec::new()))
            };
            let start_fn = if has_start {
                let st = &pass.start;
                quote! {
                    /// At the start: what the senders send for what they handle before any event.
                    fn start(&mut self, out: &mut Vec<Out>) {
                        #st
                    }
                }
            } else {
                quote!()
            };
            let watches_fn = if has_watches {
                let w = &pass.watches;
                quote! {
                    /// After the run: each watch sends its event when its value changed.
                    fn watches(&mut self, out: &mut Vec<Out>) {
                        #(#w)*
                    }
                }
            } else {
                quote!()
            };
            (handle_ret, new_body, handle_body, start_fn, watches_fn, quote!())
        };
        let steps = &pass.steps;
        let mut methods = pass.methods.clone();
        methods.extend(self.step_methods.borrow().values().cloned());
        let out = quote! {
            #(#enum_items)*
            #(#type_items)*
            #(#row_items)*
            #(#steps)*

            /// The things an event can be handed to, and the channels.
            #[derive(Clone, Debug, PartialEq, Eq, Hash)]
            pub enum To { #(#to_vs),* }

            /// An event handed in: one variant per kind, each with where it goes.
            #[derive(Clone, Debug, PartialEq)]
            pub enum In { #(#in_vs),* }

            /// An event the program sends outside.
            #[derive(Clone, Debug, PartialEq)]
            pub enum Out { #(#out_vs),* }

            #from_fn
            #(#refusals)*

            /// The program running: what each thing keeps.
            #app_struct

            impl App {
                /// Hands in `Start` and gives what was sent.
                #[must_use]
                pub fn new() -> (Self, Vec<Out>) {
                    #new_body
                }

                /// Hands in one event, handles what it causes, and gives what was sent outside.
                pub fn handle(&mut self, event: In) -> #handle_ret {
                    #handle_body
                }

                #start_fn
                #watches_fn
                #run_fn
                #(#methods)*
            }
        };
        Ok(out)
    }
}

/// Whether a field's start (`name: value`) is its type's `Default`: `0`, `false`, `None`,
/// an empty `String` or `Vec`.
fn starts_at_default(init: &TokenStream) -> bool {
    let v: Vec<proc_macro2::TokenTree> = init.clone().into_iter().collect();
    let value: String = v.iter().skip(2).map(|t| t.to_string()).collect::<Vec<_>>().join("");
    let value = value.trim_start_matches("::std::string::").trim_start_matches("::std::vec::");
    const INTS: &[&str] = &["", "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "usize", "isize"];
    matches!(value, "false" | "None" | "String::new()" | "Vec::new()")
        || value.strip_prefix('0').is_some_and(|suffix| INTS.contains(&suffix))
}

fn describe(v: &SV<'_>) -> &'static str {
    match v {
        SV::Num(_) => "a number",
        SV::Text(_) => "a text",
        SV::Bool(_) => "a Bool",
        SV::NoneV => "`None`",
        SV::Tag(_) => "an id",
        SV::Kind(_) => "a kind of event",
        SV::Outside(_) => "a thing outside",
        SV::Thing(_) => "a thing",
        SV::List(_) => "a list",
        SV::Obj(_) => "a struct",
        SV::Event(_) => "an event",
        SV::Rust(_) => "a value worked out at run time",
        SV::Iter(_) => "a list worked out at run time",
        SV::Cases(_) => "a value chosen at run time",
        SV::Hist(_) => "a history",
        SV::Shorter(..) => "a history without its newest member",
        SV::At(_) => "a position in a history",
        SV::Made => "what a thing was made from",
        SV::Row(..) => "a thing made while running",
        SV::State(_) => "a state",
        SV::Set(_) => "a set",
        SV::NewId => "a new id",
        SV::Unknown(why) => why,
    }
}

struct Pass {
    arms: Vec<TokenStream>,
    watches: Vec<TokenStream>,
    watch_fields: Vec<(Ident, TokenStream, String, TokenStream)>,
    steps: Vec<TokenStream>,
    /// What the senders send at the start, before the watches' first look.
    start: TokenStream,
    /// The watches' first look, where it is known when compiling (`plain`): `app`'s.
    first_look: TokenStream,
    /// The watches remember plain values, not `Option`s.
    plain: bool,
    /// The watches look again until nothing changes.
    again: bool,
    /// What a thing does with an event both handed in and sent by a watch, written once.
    methods: Vec<TokenStream>,
}

/// The events of code that only pushes to `out` (`out.push(a); out.push(b);`), in order.
fn pushed_only(ts: &TokenStream) -> Option<Vec<TokenStream>> {
    let toks: Vec<TokenTree> = ts.clone().into_iter().collect();
    let mut out = Vec::new();
    for st in toks.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ';')) {
        match st {
            [] => {}
            [TokenTree::Ident(o), TokenTree::Punct(dot), TokenTree::Ident(push), TokenTree::Group(g)]
                if o == "out" && dot.as_char() == '.' && push == "push" && g.delimiter() == proc_macro2::Delimiter::Parenthesis =>
            {
                out.push(g.stream())
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The body of an arm of `handle`: its statements, pushes of one list in a row one
/// `extend`, and a body of one expression written alone (`=> self.n += 1,`).
fn arm_body(code: TokenStream) -> TokenStream {
    let Ok(block) = syn::parse2::<syn::Block>(quote!({ #code })) else { return quote!({ #code }) };
    // `xs.push(a); xs.push(b);` is `xs.extend([a, b]);`
    let push_of = |st: &syn::Stmt| -> Option<(String, syn::Expr, syn::Expr)> {
        let syn::Stmt::Expr(syn::Expr::MethodCall(mc), Some(_)) = st else { return None };
        if mc.method != "push" || mc.args.len() != 1 {
            return None;
        }
        let recv = (*mc.receiver).clone();
        Some((recv.to_token_stream().to_string(), recv, mc.args[0].clone()))
    };
    let mut stmts: Vec<TokenStream> = Vec::new();
    let mut i = 0;
    while i < block.stmts.len() {
        if let Some((r, recv, first)) = push_of(&block.stmts[i]) {
            let mut items = vec![first];
            let mut j = i + 1;
            while let Some((r2, _, x)) = block.stmts.get(j).and_then(push_of) {
                if r2 != r {
                    break;
                }
                items.push(x);
                j += 1;
            }
            if items.len() > 1 {
                stmts.push(quote!(#recv.extend([#(#items),*]);));
                i = j;
                continue;
            }
        }
        stmts.push(block.stmts[i].to_token_stream());
        i += 1;
    }
    if let [one] = stmts.as_slice() {
        if let Ok(syn::Stmt::Expr(e, _)) = syn::parse2::<syn::Block>(quote!({ #one })).map(|b| b.stmts.into_iter().next().unwrap()) {
            if !matches!(e, syn::Expr::Block(_)) {
                return quote!(#e,);
            }
        }
    }
    quote!({ #(#stmts)* })
}

/// The whole numbers `a op b` can be, for `a` and `b` within these.
fn interval(op: ast::BinOp, (a, b): (i128, i128), (c, d): (i128, i128)) -> Option<(i128, i128)> {
    use ast::BinOp as B;
    match op {
        B::Add => Some((a.checked_add(c)?, b.checked_add(d)?)),
        B::Sub => Some((a.checked_sub(d)?, b.checked_sub(c)?)),
        B::Mul => {
            let ps = [a.checked_mul(c)?, a.checked_mul(d)?, b.checked_mul(c)?, b.checked_mul(d)?];
            Some((*ps.iter().min()?, *ps.iter().max()?))
        }
        _ => None,
    }
}

/// A number known when compiling as a float: an exact one, or a Rust float literal.
fn lit_f64(v: &SV<'_>) -> Option<f64> {
    match v {
        SV::Num(n) => Some(n.f()),
        SV::Rust(r) if r.ty == Ty::F64 => {
            let toks: Vec<TokenTree> = r.ts.clone().into_iter().collect();
            match toks.as_slice() {
                [TokenTree::Literal(l)] => l.to_string().replace('_', "").parse().ok(),
                [TokenTree::Punct(p), TokenTree::Literal(l)] if p.as_char() == '-' => l.to_string().replace('_', "").parse::<f64>().ok().map(|x| -x),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether code written twice is worth a method of its own: more than one statement, or a
/// choice (`match`, `if`); one statement is shorter written twice than called.
fn worth_a_method(code: &TokenStream) -> bool {
    match syn::parse2::<syn::Block>(quote!({ #code })) {
        Ok(b) => b.stmts.len() > 1 || matches!(b.stmts.first(), Some(syn::Stmt::Expr(syn::Expr::Match(_) | syn::Expr::If(_), _))),
        Err(_) => false,
    }
}

/// A value known when compiling: one the lowering holds, or Rust that is only literals
/// (`50.0`).
fn known(v: &SV<'_>) -> bool {
    match v {
        SV::Rust(r) => r.ts.clone().into_iter().all(|t| matches!(t, TokenTree::Literal(_) | TokenTree::Punct(_))),
        other => other.is_static(),
    }
}

/// Code chosen at run time, one body per arm of `c`: nothing when no arm does anything, an
/// `if` for a `Bool` (or arms that only test conditions), else a `match`.
fn branch(c: &Cases<'_>, bodies: Vec<TokenStream>) -> TokenStream {
    if bodies.iter().all(TokenStream::is_empty) {
        return quote!();
    }
    let s = &c.scrut;
    let pats: Vec<String> = c.arms.iter().map(|(p, _, _)| p.to_string()).collect();
    let no_guards = c.arms.iter().all(|(_, g, _)| g.is_none());
    if no_guards && c.arms.len() == 2 {
        let at = |w: &str| pats.iter().position(|p| p == w);
        if let (Some(t), Some(f)) = (at("true"), at("false")) {
            let (tb, fb) = (&bodies[t], &bodies[f]);
            return match (tb.is_empty(), fb.is_empty()) {
                (false, true) => quote!(if #s { #tb }),
                (true, false) => quote!(if !#s { #fb }),
                _ => quote!(if #s { #tb } else { #fb }),
            };
        }
    }
    // arms that only test conditions (`_ if c => …, _ => …`): an `if` chain
    let last = c.arms.len() - 1;
    if c.arms.len() > 1 && pats.iter().all(|p| p == "_") && c.arms[last].1.is_none() && c.arms[..last].iter().all(|(_, g, _)| g.is_some()) {
        let mut out = bodies[last].clone();
        for i in (0..last).rev() {
            let g = c.arms[i].1.as_ref().unwrap();
            let b = &bodies[i];
            let elif = matches!(out.clone().into_iter().next(), Some(TokenTree::Ident(i)) if i == "if");
            out = if out.is_empty() {
                quote!(if #g { #b })
            } else if b.is_empty() && !elif {
                let g = operand(g, 11, false);
                quote!(if !#g { #out })
            } else if elif {
                quote!(if #g { #b } else #out)
            } else {
                quote!(if #g { #b } else { #out })
            };
        }
        return out;
    }
    let arms = c.arms.iter().zip(&bodies).map(|((p, g, _), b)| {
        let g = g.as_ref().map(|g| quote!(if #g));
        if b.is_empty() {
            quote!(#p #g => {})
        } else {
            let b = arm_body(b.clone());
            quote!(#p #g => #b)
        }
    });
    quote!(match #s { #(#arms)* })
}

/// `self` written as `app`: code of `&mut self` run in `new` on the app being made.
fn as_app(ts: TokenStream) -> TokenStream {
    ts.into_iter()
        .map(|t| match t {
            TokenTree::Ident(i) if i == "self" => TokenTree::Ident(Ident::new("app", i.span())),
            TokenTree::Group(g) => {
                let mut n = TokGroup::new(g.delimiter(), as_app(g.stream()));
                n.set_span(g.span());
                TokenTree::Group(n)
            }
            other => other,
        })
        .collect()
}

/// Whether the identifier `name` is written in `ts`.
fn mentions(ts: &TokenStream, name: &str) -> bool {
    ts.clone().into_iter().any(|t| match t {
        TokenTree::Ident(i) => i == name,
        TokenTree::Group(g) => mentions(&g.stream(), name),
        _ => false,
    })
}

/// The handed-in event's fields an arm reads (written `__in_f`), named `f`, each bound once:
/// a field read more than once that is not `Copy` is cloned but for its last read.
fn bind_inputs(ts: TokenStream) -> (TokenStream, Vec<String>) {
    let mut found: Vec<String> = Vec::new();
    fn collect(ts: &TokenStream, found: &mut Vec<String>) {
        for t in ts.clone() {
            match t {
                TokenTree::Ident(i) => {
                    let s = i.to_string();
                    if let Some(f) = s.strip_prefix("__in_") {
                        if !found.iter().any(|x| x == f) {
                            found.push(f.to_string());
                        }
                    }
                }
                TokenTree::Group(g) => collect(&g.stream(), found),
                TokenTree::Literal(l) => {
                    let s = l.to_string();
                    let mut rest = s.as_str();
                    while let Some(i) = rest.find("{__in_") {
                        let f: String = rest[i + 6..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                        if !found.contains(&f) {
                            found.push(f.clone());
                        }
                        rest = &rest[i + 6..];
                    }
                }
                _ => {}
            }
        }
    }
    collect(&ts, &mut found);
    fn rename(ts: TokenStream) -> TokenStream {
        ts.into_iter()
            .map(|t| match t {
                TokenTree::Ident(i) => {
                    let s = i.to_string();
                    match s.strip_prefix("__in_") {
                        Some(f) => TokenTree::Ident(field_ident(f)),
                        None => TokenTree::Ident(i),
                    }
                }
                TokenTree::Group(g) => {
                    let mut n = TokGroup::new(g.delimiter(), rename(g.stream()));
                    n.set_span(g.span());
                    TokenTree::Group(n)
                }
                TokenTree::Literal(l) if l.to_string().contains("{__in_") => {
                    let s = l.to_string().replace("{__in_", "{");
                    s.parse::<Literal>().map(TokenTree::Literal).unwrap_or(TokenTree::Literal(l))
                }
                other => other,
            })
            .collect()
    }
    (rename(ts), found)
}
