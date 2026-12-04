//! What a program leaves for run time, as Rust (book section 12): for each struct Rust runs,
//! a Rust struct with its slots, setters, `settle` and getters, and a Rust `fn` for each template.

use graph_compiler::graph::{guard_is_true, is_trivial, plan, Guard, IntTy, Plan, Repr};
use graph_compiler::*;
use num_traits::Signed;
use proc_macro2::{Ident, Literal, Span, TokenStream};
use quote::{format_ident, quote, ToTokens};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

mod events;
mod book;
mod lazy;
pub mod interface;
mod nav;
mod post;
pub mod runner;
mod tidy;
use post::*;

pub use events::{app_warnings, hearing};
pub use book::{expand, library_anchors, std_features};
pub use graph_compiler::Source;

/// Whether the Rust written carries the items only Rust tooling reads (go-to-definition,
/// under `cfg(rust_analyzer)`): the macro's does; `cargo graph expand`'s, the REPLs' and the
/// web's do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tooling {
    With,
    Without,
}

type G<T> = Result<T, Error>;

fn diag<T>(r: R<T>) -> G<T> {
    r.map_err(|s| match s {
        Stop::Diag(d) => d,
    })
}

fn bug<T>(msg: impl Into<String>) -> G<T> {
    Err(Error::new("E-UNSUPPORTED", Span::call_site(), format!("not supported by this implementation: {}", msg.into())))
}

fn rt() -> TokenStream {
    quote!(::graph_runtime)
}

struct Ctx<'a> {
    plan: &'a Plan,
    /// `Some` inside a template function.
    tpl: Option<usize>,
    leaves: &'a [TermId],
    ports: &'a [Port],
    /// Inside `new`: inputs and slots are local variables, not fields of `self`.
    locals: bool,
}

struct Gen<'c> {
    cx: &'c mut Cx,
    span: Span,
    /// Where the source declares the things that get Rust names.
    src: nav::SourceSpans,
    /// The stores of a program in the book's notation, by their `Cx::extern_tys` index.
    stores: BTreeMap<usize, book::StoreInfo>,
    /// Inside the arm of a match on which alternative a value is: the term of the value
    /// seen as that alternative, and the name its look is bound to.
    alt_bind: Vec<(TermId, Ident)>,
    /// The struct being generated: the field of each input, and of each slot (an output's
    /// slot is named after it), and the slots that may hold no value (`Option`).
    port_fields: Vec<Ident>,
    /// Inputs a door test proves are not 0, kept at `NonZero…` (by port): its Rust type.
    nonzero: BTreeMap<usize, TokenStream>,
    slot_opt: BTreeSet<TermId>,
    /// Locals of a template that are references to a part of a member given by reference.
    ref_slots: BTreeSet<TermId>,
    /// The fields of plain stores' structs worked out from their stored fields, by the
    /// store's `Cx::extern_tys` index: field name and its Rust form.
    store_fns: BTreeMap<usize, Vec<(String, book::FieldFn)>>,
    /// The terms of those methods: field name, term, and the stored field each input is.
    store_terms: BTreeMap<usize, Vec<(String, TermId, Vec<String>)>>,
    /// Inside a value built in a `const` block: its parts are not hoisted again.
    in_const: bool,
    /// What a first writing of the struct found out, for the second (see `graph`).
    pre: Prepass,
    /// The plain stores of the program being written that derive `Copy` (their values are
    /// passed and compared like numbers).
    copy_stores: BTreeSet<usize>,
    /// The `fn`s of a struct's conditions and of loops' bodies the generator cannot name for
    /// what they test or make: written where they are read when they are one expression
    /// (`tidy`).
    in_place_fns: BTreeSet<String>,
    /// The steps of the struct being written that are worked out as locals of the one step
    /// that reads them (`lazy.rs`, `hosted`): a join one of them is, read by one `format`,
    /// is written into that format's text.
    hosted_steps: BTreeSet<TermId>,
    names: Names,
    /// The plain struct types of known values (`Unit`, `Dims`), for writing known structs.
    plain_types: Vec<graph_compiler::book::lower::PlainType>,
    /// The program's names of sets (`Count`, `Age: Count`), for the types of sets.
    named_sets: Vec<graph_compiler::book::lower::NamedSet>,
    /// The inputs and outputs whose set the program names (`BookItems::set_of`).
    set_of: Vec<(String, bool, usize, String)>,
    /// The inputs of the struct being written whose set is a type of its own (`newtype`),
    /// by port: the type.
    port_nt: BTreeMap<usize, Ident>,
    /// (codegen loop 6) The inputs of the struct being written that are maps of a set the
    /// program names: that name, an alias of the map's type (`pub type Prices = …;`).
    port_alias: BTreeMap<usize, Ident>,
    /// (codegen loop 6) The most members an input's set lets it have (`[Item; <= 4]`), by port.
    port_len_max: BTreeMap<usize, u64>,
    /// Writing a struct demand-driven (`lazy.rs`): a step is read through its getter, an
    /// input where the struct keeps it, in `inputs`.
    lazy: bool,
    /// How the walks of the struct being written are run: the postlude's choice
    /// (`GraphExport::parallel`, `postlude.parallel`).
    running: graph_compiler::Running,
    /// While a chain of walks (`walk_iter`) is written to run at once: its innermost walk is
    /// rayon's `par_iter`, with this `with_min_len`, and what its bodies read is bound first.
    par_walk: Option<TokenStream>,
    /// (round 5) A choice written as the set it ends in: the term, and the Rust form its
    /// branches are each made in (no value built in a wider `enum` and converted).
    select_as: Option<(TermId, Repr)>,
    /// (round 5) Writing one of some known texts as a `&'static str`: a known text is its
    /// literal, not a `String` made of it.
    static_texts: bool,
    tpls: Templates,
    locals: Locals,
    refuse: Refusals,
    maps: Maps,
    texts: Texts,
    out: Out,
}

/// The names the expansion gives: slots, templates, constants and aliases.
#[derive(Default)]
struct Names {
    slot_names: BTreeMap<TermId, Ident>,
    tpl_idents: std::cell::RefCell<BTreeMap<usize, Ident>>,
    /// The names of the expansion's items a struct's module may not take.
    mod_taken: BTreeSet<String>,
    /// The aliases of stores the program names and exports (`pub type Window = …`), by
    /// their `Cx::extern_tys` index: the alias, and the name of its pool's size, if any.
    aliases: BTreeMap<usize, (Ident, Option<Ident>)>,
    /// The named constants of the module being written: name, and its type and literal.
    named_consts: BTreeMap<String, String>,
    /// The Rust struct types of listed fields that hold a struct, written so far by any
    /// struct Rust runs: (name, item). One type, whichever structs output it.
    out_types: Vec<(String, TokenStream)>,
    /// The Rust types of sets narrower than the Rust type of their members, written so far
    /// (`newtype`): the set, its type and whether the type is `Copy`. One type per set.
    newtypes: Vec<(Rc<graph_compiler::value::Desc>, Ident, bool)>,
    /// The same, by their Rust type and test as written: two sets with both the same are
    /// the same set.
    newtype_tests: Vec<(String, Ident)>,
    /// The same, by the program's name of the set.
    newtype_sets: Vec<(String, Ident)>,
    uid: String,
}

/// What is known about the templates written: their names and how they are written.
#[derive(Default)]
struct Templates {
    tpl_done: BTreeSet<usize>,
    /// Names for templates from what they test or make (`int8`, `comment`), and each
    /// template's `fn` name in the module being written.
    tpl_given: BTreeMap<usize, String>,
    /// In the template being written, the names of its locals.
    tpl_locals: BTreeMap<TermId, Ident>,
    /// In the template being written, its slots that may hold no value (under a guard).
    tpl_slot_opt: BTreeSet<TermId>,
    /// Templates written as plain `fn`s (a door test that instantiates no template).
    plain_tpls: BTreeSet<usize>,
    /// Plain templates written as `const fn`.
    const_tpls: BTreeSet<usize>,
    /// Loop bodies that also have a `fn` writing their text onto another (`…_into`).
    into_tpls: BTreeSet<usize>,
    /// Plain templates whose inputs (not `Copy`) are given by reference: a loop's body.
    ref_tpls: BTreeSet<usize>,
    /// A loop body's captured lists given as slices (`&[i32]`), by (template, capture):
    /// every loop over it is given a list a store keeps, and the body only walks it, counts
    /// it or reads it at a place.
    slice_caps: BTreeSet<(usize, usize)>,
    same_fns: BTreeMap<Repr, Ident>,
    id_fns: BTreeMap<Repr, Ident>,
    /// In a struct written demand-driven (`lazy.rs`), the templates its steps ask for their
    /// own answers (`Term::Call`), each a `fn` that recurses: how its answers are kept
    /// (`postlude.answers`): in a table the struct keeps (`Memoized`, `LRU`), or none.
    answered: BTreeMap<usize, graph_compiler::Answers>,
    /// Of those, the ones whose asks are not seen to end (`asks_end`): each marks the givens
    /// it is working an answer out for (`asking`), and an ask of givens marked is `Err`: that
    /// answer needs itself and has none, as in the evaluator.
    asking: BTreeSet<usize>,
}

/// The locals of the `fn` being written: what it reads, owns and moves.
#[derive(Default)]
struct Locals {
    /// The inputs (`Ok`) and slots (`Err`) read as locals since last emptied: a value's own
    /// `fn` takes exactly these.
    local_reads: std::cell::RefCell<BTreeSet<Result<usize, TermId>>>,
    /// Whether the memo of template instances was used as a local since last cleared.
    local_memo: std::cell::Cell<bool>,
    /// In a value's own `fn`, the values worked out there as owned locals (not parameters).
    owned_locals: BTreeSet<TermId>,
    /// Of those, the ones read once, by a value that is made of them: moved into it.
    moved_locals: BTreeSet<TermId>,
    /// In a value's own `fn`: the inputs it is given by value (it owns them, and walks them
    /// once, moving their members out).
    moved_ports: BTreeSet<usize>,
    /// In a value's own `fn`: the inputs walked as pairs (each could be moved).
    walked_ports: BTreeSet<usize>,
    /// Terms written as an expression already made (`__t`, a checked sum).
    subst: Vec<(TermId, TokenStream)>,
    /// Terms read by reference from an expression already made (a map bound by `Some(m)`).
    ref_subst: Vec<(TermId, TokenStream)>,
    /// Inside an arm of a `match` on a choice of values: the value matched, how the arm reads
    /// its variant's value, and that value's Rust type.
    choice_bind: Vec<(TermId, TokenStream, Repr)>,
    /// Inside an arm of a `match` on a choice of values: the value matched and which
    /// variant the arm is.
    choice_known: Vec<(TermId, usize)>,
}

/// The struct's refusals and what decides them.
#[derive(Default)]
struct Refusals {
    /// The struct's refusals, each a named `Refusal` constant: name, item, site.
    refusals: Vec<(String, TokenStream, (u64, u64))>,
    /// When each refusal is returned, in words for its `# Errors` line, by its name.
    refusal_when: BTreeMap<String, String>,
    /// Flags known to read `false` (folded into the map they guard).
    false_terms: BTreeSet<TermId>,
    /// A condition being written out one side at a time (a known list for each side).
    fixed_cond: Option<(TermId, bool)>,
    /// The compile-time assertions written (`const _: () = assert!(…)`), by their text.
    asserts: BTreeSet<String>,
    /// The struct whose refusals these are, as the program names it.
    owner: String,
}

/// Maps, lookups and tables of the module being written.
#[derive(Default)]
struct Maps {
    /// Maps only ever looked up in, kept as Rust's `HashMap`.
    hash_maps: BTreeSet<TermId>,
    /// Maps made empty when a name comes with two values.
    cleared_maps: BTreeSet<TermId>,
    /// Maps read only where their pairs give no name two values (`match m { NotUnique =>
    /// …, found => … found … }`): the map, and the test that its pairs do (`UniqueKeys`).
    /// Such a map and its test are one value made in one pass, `None` when a name comes
    /// with two values.
    option_maps: BTreeMap<TermId, TermId>,
    /// Of `option_maps`, those the struct being written makes that way (its own cell).
    option_live: BTreeSet<TermId>,
    /// The known lists written as constants, by their members.
    known_lists: Vec<(String, Ident)>,
    /// The `const fn`s written for the module that make a struct of known texts
    /// (`known_attr`), by name.
    known_makers: Vec<String>,
    /// The terms something Rust runs reads (the visible structs' outputs, the templates'
    /// bodies, and what they read), by id; a term made after it was worked out is read.
    live: Vec<bool>,
    /// The replacement tables of the module being written (`replacements`).
    tables: Vec<(String, Ident)>,
    /// A map's lookups made once in the `fn` being written: by (map, key), the local holding
    /// `map.get(key)`.
    gets: BTreeMap<(TermId, TermId), Ident>,
}

/// The texts of the struct being written.
#[derive(Default)]
struct Texts {
    /// The outputs of the struct being written that are a `format`.
    out_formats: BTreeSet<TermId>,
    /// In the `fn` of a text a settle makes again: the parameter giving how long the old one
    /// was (the new one is usually about as long).
    text_capacity: Option<Ident>,
}

/// What has been written so far: helpers, emitted names, conditions computed.
#[derive(Default)]
struct Out {
    helpers: Vec<TokenStream>,
    /// Names of the Rust types generated for tags.
    emitted: BTreeSet<String>,
    /// Conditions already computed in the function being generated, and the statements
    /// that compute the ones met since the last statement was emitted.
    clauses: BTreeMap<Vec<(TermId, bool)>, Ident>,
    clause_lets: Vec<TokenStream>,
    guards_seen: BTreeMap<Vec<Vec<(TermId, bool)>>, Ident>,
    /// The outputs of the struct being written that are known when compiling: each an
    /// associated `const`, read through a getter and `…Outputs` like the others.
    known: Vec<KnownOut>,
    /// The Rust struct types the struct being written outputs (`output_getters`).
    types: Vec<(String, TokenStream)>,
    /// The listed fields that hold a struct, kept whole in the struct that runs (so that
    /// the view lends them, `&Quantity`): `Whole`.
    whole: Vec<Whole>,
}

/// A listed field that holds a struct, kept as one value of its Rust type: the struct's
/// field, its type, the type's literal as the view would build it from the steps' fields
/// (`Quantity { amount: self.g.speed_amount }`), and each step's field with its path in the
/// value (`speed_amount` is `amount`).
#[derive(Clone)]
struct Whole {
    field: Ident,
    literal: TokenStream,
    leaves: Vec<(Ident, Vec<Ident>)>,
}

/// An output known when compiling (rust-gaps G1): the associated `const` it is.
#[derive(Clone)]
struct KnownOut {
    /// The output's name as Rust writes its getter and its field of `…Outputs`: the path's
    /// name in snake case (`speed_dims_a` for `speed.dims.A`), unless that is another
    /// output's name.
    name: String,
    cname: Ident,
    ty: TokenStream,
    value: TokenStream,
}

/// What the first writing of a struct finds out that its values' `fn`s need to know before
/// they are written: which input each may own, and which lookups a group makes once for all
/// its values.
#[derive(Clone, Default, PartialEq)]
struct Prepass {
    /// Whether this is the second writing.
    done: bool,
    /// A value's own `fn` given an input by value: the only value that reads it, the input
    /// not kept (it is reduced).
    moved: BTreeMap<TermId, BTreeSet<usize>>,
    /// A lookup (map, key) that several values of one group make: looked up once by the
    /// group and given to each, by the values that make it.
    shared: BTreeMap<TermId, Vec<(TermId, TermId)>>,
    /// Outputs that are a `format` of other outputs it keeps apart (see `keeps_parts_apart`),
    /// worked out only when one of them changed: written over their old text, and changed
    /// whenever they are worked out.
    into: BTreeSet<TermId>,
}

fn reprs_vec(el: &Repr) -> Repr {
    Repr::Vector(Box::new(el.clone()))
}

fn int_lit(v: &Rat, ty: IntTy) -> TokenStream {
    use num_traits::ToPrimitive;
    let n = v.to_integer();
    let t: TokenStream = ty.name().parse().unwrap();
    // a bound of a sized type too long to read as digits is written as that bound
    // (`i32::MIN`); a short one as the program writes it (`-128`)
    if let Some(x) = n.to_i128() {
        for b in [
            IntTy::I8,
            IntTy::I16,
            IntTy::I32,
            IntTy::I64,
            IntTy::U8,
            IntTy::U16,
            IntTy::U32,
            IntTy::U64,
        ] {
            let (lo, hi) = int_bounds(b);
            let name: TokenStream = b.name().parse().unwrap();
            let which = if x == lo && x <= i32::MIN as i128 {
                quote!(MIN)
            } else if x == hi && x >= i32::MAX as i128 {
                quote!(MAX)
            } else {
                continue;
            };
            return if b == ty {
                quote!(#name::#which)
            } else {
                quote!((#name::#which as #t))
            };
        }
    }
    if n.is_negative() {
        let m: TokenStream = format!("{}{}", -&n, ty.name()).parse().unwrap();
        quote!((-#m))
    } else {
        let m: TokenStream = format!("{}{}", n, ty.name()).parse().unwrap();
        quote!(#m)
    }
}

impl<'c> Gen<'c> {
    /// A struct Rust sees one of whose values has no Rust type (a list of elements, each
    /// with a list of parts of different kinds, worked out from a list Rust gives): the
    /// program is sound (the evaluator works it out), so this is a part not built yet, and
    /// the refusal names the field it is made for. Another error is returned as it is.
    fn name_the_output(&mut self, ge: &GraphExport, e: Error) -> Error {
        if e.code != "E-PORT-TYPE" {
            return e;
        }
        for o in &ge.outputs {
            let mut seen = BTreeSet::new();
            let mut stack = vec![o.term];
            while let Some(t) = stack.pop() {
                if !seen.insert(t) {
                    continue;
                }
                let d = self.cx.term_desc[t as usize].clone();
                if !self.cx.has_repr(&d, ge.span) {
                    return Error::new(
                        "E-UNSUPPORTED",
                        e.at,
                        format!(
                            "`{0}` is visible to Rust (`{0}.build.visible: true`), but has no Rust form yet: the field `{1}`: not built yet: a value it is made from has no Rust type ({2})",
                            ge.name, o.name, e.message
                        ),
                    );
                }
                stack.extend(self.cx.terms[t as usize].children());
            }
        }
        e
    }

    fn repr(&mut self, t: TermId) -> G<Repr> {
        let d = self.cx.term_desc[t as usize].clone();
        let r = diag(self.cx.repr_of(&d, self.span));
        // a map only ever looked up in: Rust's `HashMap`
        if self.maps.hash_maps.contains(&t) {
            if let Ok(Repr::Map(k, v)) = r {
                return Ok(Repr::HashMap(k, v));
            }
        }
        if r.is_err() && std::env::var_os("GRAPH_DEBUG").is_some() {
            let kids: Vec<_> = self.cx.terms[t as usize]
                .children()
                .iter()
                .map(|c| format!("{:?}", self.cx.terms[*c as usize]))
                .collect();
            eprintln!(
                "no representation for term {t}: {:?} : {d}\n   children {kids:?}",
                self.cx.terms[t as usize]
            );
        }
        r
    }

    fn tag_ident(&self, k: usize) -> Ident {
        Ident::new(&self.cx.tags[k].rust_name(), self.cx.tags[k].span)
    }

    fn tag_path(&self, k: usize) -> TokenStream {
        self.tag_ident(k).into_token_stream()
    }

    fn ty(&self, r: &Repr) -> TokenStream {
        let rt = rt();
        match r {
            Repr::Int(t) => t.name().parse().unwrap(),
            Repr::Ratio(t) => {
                let t: TokenStream = t.name().parse().unwrap();
                quote!(::graph_std::Ratio<#t>)
            }
            Repr::BigRatio => quote!(::graph_std::BigRational),
            Repr::F64 => quote!(f64),
            Repr::F32 => quote!(f32),
            Repr::Bool => quote!(bool),
            Repr::Str => quote!(::std::string::String),
            Repr::Unit(k) => {
                if self.cx.tags[*k].user {
                    let i = self.tag_path(*k);
                    quote!(#i)
                } else {
                    quote!(())
                }
            }
            Repr::Tuple(rs) => {
                let ts: Vec<_> = rs.iter().map(|x| self.ty(x)).collect();
                quote!((#(#ts,)*))
            }
            Repr::Array(e, n) => {
                let e = self.ty(e);
                let n = Literal::usize_unsuffixed(*n);
                quote!([#e; #n])
            }
            Repr::Vector(e) => {
                let e = self.ty(e);
                quote!(#rt::Vector<#e>)
            }
            Repr::Map(k, v) => {
                let (k, v) = (self.ty(k), self.ty(v));
                quote!(#rt::Map<#k, #v>)
            }
            Repr::HashMap(k, v) => {
                let (k, v) = (self.ty(k), self.ty(v));
                quote!(::std::collections::HashMap<#k, #v>)
            }
            Repr::Extern(i) => match self.names.aliases.get(i) {
                Some((a, _)) => quote!(#a),
                None => self.cx.extern_tys[*i].tokens.clone(),
            },
        }
    }

    pub(crate) fn is_copy(&self, r: &Repr) -> bool {
        match r {
            Repr::Int(_) | Repr::Ratio(_) | Repr::F64 | Repr::F32 | Repr::Bool => true,
            Repr::Array(e, _) => self.is_copy(e),
            // a plain struct or enum of such values (it derives `Copy`)
            Repr::Extern(id) => self.copy_stores.contains(id),
            _ => false,
        }
    }

    // ------------------------------------------------------------ sameness and identity

    fn same_fn(&mut self, r: &Repr) -> G<Ident> {
        if let Some(i) = self.tpls.same_fns.get(r) {
            return Ok(i.clone());
        }
        let name = format_ident!("same_{}", self.tpls.same_fns.len());
        self.tpls.same_fns.insert(r.clone(), name.clone());
        let t = self.ty(r);
        let body = match r {
            Repr::F64 | Repr::F32 => quote!(a.to_bits() == b.to_bits()),
            Repr::Int(_) | Repr::Bool => quote!(*a == *b),
            // a plain `Copy` struct or enum: field by field, alternative by alternative, so
            // that it is `const` (a derived `PartialEq` is not)
            Repr::Extern(id) if self.is_copy(r) => {
                let info = self.stores.get(id).cloned();
                match info.map(|i| (i.kind.clone(), i.field_descs.clone())) {
                    Some((book::InfoKind::Struct(fs), descs)) => {
                        let mut parts = Vec::new();
                        for (n, _) in fs {
                            let Some(d) = descs.get(&n) else { continue };
                            let fr = diag(self.cx.repr_of(d, self.span))?;
                            let n = Ident::new(&n, Span::call_site());
                            parts.push(match fr {
                                Repr::Int(_) | Repr::Bool => quote!(a.#n == b.#n),
                                Repr::F64 | Repr::F32 => {
                                    quote!(a.#n.to_bits() == b.#n.to_bits())
                                }
                                _ => {
                                    let f = self.same_fn(&fr)?;
                                    quote!(#f(&a.#n, &b.#n))
                                }
                            });
                        }
                        if parts.is_empty() {
                            quote!(true)
                        } else {
                            quote!(#(#parts)&&*)
                        }
                    }
                    Some((book::InfoKind::Enum(alts), _)) => {
                        let mut arms = Vec::new();
                        for (v, aid) in alts {
                            let f = self.same_fn(&Repr::Extern(aid))?;
                            arms.push(quote!((#t::#v(x), #t::#v(y)) => #f(x, y),));
                        }
                        quote!(match (a, b) { #(#arms)* _ => false })
                    }
                    // a choice of values: variant by variant, so that it is `const`
                    Some((book::InfoKind::Choice(vs, tags), _)) => {
                        let mut arms = Vec::new();
                        for (v, d) in vs {
                            let vr = diag(self.cx.repr_of(&d, self.span))?;
                            let f = self.same_fn(&vr)?;
                            let v = Ident::new(&v, Span::call_site());
                            arms.push(quote!((#t::#v(x), #t::#v(y)) => #f(x, y),));
                        }
                        for (n, _) in tags {
                            let n = Ident::new(&n, Span::call_site());
                            arms.push(quote!((#t::#n, #t::#n) => true,));
                        }
                        quote!(match (a, b) { #(#arms)* _ => false })
                    }
                    _ => quote!(a == b),
                }
            }
            Repr::Tuple(rs) => {
                let mut parts = vec![quote!(true)];
                for (i, x) in rs.iter().enumerate() {
                    let (f, idx) = (self.same_fn(x)?, Literal::usize_unsuffixed(i));
                    parts.push(quote!(#f(&a.#idx, &b.#idx)));
                }
                quote!(#(#parts)&&*)
            }
            Repr::Array(e, n) => {
                let f = self.same_fn(e)?;
                let mut parts = vec![quote!(true)];
                for i in 0..*n {
                    let idx = Literal::usize_unsuffixed(i);
                    parts.push(quote!(#f(&a[#idx], &b[#idx])));
                }
                quote!(#(#parts)&&*)
            }
            Repr::Vector(_) | Repr::Map(..) => quote!(a == b),
            _ => quote!(a == b),
        };
        // `const` for numbers, Bools and plain `Copy` stores (an `==` of other types is not)
        let constness = if self.is_copy(r) && Self::const_body(&body) {
            quote!(const)
        } else {
            quote!()
        };
        self.out.helpers.push(quote! {
            #constness fn #name(a: &#t, b: &#t) -> bool { #body }
        });
        Ok(name)
    }

    fn id_fn(&mut self, r: &Repr) -> G<Ident> {
        if let Some(i) = self.tpls.id_fns.get(r) {
            return Ok(i.clone());
        }
        let name = format_ident!("__id_{}_{}", self.names.uid, self.tpls.id_fns.len());
        self.tpls.id_fns.insert(r.clone(), name.clone());
        let t = self.ty(r);
        let rt = rt();
        let body = match r {
            Repr::F64 | Repr::F32 => quote!(a.to_bits() as u128),
            // a value kept by a store (book section 10): its written form, which every store
            // the generator makes has (`Debug`); a float field need not be `Hash`
            Repr::Extern(_) => quote!({
                use ::std::hash::{Hash, Hasher};
                let mut __h = ::std::collections::hash_map::DefaultHasher::new();
                ::std::format!("{:?}", a).hash(&mut __h);
                __h.finish() as u128
            }),
            Repr::Tuple(rs) => {
                let mut acc = quote!(7u128);
                for (i, x) in rs.iter().enumerate() {
                    let (f, idx) = (self.id_fn(x)?, Literal::usize_unsuffixed(i));
                    acc = quote!(#rt::mix(#acc, #f(&a.#idx)));
                }
                acc
            }
            Repr::Array(e, n) => {
                let mut acc = quote!(7u128);
                let f = self.id_fn(e)?;
                for i in 0..*n {
                    let idx = Literal::usize_unsuffixed(i);
                    acc = quote!(#rt::mix(#acc, #f(&a[#idx])));
                }
                acc
            }
            Repr::Vector(e) => {
                let f = self.id_fn(e)?;
                quote!(a.ident(&|x| #f(x)))
            }
            Repr::Map(k, v) => {
                let (f, g) = (self.id_fn(k)?, self.id_fn(v)?);
                quote!(a.ident(&|x| #f(x), &|x| #g(x)))
            }
            _ => quote!(#rt::id_of(a)),
        };
        self.out.helpers.push(quote! {
            fn #name(a: &#t) -> u128 { #body }
        });
        Ok(name)
    }

    // ------------------------------------------------------------ coercions

    fn coerce(&mut self, e: TokenStream, from: &Repr, to: &Repr) -> G<TokenStream> {
        if from == to {
            return Ok(e);
        }
        if let Some(r) = self.list_coerce(e.clone(), from, to) {
            return r;
        }
        let tt = self.ty(to);
        match (from, to) {
            // (a whole number is in its type, so each `as` keeps its value: one is enough)
            (Repr::Int(_), Repr::Int(_)) => {
                let e = uncast(e);
                Ok(quote!((#e as #tt)))
            }
            // exact numbers that may not be whole: widened or narrowed with their value kept
            (Repr::Int(_), Repr::Ratio(t)) => {
                let e = self.coerce(e, from, &Repr::Int(*t))?;
                Ok(quote!(::graph_std::Ratio::from_integer(#e)))
            }
            (Repr::Int(_), Repr::BigRatio) => {
                let e = uncast(e);
                Ok(quote!(::graph_std::BigRational::from_integer(::graph_std::BigInt::from(#e))))
            }
            (Repr::Ratio(a), Repr::Ratio(b)) => {
                let (an, bn): (TokenStream, TokenStream) =
                    (a.name().parse().unwrap(), b.name().parse().unwrap());
                Ok(if a < b {
                    quote!(::graph_std::ratio::widen::<#an, #bn>(#e))
                } else {
                    quote!(::graph_std::ratio::narrow::<#an, #bn>(&#e))
                })
            }
            (Repr::Ratio(a), Repr::BigRatio) => {
                let an: TokenStream = a.name().parse().unwrap();
                Ok(quote!(::graph_std::ratio::widen::<#an, ::graph_std::BigInt>(#e)))
            }
            (Repr::BigRatio, Repr::Ratio(b)) => {
                let bn: TokenStream = b.name().parse().unwrap();
                Ok(quote!(::graph_std::ratio::narrow::<::graph_std::BigInt, #bn>(&#e)))
            }
            // a number proven whole
            (Repr::Ratio(_), Repr::Int(_)) => Ok(quote!((#e.to_integer() as #tt))),
            (Repr::Tuple(a), Repr::Tuple(b)) if a.len() == b.len() => {
                let mut parts = Vec::new();
                for (i, (x, y)) in a.iter().zip(b).enumerate() {
                    let idx = Literal::usize_unsuffixed(i);
                    parts.push(self.coerce(quote!(__t.#idx), x, y)?);
                }
                Ok(quote!({ let __t = #e; (#(#parts,)*) }))
            }
            (Repr::Array(x, n), Repr::Tuple(b)) if *n == b.len() => {
                let mut parts = Vec::new();
                for (i, y) in b.iter().enumerate() {
                    let idx = Literal::usize_unsuffixed(i);
                    parts.push(self.coerce(quote!(__t[#idx]), x, y)?);
                }
                Ok(quote!({ let __t = #e; (#(#parts,)*) }))
            }
            (Repr::Tuple(a), Repr::Array(y, n)) if *n == a.len() => {
                let mut parts = Vec::new();
                for (i, x) in a.iter().enumerate() {
                    let idx = Literal::usize_unsuffixed(i);
                    parts.push(self.coerce(quote!(__t.#idx), x, y)?);
                }
                Ok(quote!({ let __t = #e; [#(#parts,)*] }))
            }
            (Repr::Array(x, n), Repr::Array(y, m)) if n == m => {
                let c = self.coerce(quote!(__x), x, y)?;
                Ok(quote!(#e.map(|__x| #c)))
            }
            (Repr::Tuple(a), Repr::Vector(el)) => {
                let mut parts = Vec::new();
                for (i, x) in a.iter().enumerate() {
                    let idx = Literal::usize_unsuffixed(i);
                    parts.push(self.coerce(quote!(__t.#idx), x, el)?);
                }
                Ok(
                    quote!({ let __t = #e; <#tt as ::core::convert::From<::std::vec::Vec<_>>>::from(::std::vec![#(#parts),*]) }),
                )
            }
            (Repr::Vector(a), Repr::Vector(b)) => {
                let inner = self.coerce(quote!(__x.clone()), a, b)?;
                Ok(quote!(#e.iter().map(|__x| #inner).collect::<#tt>()))
            }
            (Repr::Unit(_), Repr::Bool) => bug("a lone boolean tag"),
            _ => bug(format!("a conversion from `{}` ({from:?}) to `{}` ({to:?})", self.ty(from), self.ty(to))),
        }
    }

    // ------------------------------------------------------------ expressions

    fn site_tokens(&self, i: u32) -> TokenStream {
        let rt = rt();
        let (line, column) = self.site_at(i);
        quote!(#rt::Site { line: #line, column: #column })
    }

    fn site_at(&self, i: u32) -> (u32, u32) {
        match self.cx.sites.get(i as usize) {
            Some(s) => {
                let st = s.start();
                (st.line as u32, st.column as u32)
            }
            None => (0, 0),
        }
    }

    /// A value known when compiling, as a `const` item writes it: its type and its
    /// expression, and whether a float is in it (no `Eq`, `Hash`). A whole number is the
    /// narrowest integer that holds it, one that is not whole the narrowest `Ratio`, a text a
    /// `&'static str` (`&str` in a free `const`, `assoc` false), a known list an array when
    /// its members have one Rust type and else a tuple.
    fn known_tokens(
        &mut self,
        value: &Value,
        span: Span,
        assoc: bool,
    ) -> G<(TokenStream, TokenStream, bool)> {
        Ok(match value {
            Value::Num(n) if !is_whole(n) => {
                let d = graph_compiler::value::single(value.clone());
                let r = diag(self.cx.repr_of(&d, span))?;
                if r == Repr::BigRatio {
                    return Err(Error::new(
                        "E-VISIBLE",
                        span,
                        "an exact number whose numerator or denominator needs \
                         more than 128 bits has no `const` Rust form",
                    ));
                }
                (self.ty(&r), self.const_expr(value, &r)?, false)
            }
            Value::Num(n) => {
                let d = range(Some(graph_compiler::value::Rat::clone(&n.clone())), Some(graph_compiler::value::Rat::clone(&n.clone())), true);
                let Repr::Int(t) = diag(self.cx.repr_of(&d, span))? else {
                    return bug("a whole number that is not an integer");
                };
                (self.ty(&Repr::Int(t)), int_lit(n, t), false)
            }
            // a known list (section 12)
            Value::Map(m) => {
                let vals: Vec<Value> = m.values().cloned().collect();
                let nums: Option<Vec<&Rat>> = vals
                    .iter()
                    .map(|v| match v {
                        Value::Num(n) if is_whole(n) => Some(&**n),
                        _ => None,
                    })
                    .collect();
                match nums {
                    // whole numbers: one integer type for them all
                    Some(ns) if !ns.is_empty() => {
                        let lo = ns.iter().min().unwrap();
                        let hi = ns.iter().max().unwrap();
                        let d = range(Some((*lo).clone()), Some((*hi).clone()), true);
                        let Repr::Int(t) = diag(self.cx.repr_of(&d, span))? else {
                            return bug("whole numbers that are not integers");
                        };
                        let ty = self.ty(&Repr::Int(t));
                        let lits: Vec<TokenStream> = ns.iter().map(|n| int_lit(n, t)).collect();
                        let len = Literal::usize_unsuffixed(lits.len());
                        (quote!([#ty; #len]), quote!([#(#lits),*]), false)
                    }
                    _ => {
                        let mut tys = Vec::new();
                        let mut lits = Vec::new();
                        let mut float = false;
                        for v in &vals {
                            // (a text in a list is `&'static str`, as it always was)
                            let (t, l, f) = self.known_tokens(v, span, true)?;
                            tys.push(t);
                            lits.push(l);
                            float |= f;
                        }
                        let same = tys.iter().all(|t| t.to_string() == tys[0].to_string());
                        if same && !tys.is_empty() {
                            let ty = tys[0].clone();
                            let len = Literal::usize_unsuffixed(lits.len());
                            (quote!([#ty; #len]), quote!([#(#lits),*]), float)
                        } else {
                            (quote!((#(#tys,)*)), quote!((#(#lits,)*)), float)
                        }
                    }
                }
            }
            Value::F64(f) => (quote!(f64), quote!(#f), true),
            Value::F32(f) => (quote!(f32), quote!(#f), true),
            Value::Str(s) => {
                let s: &str = s;
                let ty = if assoc { quote!(&'static str) } else { quote!(&str) };
                (ty, quote!(#s), false)
            }
            other if self.cx.as_bool(other).is_some() => {
                let b = self.cx.as_bool(other) == Some(true);
                (quote!(bool), quote!(#b), false)
            }
            // a tag: its Rust value
            other => {
                let d = graph_compiler::value::single(other.clone());
                let r = diag(self.cx.repr_of(&d, span))?;
                (self.ty(&r), self.const_expr(other, &r)?, false)
            }
        })
    }

    fn const_expr(&mut self, v: &Value, r: &Repr) -> G<TokenStream> {
        Ok(match (v, r) {
            // an exact number that is not whole is never written as an integer (it would be
            // cut to one); comparisons round it by their operator instead
            (Value::Num(n), Repr::Int(_)) if !is_whole(n) => {
                return bug(format!("the exact number {n} as an integer"))
            }
            (Value::Num(n), Repr::Int(t)) => int_lit(n, *t),
            // `Ratio::new_raw` is a `const fn`: the number in lowest terms, as it is kept
            (Value::Num(n), Repr::Ratio(t)) => {
                let t: TokenStream = t.name().parse().unwrap();
                let (p, q): (TokenStream, TokenStream) = (
                    n.numer().to_string().parse().unwrap(),
                    n.denom().to_string().parse().unwrap(),
                );
                quote!(::graph_std::Ratio::<#t>::new_raw(#p, #q))
            }
            (Value::Num(n), Repr::BigRatio) => {
                let part = |x: &num_bigint::BigInt| -> TokenStream {
                    match i64::try_from(x) {
                        Ok(v) => {
                            let l = Literal::i64_suffixed(v);
                            quote!(::graph_std::BigInt::from(#l))
                        }
                        Err(_) => {
                            let s = x.to_string();
                            quote!(#s.parse::<::graph_std::BigInt>().unwrap())
                        }
                    }
                };
                let (p, q) = (part(n.numer()), part(n.denom()));
                quote!(::graph_std::BigRational::new_raw(#p, #q))
            }
            (Value::F64(f), _) => {
                let b = f.to_bits();
                if f.is_finite() && *f >= 0.0 {
                    let l = Literal::f64_suffixed(*f);
                    quote!(#l)
                } else {
                    quote!(f64::from_bits(#b))
                }
            }
            (Value::F32(f), _) => {
                let b = f.to_bits();
                quote!(f32::from_bits(#b))
            }
            (Value::Str(s), _) if self.static_texts => {
                let s: &str = s;
                quote!(#s)
            }
            (Value::Str(s), _) => {
                let s: &str = s;
                quote!(::std::string::String::from(#s))
            }
            (Value::Site(i), _) => self.site_tokens(*i),
            (Value::Tag(k, None), Repr::Bool) => {
                let b = k.id == self.cx.t_true.id;
                quote!(#b)
            }
            (Value::Tag(k, None), Repr::Unit(_)) => {
                if k.user {
                    let i = self.tag_path(k.id);
                    quote!(#i)
                } else {
                    quote!(())
                }
            }
            // the empty list (a `for` that keeps nothing for some member)
            (Value::Map(m), Repr::Vector(_)) if m.is_empty() => {
                let rt = rt();
                quote!(#rt::Vector::new())
            }
            _ => return bug(format!("the constant `{v}` at run time")),
        })
    }

    /// The type an operation on exact numbers that may not be whole is worked in: a
    /// `BigRational` if any side is one, else the `Ratio` of the widest integers among the
    /// sides (each of which the compiler sized to hold the work, `facts::RatBound`).
    fn ratio_compute(reprs: &[&Repr]) -> Repr {
        let mut best: Option<IntTy> = None;
        for r in reprs {
            let t = match r {
                Repr::BigRatio => return Repr::BigRatio,
                Repr::Ratio(t) => *t,
                Repr::Int(t) => t.compute(),
                _ => continue,
            };
            let t = t.max(IntTy::I32);
            best = Some(best.map_or(t, |b| b.max(t)));
        }
        Repr::Ratio(best.unwrap_or(IntTy::I32))
    }

    /// `op` on exact numbers of which one may not be whole (`Ratio` or `BigRational`). The
    /// compiler sized the types so that no step overflows: Rust's own operators are exact.
    fn ratio_prim(&mut self, op: Op, a: &[TermId], r: &Repr, reprs: &[Repr], cx: &Ctx) -> G<TokenStream> {
        let mut sides: Vec<&Repr> = reprs.iter().collect();
        if matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Neg | Op::Abs) {
            sides.push(r);
        }
        let ct = Self::ratio_compute(&sides);
        let int = |r: &Repr| matches!(r, Repr::Int(_));
        // a whole operand of an operation on a `Ratio<T>` is a `T` (`Ratio` has `+`, `*`, …
        // with its integer type on the right)
        let ct_int = match &ct {
            Repr::Ratio(t) => Some(Repr::Int(*t)),
            _ => None,
        };
        let e = match op {
            Op::Add | Op::Sub | Op::Mul | Op::Div => {
                let (ra, rb) = (&reprs[0], &reprs[1]);
                match &ct_int {
                    // a whole number over a whole number: the `Ratio` of the two
                    Some(ti) if op == Op::Div && int(ra) && int(rb) => {
                        let (x, y) = (self.ratio_operand(a[0], ti, cx)?, self.ratio_operand(a[1], ti, cx)?);
                        quote!(::graph_std::Ratio::new(#x, #y))
                    }
                    Some(ti) => {
                        // the whole side on the right (`+` and `*` either way round)
                        let swap = int(ra) && !int(rb) && matches!(op, Op::Add | Op::Mul);
                        let (l, rr) = if swap { (a[1], a[0]) } else { (a[0], a[1]) };
                        let lr = if swap { rb } else { ra };
                        let rr_r = if swap { ra } else { rb };
                        let x = if int(lr) {
                            self.ratio_operand(l, &ct, cx)?
                        } else {
                            self.ratio_operand(l, &ct, cx)?
                        };
                        let y = if int(rr_r) {
                            self.ratio_operand(rr, ti, cx)?
                        } else {
                            self.ratio_operand(rr, &ct, cx)?
                        };
                        match op {
                            Op::Add => quote!((#x + #y)),
                            Op::Sub => quote!((#x - #y)),
                            Op::Mul => quote!((#x * #y)),
                            _ => quote!((#x / #y)),
                        }
                    }
                    None => {
                        let big = Repr::Int(IntTy::I128);
                        if op == Op::Div && int(ra) && int(rb) {
                            let (x, y) = (self.ratio_operand(a[0], &big, cx)?, self.ratio_operand(a[1], &big, cx)?);
                            let (x, y) = (uncast(x), uncast(y));
                            quote!(::graph_std::BigRational::new(
                                ::graph_std::BigInt::from(#x),
                                ::graph_std::BigInt::from(#y)
                            ))
                        } else {
                            let swap = int(ra) && !int(rb) && matches!(op, Op::Add | Op::Mul);
                            let (l, rr) = if swap { (a[1], a[0]) } else { (a[0], a[1]) };
                            let rr_r = if swap { ra } else { rb };
                            let x = self.big_ref(l, cx)?;
                            let y = if int(rr_r) {
                                let y = uncast(self.ratio_operand(rr, &Repr::Int(IntTy::I128), cx)?);
                                quote!(::graph_std::BigInt::from(#y))
                            } else {
                                self.big_ref(rr, cx)?
                            };
                            match op {
                                Op::Add => quote!((#x + #y)),
                                Op::Sub => quote!((#x - #y)),
                                Op::Mul => quote!((#x * #y)),
                                _ => quote!((#x / #y)),
                            }
                        }
                    }
                }
            }
            Op::Neg if ct == Repr::BigRatio => {
                let x = self.big_ref(a[0], cx)?;
                quote!((-#x))
            }
            Op::Neg => {
                let x = self.ratio_operand(a[0], &ct, cx)?;
                quote!((-#x))
            }
            Op::Abs if ct == Repr::BigRatio => {
                let x = self.big_ref(a[0], cx)?;
                quote!(::graph_std::ratio::abs(#x))
            }
            Op::Abs => {
                let x = self.ratio_operand(a[0], &ct, cx)?;
                quote!(::graph_std::ratio::abs(&#x))
            }
            Op::IsWhole => {
                let x = self.expr(a[0], cx, false)?;
                return Ok(quote!(#x.is_integer()));
            }
            Op::Lt | Op::Le | Op::Eq => {
                let (x, y) = if ct == Repr::BigRatio {
                    let (x, y) = (self.big_ref(a[0], cx)?, self.big_ref(a[1], cx)?);
                    return Ok(match op {
                        Op::Lt => quote!(::graph_std::ratio::lt(#x, #y)),
                        Op::Le => quote!(::graph_std::ratio::le(#x, #y)),
                        _ => quote!(::graph_std::ratio::eq(#x, #y)),
                    });
                } else {
                    (self.ratio_operand(a[0], &ct, cx)?, self.ratio_operand(a[1], &ct, cx)?)
                };
                return Ok(match op {
                    Op::Lt => quote!((#x < #y)),
                    Op::Le => quote!((#x <= #y)),
                    _ => quote!((#x == #y)),
                });
            }
            _ => return bug("an operation on exact numbers that are not whole"),
        };
        self.coerce(e, &ct, r)
    }

    /// An operand of an operation on exact numbers, as `to`: a known number written in that
    /// type (not written in its own and converted).
    fn ratio_operand(&mut self, t: TermId, to: &Repr, cx: &Ctx) -> G<TokenStream> {
        if let Term::Const(v) = self.cx.terms[t as usize].clone() {
            let whole = matches!(&v, Value::Num(n) if is_whole(n));
            // a whole number beside a typed one: the literal, its type read from the other
            if let (Value::Num(n), true) = (&v, whole) {
                let lit: TokenStream = n.to_integer().to_string().parse().unwrap();
                let lit = if n.is_negative() { quote!((#lit)) } else { lit };
                return Ok(match to {
                    Repr::Ratio(_) => quote!(::graph_std::Ratio::from_integer(#lit)),
                    Repr::BigRatio => {
                        quote!(::graph_std::BigRational::from_integer(::graph_std::BigInt::from(#lit)))
                    }
                    _ => lit,
                });
            }
            if matches!(&v, Value::Num(_)) && (matches!(to, Repr::Ratio(_) | Repr::BigRatio) || whole) {
                return self.const_expr(&v, to);
            }
        }
        self.expr_as(t, to, cx)
    }

    /// A `BigRational` operand, borrowed: read in place when it is one already.
    fn big_ref(&mut self, t: TermId, cx: &Ctx) -> G<TokenStream> {
        if self.repr(t)? == Repr::BigRatio && !matches!(self.cx.terms[t as usize], Term::Const(_)) {
            return self.expr_ref(t, cx);
        }
        let e = self.ratio_operand(t, &Repr::BigRatio, cx)?;
        Ok(quote!((&#e)))
    }

    fn compute_ty(reprs: &[&Repr]) -> IntTy {
        let mut best = IntTy::I32;
        for r in reprs {
            if let Repr::Int(t) = r {
                let c = t.compute();
                if c > best {
                    best = c;
                }
            }
        }
        best
    }

    /// The operation `t` written as `e`, with each known operand the program wrote as a name
    /// (`cal.offset`) read as a constant of that name (`CAL_OFFSET`), declared once in the
    /// module. A literal the program writes stays a literal.
    fn named_operands(&mut self, t: TermId, args: &[TermId], mut e: TokenStream) -> TokenStream {
        for (i, x) in args.iter().enumerate() {
            let Some(name) = self.cx.operand_names.get(&(t, i as u8)).cloned() else {
                continue;
            };
            let want = match &self.cx.terms[*x as usize] {
                Term::Const(Value::Num(n)) => graph_compiler::value::rat_to_f64(n),
                Term::Const(Value::F64(f)) => *f,
                Term::Const(Value::F32(f)) => *f as f64,
                _ => continue,
            };
            let Some((lit, ty)) = first_number(&e, want) else {
                continue;
            };
            let base = upper_snake(&name.replace(['.', ' '], "_"));
            let base = if base.starts_with(|c: char| c.is_ascii_digit()) {
                format!("K_{base}")
            } else {
                base
            };
            // one name, one value: another value of the same name takes a number
            let key = format!("{ty}={lit}");
            let mut id = base.clone();
            let mut k = 2;
            loop {
                match self.names.named_consts.get(&id) {
                    Some(v) if *v == key => break,
                    Some(_) => {
                        id = format!("{base}_{k}");
                        k += 1;
                    }
                    None => {
                        self.names.named_consts.insert(id.clone(), key.clone());
                        let (n, tt) = (format_ident!("{}", id), format_ident!("{}", ty));
                        let lit: TokenStream = lit.parse().unwrap();
                        let doc = (!name.contains(' ')).then(|| format!(" `{name}`"));
                        let doc = doc.map(|d| quote!(#[doc = #d]));
                        self.out.helpers.push(quote!(#doc const #n: #tt = #lit;));
                        break;
                    }
                }
            }
            e = replace_number(e, &lit, &format_ident!("{}", id));
        }
        e
    }

    /// What a value is called in Rust: the field the program reads it through, or `s` and
    /// its number.
    fn term_name(&self, t: TermId) -> String {
        match self.cx.term_names.get(&t) {
            Some(n)
                if n.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    && n.starts_with(|c: char| c.is_ascii_lowercase()) =>
            {
                if is_keyword(n) {
                    format!("{n}_")
                } else {
                    n.clone()
                }
            }
            _ => format!("s{t}"),
        }
    }

    /// Where a slot is read: a local of a template (an `Option`), or the struct's field (an
    /// `Option` only when it may hold no value), or a local of `new`.
    fn slot_place(&self, t: TermId, cx: &Ctx) -> (TokenStream, bool) {
        if cx.tpl.is_some() {
            let v = self
                .tpls
                .tpl_locals
                .get(&t)
                .cloned()
                .unwrap_or_else(|| format_ident!("s{}", t));
            return (quote!(#v), self.tpls.tpl_slot_opt.contains(&t));
        }
        let v = self
            .names
            .slot_names
            .get(&t)
            .cloned()
            .unwrap_or_else(|| format_ident!("s{}", t));
        let opt = self.slot_opt.contains(&t);
        if self.lazy && !cx.locals {
            return (quote!(self.#v()), false);
        }
        if cx.locals {
            self.locals.local_reads.borrow_mut().insert(Err(t));
            (quote!(#v), opt)
        } else {
            (quote!(self.#v), opt)
        }
    }

    /// The value of a slot: copied when its Rust type is `Copy`, else cloned.
    fn slot_read(&mut self, t: TermId, cx: &Ctx) -> TokenStream {
        let (v, opt) = self.slot_place(t, cx);
        if cx.tpl.is_some() && self.ref_slots.contains(&t) {
            return quote!(#v.clone());
        }
        let copy = self.repr(t).is_ok_and(|r| self.is_copy(&r));
        if self.lazy && !cx.locals && cx.tpl.is_none() {
            // (a text's getter lends a `&str`)
            let text = self.repr(t).is_ok_and(|r| r == Repr::Str);
            return match (copy, text) {
                (true, _) => v,
                (false, true) => quote!(#v.to_owned()),
                (false, false) => quote!(#v.clone()),
            };
        }
        match (opt, copy) {
            (true, true) => quote!(#v.expect("slot evaluated")),
            (true, false) => quote!(#v.clone().expect("slot evaluated")),
            (false, true) => quote!(#v),
            (false, false) if cx.locals && self.locals.moved_locals.contains(&t) => quote!(#v),
            (false, false) => quote!(#v.clone()),
        }
    }

    /// An input, read where it is kept.
    fn port_place(&self, i: usize, cx: &Ctx) -> TokenStream {
        let p = self
            .port_fields
            .get(i)
            .cloned()
            .unwrap_or_else(|| format_ident!("p_{}", cx.ports[i].name));
        if self.lazy && !cx.locals && cx.tpl.is_none() {
            let user = Ident::new(&cx.ports[i].name, cx.ports[i].span);
            return if self.port_nt.contains_key(&i) {
                quote!(self.inputs.#user.0)
            } else {
                quote!(self.inputs.#user)
            };
        }
        // (an input kept as a `NonZero…` is read as its number)
        let get = if self.nonzero.contains_key(&i) && cx.tpl.is_none() {
            quote!(.get())
        } else {
            quote!()
        };
        if cx.locals {
            self.locals.local_reads.borrow_mut().insert(Ok(i));
            quote!(#p #get)
        } else {
            quote!(self.#p #get)
        }
    }

    /// An expression of type `&T` for the value of `t`, read in place where it is kept (an
    /// input, a slot, a parameter) rather than copied: for `view`, `look` and the like.
    /// `select(x <= y, x, y)` (or `<`) on whole numbers is the smaller of the two, `(x, y,
    /// true)`, and `select(x <= y, y, x)` the larger, `(x, y, false)`. (Whole numbers only: a
    /// float's `min` does not choose as the test does when one is NaN.)
    fn min_max(&self, c: TermId, a: TermId, b: TermId, r: &Repr) -> Option<(TermId, TermId, bool)> {
        let (Repr::Int(_), Term::Prim(Op::Le | Op::Lt, v)) = (r, &self.cx.terms[c as usize]) else { return None };
        let [x, y] = v.as_slice() else { return None };
        // (the same term, or one written the same: a constant met twice)
        let same = |p: TermId, q: TermId| p == q || self.cx.terms[p as usize] == self.cx.terms[q as usize];
        if same(a, *x) && same(b, *y) {
            Some((*x, *y, true))
        } else if same(a, *y) && same(b, *x) {
            Some((*x, *y, false))
        } else {
            None
        }
    }

    fn expr_ref(&mut self, t: TermId, cx: &Ctx) -> G<TokenStream> {
        if let Some((_, e)) = self.locals.ref_subst.iter().rev().find(|(x, _)| *x == t) {
            return Ok(e.clone());
        }
        // inside an arm of a `match` on a choice of values, the arm's value: borrowed there;
        // elsewhere the variant proven to be there, borrowed
        if let Term::Cast(x) = self.cx.terms[t as usize] {
            let bound = self.locals.choice_bind.iter().rev().find(|b| b.0 == x).cloned();
            if let Some((_, read, vr)) = bound {
                if self.repr(t).is_ok_and(|r| r == vr) && !self.is_copy(&vr) {
                    let mut it = read.into_iter();
                    if let Some(b) = it.next() {
                        return Ok(quote!(#b));
                    }
                }
            } else if let Some(e) = self.variant_ref(t, x, cx)? {
                return Ok(e);
            }
        }
        let in_ref_tpl = cx.tpl.is_some_and(|x| self.tpls.ref_tpls.contains(&x));
        if let Some(j) = cx.leaves.iter().position(|x| *x == t) {
            // in a loop's body a captured value not `Copy` is given by reference
            if in_ref_tpl && !self.repr(t).is_ok_and(|r| self.is_copy(&r)) {
                let c = format_ident!("c{}", j);
                return Ok(quote!(#c));
            }
            let e = self.expr(t, cx, false)?;
            return Ok(quote!((&#e)));
        }
        if cx.plan.slots.contains(&t) {
            let (v, opt) = self.slot_place(t, cx);
            if cx.tpl.is_some() && self.ref_slots.contains(&t) {
                return Ok(quote!(#v));
            }
            // in a value's own `fn`, a slot not `Copy` is given by reference (unless it is
            // worked out there)
            let by_ref = cx.locals
                && !self.locals.owned_locals.contains(&t)
                && !self.repr(t).is_ok_and(|r| self.is_copy(&r));
            return Ok(if opt {
                quote!(#v.as_ref().expect("slot evaluated"))
            } else if by_ref {
                quote!(#v)
            } else {
                quote!((&#v))
            });
        }
        match self.cx.terms[t as usize].clone() {
            Term::Port(i) if cx.tpl.is_none() => {
                let p = self.port_place(i, cx);
                let by_ref = cx.locals && !self.repr(t).is_ok_and(|r| self.is_copy(&r));
                Ok(if by_ref { quote!(#p) } else { quote!((&#p)) })
            }
            Term::Param(_, i) => {
                let p = format_ident!("p{}", i);
                if in_ref_tpl && !self.repr(t).is_ok_and(|r| self.is_copy(&r)) {
                    Ok(quote!(#p))
                } else {
                    Ok(quote!((&#p)))
                }
            }
            // a map's value at a proven key, read where the map keeps it
            Term::Prim(Op::MapAt, a)
                if matches!(self.repr(a[0])?, Repr::Map(_, ref vr) | Repr::HashMap(_, ref vr) if **vr == self.repr(t)?)
                    && !(cx.plan.slots.contains(&t) && cx.tpl.is_none()) =>
            {
                let m = self.expr_ref(a[0], cx)?;
                let (Repr::Map(kr, _) | Repr::HashMap(kr, _)) = self.repr(a[0])? else {
                    unreachable!()
                };
                let k = if self.repr(a[1])? == *kr {
                    self.expr_ref(a[1], cx)?
                } else {
                    let e = self.expr_as(a[1], &kr, cx)?;
                    quote!(&#e)
                };
                Ok(quote!(#m.get(#k).expect("key proven present")))
            }
            // a member of a record, read where the record is (nothing copied)
            Term::Field(x, k)
                if !self.list_store(x)
                    && self.struct_store(x).is_none()
                    && matches!(&*self.cx.term_desc[x as usize], Desc::VecT(..)) =>
            {
                let idx = k
                    .as_num()
                    .and_then(|n| usize::try_from(n.to_integer()).ok());
                match (idx, self.repr(x)?, self.repr(t)?) {
                    (Some(idx), Repr::Tuple(rs), r) if rs.get(idx) == Some(&r) => {
                        let xe = self.expr_ref(x, cx)?;
                        let lit = Literal::usize_unsuffixed(idx);
                        Ok(quote!((&(#xe).#lit)))
                    }
                    (Some(idx), Repr::Array(e, _), r) if *e == r => {
                        let xe = self.expr_ref(x, cx)?;
                        let lit = Literal::usize_unsuffixed(idx);
                        Ok(quote!((&(#xe)[#lit])))
                    }
                    _ => {
                        let e = self.expr(t, cx, false)?;
                        Ok(quote!((&#e)))
                    }
                }
            }
            _ => {
                let e = self.expr(t, cx, false)?;
                Ok(quote!((&#e)))
            }
        }
    }

    fn store(&self, cx: &Ctx) -> TokenStream {
        if cx.tpl.is_some() {
            quote!(&mut *st)
        } else if cx.locals {
            self.locals.local_memo.set(true);
            quote!(&mut *memo)
        } else {
            quote!(&mut self.memo)
        }
    }

    fn expr_as(&mut self, t: TermId, to: &Repr, cx: &Ctx) -> G<TokenStream> {
        if let Term::Const(v) = &self.cx.terms[t as usize] {
            let v = v.clone();
            if let Some(e) = self.tag_into_store(&v, to) {
                return Ok(e);
            }
            // a constant is written at the type it is used at, so nothing is converted while
            // the program runs (`2i64`, not `(2i32 as i64)`)
            if matches!(
                (&v, to),
                (Value::Num(_), Repr::Int(_)) | (Value::F64(_), Repr::F64)
            ) {
                if let Ok(e) = self.const_expr(&v, to) {
                    return Ok(e);
                }
            }
        }
        // inside an arm of a `match` on a choice of values: the arm's value, bound
        let x = {
            let mut x = t;
            while let Term::Cast(y) = self.cx.terms[x as usize] {
                x = y;
            }
            x
        };
        if let Some((_, read, vr)) = self.locals.choice_bind.iter().rev().find(|b| b.0 == x) {
            let (read, vr) = (read.clone(), vr.clone());
            if self.repr(x).is_ok_and(|xr| xr != *to) {
                return self.coerce(read, &vr, to);
            }
        }
        let from = self.repr(t)?;
        // (round 5) a choice between values that ends in a wider choice of stores is made
        // there: each branch is built in the `enum` it ends in, not in its own and converted
        if from != *to
            && !cx.plan.slots.contains(&t)
            && matches!(self.cx.terms[t as usize], Term::Select(..))
            && self.is_choice_store(&from)
            && self.is_choice_store(to)
        {
            self.select_as = Some((t, to.clone()));
            let e = self.expr(t, cx, false);
            // (a way of writing it that never asked for its Rust form: converted as before)
            let unused = self.select_as.take().is_some();
            let e = e?;
            return if unused { self.coerce(e, &from, to) } else { Ok(e) };
        }
        let e = self.expr(t, cx, false)?;
        self.coerce(e, &from, to)
    }

    /// Whether values of this Rust form are kept by an `enum` of a choice of stores or
    /// values (not an `Option`, a map or a list).
    fn is_choice_store(&self, r: &Repr) -> bool {
        matches!(r, Repr::Extern(id) if self.stores.get(id).is_some_and(|s| matches!(s.kind, book::InfoKind::Enum(_) | book::InfoKind::Choice(..))))
    }

    fn tag_test(&mut self, e: TokenStream, r: &Repr, key: TagKey) -> G<TokenStream> {
        let id = match key {
            TagKey::User(id) => Some(id),
            _ => None,
        };
        Ok(match r {
            Repr::Bool => {
                if id == Some(self.cx.t_true.id) {
                    quote!(#e)
                } else if id == Some(self.cx.t_false.id) {
                    quote!((!#e))
                } else {
                    quote!(false)
                }
            }
            Repr::Unit(k) => {
                let b = id == Some(*k);
                quote!(#b)
            }
            Repr::Int(_) => {
                let b = key == TagKey::Rational;
                quote!(#b)
            }
            _ => quote!(true),
        })
    }

    /// The Rust expression for a term, of the term's own representation.
    fn expr(&mut self, t: TermId, cx: &Ctx, root: bool) -> G<TokenStream> {
        if let Some((_, e)) = self.locals.subst.iter().find(|(x, _)| *x == t) {
            return Ok(e.clone());
        }
        if let Some((_, e)) = self.locals.ref_subst.iter().rev().find(|(x, _)| *x == t) {
            return Ok(quote!(#e.clone()));
        }
        // `flag or x` with the flag folded into a map: `x`
        if let Term::Select(c, _, b) = self.cx.terms[t as usize] {
            if self.refuse.false_terms.contains(&c) && (root || !cx.plan.slots.contains(&t)) {
                return self.expr(b, cx, root);
            }
        }
        if let Some(j) = cx.leaves.iter().position(|x| *x == t) {
            let c = format_ident!("c{}", j);
            let copy = self.repr(t).is_ok_and(|r| self.is_copy(&r));
            return Ok(if copy { quote!(#c) } else { quote!(#c.clone()) });
        }
        let term = self.cx.terms[t as usize].clone();
        if let (Some((fc, side)), Term::Select(c, a, b)) = (self.refuse.fixed_cond, &term) {
            if fc == *c && self.in_const {
                return self.expr(if side { *a } else { *b }, cx, root);
            }
        }
        if !root && cx.plan.slots.contains(&t) {
            return Ok(self.slot_read(t, cx));
        }
        let r = match self.select_as.take() {
            Some((x, r)) if x == t => r,
            other => {
                self.select_as = other;
                self.repr(t)?
            }
        };
        let copy = self.is_copy(&r);
        // a value with nothing unknown in it (a list, a struct, an alternative) is built once,
        // by Rust, when compiling: at run time it is a copy of the constant
        if !self.in_const && !copy && matches!(term, Term::MkRecord(_) | Term::Cast(_)) {
            match self.known_but(t, cx) {
                Some(None) => {
                    self.in_const = true;
                    let e = self.expr(t, cx, root);
                    self.in_const = false;
                    let e = e?;
                    return Ok(if const_capable(&e) {
                        quote!(const { #e })
                    } else {
                        e
                    });
                }
                // known but for one choice: a constant for each side, and the choice
                // between the two constants
                Some(Some(c)) if self.refuse.fixed_cond.is_none() => {
                    let ce = self.expr_as(c, &Repr::Bool, cx)?;
                    self.in_const = true;
                    self.refuse.fixed_cond = Some((c, true));
                    let a = self.expr(t, cx, root);
                    self.refuse.fixed_cond = Some((c, false));
                    let b = self.expr(t, cx, root);
                    self.refuse.fixed_cond = None;
                    self.in_const = false;
                    let (a, b) = (a?, b?);
                    if const_capable(&a) && const_capable(&b) {
                        return Ok(quote!((if #ce { const { #a } } else { const { #b } })));
                    }
                }
                _ => {}
            }
        }
        match term {
            // a value of a `Copy` type is copied; any other is cloned
            Term::Port(i) => {
                let p = self.port_place(i, cx);
                Ok(if copy { quote!(#p) } else { quote!(#p.clone()) })
            }
            Term::Param(_, i) => {
                let p = format_ident!("p{}", i);
                Ok(if copy { quote!(#p) } else { quote!(#p.clone()) })
            }
            Term::Sym(_) => bug("a proof symbol in the residual program"),
            Term::Const(v) => self.const_expr(&v, &r),
            Term::Select(c, a, b) if self.alt_test(c).is_some() => {
                self.alt_match(t, c, a, b, &r, cx)
            }
            Term::Select(..) if self.variant_or(t).is_some() => self.variant_or_match(t, cx),
            // inside an arm that knows which variant `x` is: a test of it is known
            Term::Select(c, a, b) if self.known_variant_test(c).is_some() => {
                let pick = if self.known_variant_test(c).unwrap() { a } else { b };
                self.expr_as(pick, &r, cx)
            }
            Term::TagIs(..) | Term::Prim(Op::Eq, _) if self.known_variant_test(t).is_some() => {
                let k = self.known_variant_test(t).unwrap();
                Ok(quote!(#k))
            }
            Term::Select(c, a, b) if self.variant_guard(c).is_some() => {
                self.variant_guard_match(c, a, b, &r, cx)
            }
            Term::Select(c, a, b) if self.choice_test(c).is_some() => {
                self.choice_match(c, a, b, &r, cx)
            }
            // `x: T` of a sum, difference or product of two `T`s, else another value: Rust's
            // checked operation (`None` exactly when the answer is not a `T`)
            Term::Select(c, a, b) if self.checked_op(c, a).is_some() => {
                let (op, p, q, ty, cast) = self.checked_op(c, a).unwrap();
                let tr = Repr::Int(ty);
                let (pe, qe) = (self.expr_as(p, &tr, cx)?, self.expr_as(q, &tr, cx)?);
                let be = self.expr_as(b, &r, cx)?;
                let m = format_ident!("checked_{}", op);
                // the sum read as a `T` is the checked answer (at the type it is read at)
                let read = match self.repr(cast)? {
                    Repr::Int(u) if u == ty => quote!(__t),
                    cr => {
                        let ct = self.ty(&cr);
                        quote!((__t as #ct))
                    }
                };
                self.locals.subst.push((cast, read));
                let some = self.expr_as(a, &r, cx);
                self.locals.subst.pop();
                let some = some?;
                Ok(quote!((match #pe.#m(#qe) { Some(__t) => #some, None => #be })))
            }
            // the same replacements of a looked-up text or another: one lookup, replaced as
            // it is written
            Term::Select(c, a, b)
                if r == Repr::Str
                    && self.lookup_miss(c).is_some()
                    && matches!((self.replace_chain(a), self.replace_chain(b)),
                        (Some((_, pa)), Some((_, pb))) if pa == pb) =>
            {
                match self.display_arg(t, false, cx)? {
                    Some(m) => Ok(quote!(#m.to_string())),
                    None => bug("a looked-up text"),
                }
            }
            // `a or b` of a value kept as an `Option`: its `unwrap_or`
            Term::Select(c, d, v) if self.otherwise_of(c, v).is_some() => {
                let x = self.otherwise_of(c, v).unwrap();
                self.unwrap_or(x, d, &r, cx)
            }
            // what a lookup found, or another value when it found nothing: one lookup, matched
            Term::Select(c, d, v)
                if self.lookup_miss(c).is_some_and(|(m, k)| {
                        matches!(&self.cx.terms[v as usize], Term::Prim(Op::MapAt, x) if x[0] == m && x[1] == k)
                    })
                    && matches!(self.repr(self.lookup_miss(c).unwrap().0)?, Repr::HashMap(..) | Repr::Map(..)) =>
            {
                let (m, k) = self.lookup_miss(c).unwrap();
                let (Repr::Map(_, vr) | Repr::HashMap(_, vr)) = self.repr(m)? else {
                    unreachable!()
                };
                // (a lookup shared by a clause is a `let` of it; one read alone is looked up
                // where it is)
                let g = if cx.locals || cx.tpl.is_some() {
                    self.got(m, k, cx)?
                } else {
                    let (me, ke) = (self.expr_ref(m, cx)?, self.lookup_key(m, k, cx)?);
                    quote!(#me.get(#ke))
                };
                let some = self.coerce(quote!(__x.clone()), &vr, &r)?;
                let de = self.expr_as(d, &r, cx)?;
                // the value found, copied, or the other one
                if some.to_string() == quote!(__x.clone()).to_string() {
                    // (a `Copy` value copied, and a known other value given as it is)
                    let copy = self.is_copy(&vr);
                    let known = matches!(self.cx.terms[d as usize], Term::Const(_));
                    return Ok(match (copy, known) {
                        (true, true) => quote!(#g.copied().unwrap_or(#de)),
                        (true, false) => quote!(#g.copied().unwrap_or_else(|| #de)),
                        (false, _) => quote!(#g.cloned().unwrap_or_else(|| #de)),
                    });
                }
                Ok(quote!((match #g { Some(__x) => #some, None => #de })))
            }
            // a test that a whole number is in a range is a range pattern, and a choice by
            // ranges of one number a `match` with range arms
            // a choice on whether the pairs of a map made in one pass give a name two
            // values: a `match` on the map made, `None` or `Some(map)`
            Term::Select(c, a, b) if self.option_guard(c).is_some() => {
                let (m, unique_is_a) = self.option_guard(c).unwrap();
                let (lent, made) = if cx.plan.slots.contains(&m) {
                    let (v, _) = self.slot_place(m, cx);
                    (true, v)
                } else {
                    (false, self.expr(m, cx, true)?)
                };
                let (found, missing) = if unique_is_a { (a, b) } else { (b, a) };
                let me = format_ident!("__map");
                self.locals.ref_subst.push((m, if lent { quote!(#me) } else { quote!((&#me)) }));
                let fe = self.expr_as(found, &r, cx);
                self.locals.ref_subst.pop();
                let fe = fe?;
                let ne = self.expr_as(missing, &r, cx)?;
                Ok(quote!((match #made { None => #ne, Some(#me) => #fe })))
            }
            // a choice on a list being at least `n` long whose taken side reads members at
            // known places from either end (and how many are between): a slice pattern,
            // `match xs { [a, rest @ .., b] => …, _ => … }`
            Term::Select(c, a, b) if self.slice_arm(c, a).is_some() => {
                let (xs, n, front, back, rest) = self.slice_arm(c, a).unwrap();
                let xe = self.expr_ref(xs, cx)?;
                let xr = self.repr(xs)?;
                let el = self.list_elem_repr(&xr).unwrap();
                let copy_el = self.is_copy(&el);
                let read = |n: &Ident| if copy_el { quote!(*#n) } else { quote!(#n.clone()) };
                let (f, g) = (front.len(), back.len());
                let mut pats: Vec<TokenStream> = Vec::new();
                let mut subst: Vec<(TermId, TokenStream)> = Vec::new();
                let mut lent: Vec<(TermId, TokenStream)> = Vec::new();
                let mut bind = |g: &mut Self, terms: &[TermId], at: String| -> G<TokenStream> {
                    if terms.is_empty() {
                        return Ok(quote!(_));
                    }
                    let n = format_ident!("__{}", at);
                    for u in terms {
                        let ur = g.repr(*u)?;
                        // (a member is read where the pattern binds it: copied if `Copy`)
                        if ur == el {
                            lent.push((*u, quote!(#n)));
                            if copy_el {
                                subst.push((*u, read(&n)));
                            }
                        } else {
                            let e = g.coerce(read(&n), &el, &ur)?;
                            subst.push((*u, e));
                        }
                    }
                    Ok(quote!(#n))
                };
                for (i, ts) in front.iter().enumerate() {
                    pats.push(bind(self, ts, format!("at{i}"))?);
                }
                let mut back_pats = Vec::new();
                for (j, ts) in back.iter().enumerate().rev() {
                    back_pats.push(bind(self, ts, format!("back{j}"))?);
                }
                for _ in f + g..n {
                    pats.push(quote!(_));
                }
                let rest_name = format_ident!("__rest");
                if rest.is_empty() {
                    pats.push(quote!(..));
                } else {
                    pats.push(quote!(#rest_name @ ..));
                    for u in &rest {
                        let ur = self.repr(*u)?;
                        let ty = self.ty(&ur);
                        subst.push((*u, quote!((#rest_name.len() as #ty))));
                    }
                }
                pats.extend(back_pats);
                let (depth, ref_depth) = (self.locals.subst.len(), self.locals.ref_subst.len());
                self.locals.subst.extend(subst);
                self.locals.ref_subst.extend(lent);
                let ae = self.expr_as(a, &r, cx);
                self.locals.subst.truncate(depth);
                self.locals.ref_subst.truncate(ref_depth);
                let ae = ae?;
                let be = self.expr_as(b, &r, cx)?;
                Ok(quote!((match (#xe).as_slice() { [#(#pats),*] => #ae, _ => #be })))
            }
            // one number among some known numbers and ranges, however its `or`s nest:
            // `matches!(c.user, 3 | 5 | 8)`
            Term::Select(..) if r == Repr::Bool && self.num_among(t, cx).is_some() => {
                let (x, rgs) = self.num_among(t, cx).unwrap();
                let Ok(Repr::Int(it)) = self.repr(x) else { unreachable!() };
                let pats: Vec<TokenStream> = rgs
                    .into_iter()
                    .map(|rg| {
                        // (a pattern of `matches!` may not start with `..=`)
                        if rg.0.is_none() && rg.1.is_some() {
                            let ty = self.ty(&Repr::Int(it));
                            let h = range_pattern((rg.1, rg.1), it);
                            quote!(#ty::MIN..=#h)
                        } else {
                            range_pattern(rg, it)
                        }
                    })
                    .collect();
                let xe = self.expr(x, cx, false)?;
                Ok(quote!(matches!(#xe, #(#pats)|*)))
            }
            // the smaller or the larger of two whole numbers (a part's end cut at the list's
            // end, `select(a <= len, a, len)`): `a.min(len)`, `a.max(b)`, as Rust writes them
            Term::Select(c, a, b) if self.min_max(c, a, b, &r).is_some() => {
                let (x, y, m) = self.min_max(c, a, b, &r).unwrap();
                let (xe, ye) = (self.expr_as(x, &r, cx)?, self.expr_as(y, &r, cx)?);
                Ok(if m { quote!(#xe.min(#ye)) } else { quote!(#xe.max(#ye)) })
            }
            Term::Select(c, a, b) if self.int_range(c).is_some() => {
                let (x, _) = self.int_range(c).unwrap();
                let xr = self.repr(x)?;
                let Repr::Int(it) = xr else { unreachable!() };
                // one number in one of some ranges: `matches!(d, 1..=3 | 7..=9)`
                if r == Repr::Bool && self.cx.term_const_bool(a) == Some(true) {
                    let (_, rg) = self.int_range(c).unwrap();
                    // a pattern of `matches!` may not start with `..=`: from the type's least
                    let first = if rg.0.is_none() && rg.1.is_some() {
                        let ty = self.ty(&Repr::Int(it));
                        let h = range_pattern((rg.1, rg.1), it);
                        quote!(#ty::MIN..=#h)
                    } else {
                        range_pattern(rg, it)
                    };
                    let mut pats = vec![first];
                    let mut rest = b;
                    let done = loop {
                        if self.cx.term_const_bool(rest) == Some(false) {
                            break true;
                        }
                        if let Some((y, rg)) = self.int_range(rest) {
                            if y == x {
                                pats.push(range_pattern(rg, it));
                                break true;
                            }
                        }
                        match self.cx.terms[rest as usize].clone() {
                            Term::Select(c2, a2, b2)
                                if self.cx.term_const_bool(a2) == Some(true)
                                    && !cx.plan.slots.contains(&rest)
                                    && self.int_range(c2).is_some_and(|(y, _)| y == x) =>
                            {
                                let (_, rg) = self.int_range(c2).unwrap();
                                pats.push(range_pattern(rg, it));
                                rest = b2;
                            }
                            _ => break false,
                        }
                    };
                    if done && pats.len() > 1 {
                        let xe = self.expr(x, cx, false)?;
                        return Ok(quote!(matches!(#xe, #(#pats)|*)));
                    }
                }
                if r == Repr::Bool
                    && self.cx.term_const_bool(b) == Some(false)
                    && self.int_range(t).is_some_and(|(y, _)| y == x)
                {
                    let (_, rg) = self.int_range(t).unwrap();
                    let xe = self.expr(x, cx, false)?;
                    let pat = range_pattern(rg, it);
                    return Ok(quote!(matches!(#xe, #pat)));
                }
                let mut arms = Vec::new();
                let (mut c, mut a, mut b) = (c, a, b);
                loop {
                    let (_, rg) = self.int_range(c).unwrap();
                    let pat = range_pattern(rg, it);
                    let ae = self.expr_as(a, &r, cx)?;
                    arms.push(quote!(#pat => #ae,));
                    match self.cx.terms[b as usize].clone() {
                        Term::Select(c2, a2, b2)
                            if !cx.plan.slots.contains(&b)
                                && self.int_range(c2).is_some_and(|(y, _)| y == x) =>
                        {
                            (c, a, b) = (c2, a2, b2);
                        }
                        _ => break,
                    }
                }
                let be = self.expr_as(b, &r, cx)?;
                let xe = self.expr(x, cx, false)?;
                if arms.len() == 1 {
                    let ce = self.expr_as(c, &Repr::Bool, cx)?;
                    let ae = self.expr_as(a, &r, cx)?;
                    return Ok(quote!((if #ce { #ae } else { #be })));
                }
                Ok(quote!((match #xe { #(#arms)* _ => #be })))
            }
            // one text among some known texts: `matches!(k.as_str(), "x" | "y")`, as one
            // number in some ranges is
            Term::Select(..) if r == Repr::Bool && self.text_among(t, cx).is_some() => {
                let (x, lits) = self.text_among(t, cx).unwrap();
                let xe = self.expr(x, cx, false)?;
                Ok(quote!(matches!(#xe.as_str(), #(#lits)|*)))
            }
            // a choice by which of some texts one text is (`s[k]` with `k` one of some
            // names, a `match` on a text): a `match` on the `str`, one arm a text
            Term::Select(c, a, b) if r != Repr::Bool && self.text_arms(t, cx).is_some() => {
                let (x, arms, rest) = self.text_arms(t, cx).unwrap();
                let _ = (c, a, b);
                let mut out = Vec::new();
                for (lit, v) in arms {
                    let ve = self.expr_as(v, &r, cx)?;
                    out.push(quote!(#lit => #ve,));
                }
                let re = self.expr_as(rest, &r, cx)?;
                let xe = self.expr(x, cx, false)?;
                Ok(quote!((match #xe.as_str() { #(#out)* _ => #re })))
            }
            Term::Select(c, a, b) => {
                let ce = self.expr_as(c, &Repr::Bool, cx)?;
                // `c and a`, `c or b` written as Rust writes them
                if r == Repr::Bool {
                    match (self.cx.term_const_bool(a), self.cx.term_const_bool(b)) {
                        (Some(true), Some(false)) => return Ok(quote!(#ce)),
                        (Some(false), Some(true)) => return Ok(negate(ce)),
                        (_, Some(false)) => {
                            let ae = self.expr_as(a, &r, cx)?;
                            // a test that always holds at run time (a number is a number)
                            if ce.to_string() == "true" {
                                return Ok(ae);
                            }
                            return Ok(quote!((#ce && #ae)));
                        }
                        (Some(true), _) => {
                            let be = self.expr_as(b, &r, cx)?;
                            return Ok(quote!((#ce || #be)));
                        }
                        _ => {}
                    }
                }
                let (ae, be) = (self.expr_as(a, &r, cx)?, self.expr_as(b, &r, cx)?);
                Ok(quote!((if #ce { #ae } else { #be })))
            }
            // which of some sets of lists a value of a choice of them is
            Term::TagIs(x, TagKey::Alt(_)) if self.choice_test(t).is_some() => {
                let (_, j) = self.choice_test(t).unwrap();
                self.variant_test(x, j, cx)
            }
            Term::TagIs(x, key) if self.choice_tag_test(x, key, cx).is_some() => {
                self.choice_tag_test(x, key, cx).unwrap()
            }
            Term::Prim(Op::Eq, args)
                if args.len() == 2 && self.choice_eq(args[0], args[1], cx).is_some() =>
            {
                self.choice_eq(args[0], args[1], cx).unwrap()
            }
            Term::TagIs(x, TagKey::Alt(i)) if self.enum_store(x).is_some() => {
                let (path, alts) = self.enum_store(x).unwrap();
                let xe = self.expr_ref(x, cx)?;
                let look = self.look_ty(&path.0);
                let v = alts[i].clone();
                if self.plain_store(x) {
                    return Ok(quote!(matches!(#xe, #look::#v(_))));
                }
                Ok(quote!(
                    matches!(::graph_std::Store::look(#xe), #look::#v(_))
                ))
            }
            Term::TagIs(x, key) => {
                let (xe, xr) = (self.expr(x, cx, false)?, self.repr(x)?);
                self.tag_test(xe, &xr, key)
            }
            Term::KeyIn(m, k) => {
                let (me, mr) = (self.expr_ref(m, cx)?, self.repr(m)?);
                match &mr {
                    Repr::Map(kr, _) | Repr::HashMap(kr, _) => {
                        let ke = self.const_expr(&k, kr)?;
                        Ok(quote!(#me.contains_key(&#ke)))
                    }
                    _ => Ok(quote!(true)),
                }
            }
            // the same as a known Bool: the value, or its negation
            Term::Same(a, b)
                if self.cx.term_const_bool(a).is_some() || self.cx.term_const_bool(b).is_some() =>
            {
                let (k, x) = match self.cx.term_const_bool(a) {
                    Some(k) => (k, b),
                    None => (self.cx.term_const_bool(b).unwrap(), a),
                };
                let xe = self.expr_as(x, &Repr::Bool, cx)?;
                Ok(if k { quote!(#xe) } else { quote!((!#xe)) })
            }
            Term::Same(a, b) => {
                let (ra, rb) = (self.repr(a)?, self.repr(b)?);
                let target = if ra == rb {
                    ra.clone()
                } else if self.coerce(quote!(x), &rb, &ra).is_ok() {
                    ra.clone()
                } else {
                    rb.clone()
                };
                let (ae, be) = (self.expr_as(a, &target, cx)?, self.expr_as(b, &target, cx)?);
                let f = self.same_fn(&target)?;
                Ok(quote!(#f(&#ae, &#be)))
            }
            Term::MkRecord(es) if self.struct_store(t).is_some() => {
                self.make_store_value(t, &es, cx)
            }
            Term::MkRecord(es) if self.list_store(t) => self.make_list_value(t, &es, cx),
            Term::MkRecord(es) => {
                let Repr::Tuple(rs) = &r else {
                    return bug("a record that is not a tuple");
                };
                let mut parts = Vec::new();
                for ((_, e), er) in es.iter().zip(rs) {
                    parts.push(self.expr_as(*e, er, cx)?);
                }
                Ok(quote!((#(#parts,)*)))
            }
            Term::Field(x, k) if self.list_store(x) => self.list_at(x, &k, &r, cx),
            // a position that may be past either end: the member there, or `None`
            Term::Prim(Op::At, args) => self.list_at_or_none(args[0], args[1], &r, cx),
            // a position worked out as the program runs, proven in the list
            Term::Prim(Op::Index, args) if self.list_store(args[0]) => {
                let xr = self.repr(args[0])?;
                let Some(el) = self.list_elem_repr(&xr).filter(|_| self.default_list_repr(&xr)) else {
                    return Err(Error::new("E-UNSUPPORTED", self.span, "not built yet: a position worked out as the program runs, in a list kept by a store of your own"));
                };
                let xe = self.expr_ref(args[0], cx)?;
                let i = self.expr(args[1], cx, false)?;
                // (a `Copy` member is copied, not cloned)
                let read = if self.is_copy(&el) {
                    quote!((#xe).as_slice()[#i as usize])
                } else {
                    quote!((#xe).as_slice()[#i as usize].clone())
                };
                self.coerce(read, &el, &r)
            }
            Term::Prim(Op::List(graph_compiler::value::ListOp::Slice), args)
                if self.list_store(args[0]) =>
            {
                let xr = self.repr(args[0])?;
                if !self.default_list_repr(&xr) {
                    return Err(Error::new("E-UNSUPPORTED", self.span, "not built yet: a part of a list kept by a store of your own, worked out as the program runs"));
                }
                let xe = self.expr_ref(args[0], cx)?;
                let (f, z) = (self.expr(args[1], cx, false)?, self.expr(args[2], cx, false)?);
                let ty = self.ty(&r);
                // (made as the store the part is kept in: the list's own store has `from_vec`, a
                // run-time vector is made from a `Vec`)
                let made = if matches!(r, Repr::Vector(_)) { quote!(from) } else { quote!(from_vec) };
                Ok(quote!(<#ty>::#made((#xe).as_slice()[#f as usize..#z as usize].to_vec())))
            }
            Term::Prim(Op::Len, args) if self.list_store(args[0]) => self.list_len(args[0], &r, cx),
            Term::Prim(Op::List(graph_compiler::value::ListOp::Sum), args)
                if self.list_store(args[0]) =>
            {
                self.list_sum(args[0], &r, cx)
            }
            Term::Field(x, k) if self.struct_store(x).is_some() => self.store_field(x, &k, &r, cx),
            Term::Field(x, k) => {
                // the field read where the value is kept, and copied (or cloned) alone
                let (xe, xr) = (self.expr_ref(x, cx)?, self.repr(x)?);
                let xd = self.cx.term_desc[x as usize].clone();
                let idx = match &*xd {
                    Desc::VecT(..) | Desc::Array(..) => k
                        .as_num()
                        .map(|n| n.to_integer().try_into().unwrap_or(0usize)),
                    Desc::MapT(mt) => mt.entries.keys().position(|kk| kk == &k),
                    _ => None,
                };
                // an array: read at its position
                if let (Some(idx), Repr::Array(e, _)) = (idx, &xr) {
                    let lit = Literal::usize_unsuffixed(idx);
                    let read = if self.is_copy(e) {
                        quote!(#xe[#lit])
                    } else {
                        quote!(#xe[#lit].clone())
                    };
                    return self.coerce(read, e, &r);
                }
                // a list worked out as the program runs (a `for` over a list from Rust),
                // read at a position: the read is only made where a `match` proved it there
                if let (Some(idx), Repr::Vector(e)) = (idx, &xr) {
                    let lit = Literal::usize_unsuffixed(idx);
                    let at = quote!(#xe.get(#lit).expect("proven to be there"));
                    let read = if self.is_copy(e) { quote!(*#at) } else { quote!(#at.clone()) };
                    return self.coerce(read, e, &r);
                }
                let (Some(idx), Repr::Tuple(rs)) = (idx, &xr) else {
                    return bug("a field of a non-record");
                };
                let lit = Literal::usize_unsuffixed(idx);
                let read = if self.is_copy(&rs[idx]) {
                    quote!(#xe.#lit)
                } else {
                    quote!(#xe.#lit.clone())
                };
                self.coerce(read, &rs[idx], &r)
            }
            Term::Cast(x) if self.enum_store(x).is_some() && self.struct_store(t).is_some() => {
                let look = self.look_of(t, cx)?;
                let ty = self.ty(&r);
                if self.plain_store(t) {
                    return Ok(quote!(::core::clone::Clone::clone(#look)));
                }
                Ok(quote!(<#ty as ::graph_std::Store>::from_look(#look)))
            }
            // a list a loop makes, for a store to keep (an output, `names: menu.keys`):
            // made as the store's `Vec` at once, when nothing else reads the loop's list
            Term::Cast(x) if self.made_for_store(t, x, &r, cx).is_some() => {
                let (kind, tpl, args, el) = self.made_for_store(t, x, &r, cx).unwrap();
                let xr = self.repr(x)?;
                let tt = self.ty(&r);
                let e = self.each_expr(kind, tpl, &args, &xr, Some(&el), cx)?;
                Ok(quote!(<#tt>::from_vec(#e)))
            }
            // a list reversed, for a store to keep: the store's `Vec` collected from the end
            // of the list, as it is kept
            Term::Cast(x)
                if matches!(&self.cx.terms[x as usize], Term::Prim(Op::List(graph_compiler::value::ListOp::Reversed), _))
                    && self.default_list_repr(&r) =>
            {
                let Term::Prim(_, a) = self.cx.terms[x as usize].clone() else { unreachable!() };
                let xr = self.repr(a[0])?;
                let el = match (&xr, self.list_elem_repr(&xr)) {
                    (_, Some(e)) => e,
                    (Repr::Vector(e), None) => (**e).clone(),
                    _ => return self.expr_as(x, &r, cx),
                };
                if self.list_elem_repr(&r).as_ref() != Some(&el) {
                    return self.expr_as(x, &r, cx);
                }
                let xe = self.expr_ref(a[0], cx)?;
                let tt = self.ty(&r);
                let take = if self.is_copy(&el) { quote!(.copied()) } else { quote!(.cloned()) };
                Ok(quote!(<#tt>::from_vec((#xe).iter().rev() #take .collect())))
            }
            Term::Cast(x) => self.expr_as(x, &r, cx),
            Term::Extern(i, args) => {
                let path: TokenStream = self.cx.extern_fns[i].tokens.clone();
                let mut parts = Vec::new();
                for (j, a) in args.iter().enumerate() {
                    let d = self.cx.extern_fns[i].inputs[j].clone();
                    let pr = diag(self.cx.repr_of(&d, self.span))?;
                    let ae = self.expr_as(*a, &pr, cx)?;
                    parts.push(if self.is_copy(&pr) { ae } else { quote!(&#ae) });
                }
                let rd = self.cx.extern_fns[i].result.clone();
                let rr = diag(self.cx.repr_of(&rd, self.span))?;
                self.coerce(quote!(#path(#(#parts),*)), &rr, &r)
            }
            Term::Call(tpl, args) if self.tpls.answered.contains_key(&tpl) => {
                // a `fn` that recurses (`answered_template`): given its table inside itself,
                // read through the struct's method elsewhere (which lends it the table), or,
                // keeping none, called as it is
                let keep = self.tpls.answered[&tpl];
                if !self.tpls.tpl_given.contains_key(&tpl) {
                    let of = self.cx.answers[&tpl].0.clone();
                    self.tpls.tpl_given.insert(tpl, graph_compiler::book::lower::snake_case(&of));
                }
                self.template(tpl)?;
                let f = self.tpl_ident(tpl);
                let params = self.cx.templates[tpl].params.clone();
                let rr = diag(self.cx.repr_of(&self.cx.templates[tpl].result.clone(), self.span))?;
                // (a fold, inside its own loop: its key is not made, `back1` stands for the ask)
                let own_fold = matches!(keep, graph_compiler::Answers::Folded { .. }) && cx.tpl == Some(tpl);
                let mut parts = Vec::new();
                for (j, a) in args.iter().enumerate().take(if own_fold { 0 } else { params.len() }) {
                    let pr = diag(self.cx.repr_of(&params[j], self.span))?;
                    // (a list a fold over its tails is given: lent as a slice of where it is)
                    if let (graph_compiler::Answers::Folded { .. }, Repr::Vector(_)) = (keep, &pr) {
                        let x = self.expr_ref(*a, cx)?;
                        parts.push(quote!((#x).as_slice()));
                        continue;
                    }
                    parts.push(self.expr_as(*a, &pr, cx)?);
                }
                // (one that marks the givens it works on (`asking`): given its marks inside
                // itself, where an answer that needs itself is passed on with `?`; asked
                // afresh elsewhere, its `Result` the output's)
                let asking = self.tpls.asking.contains(&tpl);
                // (a fold: inside its own loop, an ask a few keys back is the local that keeps
                // that member; elsewhere the `fn` is asked as it is, keeping nothing)
                if let graph_compiler::Answers::Folded { window, .. } = keep {
                    if asking {
                        return bug("a fold whose asks are not seen to end");
                    }
                    if cx.tpl == Some(tpl) {
                        let back = args.first().and_then(|a| self.cx.asked_back(tpl, *a)).filter(|c| *c as u128 <= window as u128);
                        let Some(c) = back else {
                            return bug("a fold asks for its own answer at a key its window does not keep");
                        };
                        let b = format_ident!("back{}", c as usize);
                        return self.coerce(quote!(#b), &rr, &r);
                    }
                    if cx.tpl.is_some() {
                        return bug("a fold asked for from another template");
                    }
                    return self.coerce(quote!(#f(#(#parts),*)), &rr, &r);
                }
                let call = match (keep, cx.tpl, asking) {
                    (graph_compiler::Answers::Recomputed, Some(at), true) if at == tpl => quote!(#f(#(#parts,)* asking)?),
                    (graph_compiler::Answers::Recomputed, None, true) => quote!(#f(#(#parts,)* &mut ::std::collections::HashSet::new())),
                    (graph_compiler::Answers::Recomputed, _, _) => quote!(#f(#(#parts),*)),
                    (_, Some(at), true) if at == tpl => quote!(#f(#(#parts,)* answers, asking)?),
                    (_, Some(at), false) if at == tpl => quote!(#f(#(#parts,)* answers)),
                    (_, None, _) => quote!(self.#f(#(#parts),*)),
                    (_, Some(_), _) => return bug("a table of answers asked for from another template"),
                };
                self.coerce(call, &rr, &r)
            }
            Term::Call(tpl, args) => {
                self.template(tpl)?;
                let f = self.tpl_ident(tpl);
                let params = self.cx.templates[tpl].params.clone();
                let mut parts = Vec::new();
                for (j, a) in args.iter().enumerate() {
                    if j < params.len() {
                        let pr = diag(self.cx.repr_of(&params[j], self.span))?;
                        parts.push(self.expr_as(*a, &pr, cx)?);
                    } else {
                        parts.push(self.expr(*a, cx, false)?);
                    }
                }
                if args.len() == params.len() {
                    // an instance made inside the template itself: its captured values passed on
                    for j in 0..self.cx.templates[tpl].captured.len() {
                        let c = format_ident!("c{}", j);
                        parts.push(quote!(#c.clone()));
                    }
                }
                let st = self.store(cx);
                let rr = diag(
                    self.cx
                        .repr_of(&self.cx.templates[tpl].result.clone(), self.span),
                )?;
                self.coerce(quote!(#f(#st, #(#parts),*)?), &rr, &r)
            }
            Term::Each(kind, tpl, args) => self.each_expr(kind, tpl, &args, &r, None, cx),
            // the texts a loop makes, joined: each written into one text as it is made
            Term::Prim(Op::Text(graph_compiler::value::TextOp::Join), ref a)
                if a.len() == 2
                    && (!cx.plan.slots.contains(&a[0]) || cx.tpl.is_some())
                    && matches!(
                        self.cx.terms[a[0] as usize],
                        Term::Each(EachKind::Map, _, _)
                    ) =>
            {
                self.fused_join(a, cx, "", "")
            }
            Term::Prim(Op::Text(graph_compiler::value::TextOp::Replace), _)
                if self.replace_chain(t).is_some() =>
            {
                let m = self.char_map(t, cx)?.unwrap();
                Ok(quote!(#m.to_string()))
            }
            Term::Prim(op, args) => {
                let e = self.prim(op, &args, &r, cx)?;
                Ok(self.named_operands(t, &args, e))
            }
        }
    }

    fn prim(&mut self, op: Op, a: &[TermId], r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let rt = rt();
        let tt = self.ty(r);
        // an exact constant beside a float has no Rust type of its own: it is read as a float
        let mut reprs: Vec<Repr> = a
            .iter()
            .map(|x| {
                let is_num = matches!(&self.cx.terms[*x as usize], Term::Const(Value::Num(_)));
                match self.repr(*x) {
                    Err(_) if is_num => Ok(Repr::Int(IntTy::I64)),
                    r => r,
                }
            })
            .collect::<G<_>>()?;
        // a list kept by a store is read as a run-time vector of its members
        for r in reprs.iter_mut() {
            if let Some(el) = self.list_elem_repr(r) {
                *r = Repr::Vector(Box::new(el));
            } else if let Some(v) = self.choice_value_repr(r) {
                // a value or one of some tags, where the value is proven: the value
                *r = v;
            }
        }
        let float = matches!(reprs.first(), Some(Repr::F64 | Repr::F32));
        let fraction = |r: &Repr| matches!(r, Repr::Ratio(_) | Repr::BigRatio);
        if !reprs.iter().any(|r| matches!(r, Repr::F64 | Repr::F32))
            && (fraction(r) || reprs.iter().any(fraction))
            && matches!(
                op,
                Op::Add
                    | Op::Sub
                    | Op::Mul
                    | Op::Div
                    | Op::Neg
                    | Op::Abs
                    | Op::Lt
                    | Op::Le
                    | Op::Eq
                    | Op::IsWhole
            )
        {
            return self.ratio_prim(op, a, r, &reprs, cx);
        }
        match op {
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Quot | Op::Rem => {
                if float {
                    let (x, y) = (self.expr(a[0], cx, false)?, self.expr(a[1], cx, false)?);
                    return Ok(match op {
                        Op::Add => quote!((#x + #y)),
                        Op::Sub => quote!((#x - #y)),
                        Op::Mul => quote!((#x * #y)),
                        Op::Div => quote!((#x / #y)),
                        Op::Rem => quote!((#x % #y)),
                        _ => return bug("quot on floats"),
                    });
                }
                // a quotient the evaluator knows is whole (`(len - len % n) / n`, a whole number
                // of `n`s divided by `n`) is integer division, which is then exact; any other
                // exact quotient of whole numbers is a fraction, kept by a ratio (above)
                if op == Op::Div && !matches!(r, Repr::Int(_)) {
                    return bug("exact division at run time");
                }
                // (by a known number above 0 the quotient is no larger than what is divided)
                let by_positive = matches!(&self.cx.terms[a[1] as usize], Term::Const(Value::Num(n)) if *n > std::rc::Rc::new(Rat::from_integer(0.into())));
                let mut cty = Self::compute_ty(&[r, &reprs[0], &reprs[1]]);
                // a quotient can be one step beyond its operands' type (`i32::MIN / -1` is
                // 2^31): computed one size wider; a remainder fits at its operands' type, but
                // `MIN % -1` panics in Rust, so it is the wrapping one (whose answer, 0, is the
                // exact one)
                if op == Op::Quot || (op == Op::Div && !by_positive) {
                    for rr in [&reprs[0], &reprs[1]] {
                        if let Repr::Int(t) = rr {
                            let w = match t.compute() {
                                IntTy::I8 | IntTy::I16 | IntTy::I32 => IntTy::I64,
                                _ => IntTy::I128,
                            };
                            if w > cty {
                                cty = w;
                            }
                        }
                    }
                }
                let ct = Repr::Int(cty);
                let (x, y) = (self.expr_as(a[0], &ct, cx)?, self.expr_as(a[1], &ct, cx)?);
                let e = match op {
                    Op::Add => quote!((#x + #y)),
                    Op::Sub => quote!((#x - #y)),
                    Op::Mul => quote!((#x * #y)),
                    Op::Quot => quote!((#x).wrapping_div(#y)),
                    Op::Div if by_positive => quote!((#x / #y)),
                    Op::Div => quote!((#x).wrapping_div(#y)),
                    // by a known number other than -1 (and 0, which the compiler has refused),
                        // Rust's own `%` is exact and cannot overflow
                    Op::Rem
                        if matches!(&self.cx.terms[a[1] as usize], Term::Const(Value::Num(n))
                            if !num_traits::Zero::is_zero(&**n) && **n != -Rat::from_integer(1.into())) =>
                    {
                        quote!((#x % #y))
                    }
                    Op::Rem => {
                        // what makes it exact, checked by Rust when compiling
                        let t = self.ty(&ct);
                        if !matches!(cty, IntTy::U8 | IntTy::U16 | IntTy::U32 | IntTy::U64) {
                            self.assert_once(quote!(#t::MIN.wrapping_rem(-1) == 0));
                        }
                        quote!((#x).wrapping_rem(#y))
                    }
                    _ => quote!(#x.max(#y)),
                };
                self.coerce(e, &ct, r)
            }
            Op::Neg | Op::Abs => {
                if float {
                    let x = self.expr(a[0], cx, false)?;
                    return Ok(if op == Op::Neg {
                        quote!((-#x))
                    } else {
                        quote!(#x.abs())
                    });
                }
                let ct = Repr::Int(Self::compute_ty(&[r, &reprs[0]]));
                let x = self.expr_as(a[0], &ct, cx)?;
                let e = if op == Op::Neg {
                    quote!((-#x))
                } else {
                    quote!(#x.abs())
                };
                self.coerce(e, &ct, r)
            }
            Op::Lt | Op::Le | Op::Eq => {
                let float = float
                    || reprs
                        .get(1)
                        .is_some_and(|r| matches!(r, Repr::F64 | Repr::F32));
                let (x, y) = if float {
                    // an exact number compared with a float compares the two exactly (section
                    // 2): against the largest float at or below it, with the comparison chosen
                    // so the answer is the exact one (a float that is not a number: false)
                    let fl = reprs
                        .iter()
                        .find(|r| matches!(r, Repr::F64 | Repr::F32))
                        .cloned()
                        .unwrap_or(Repr::F64);
                    let num = |g: &Self, t: TermId| match &g.cx.terms[t as usize] {
                        Term::Const(Value::Num(n)) => Some(n.clone()),
                        _ => None,
                    };
                    if let Some((c, var, const_left)) = match (num(self, a[0]), num(self, a[1])) {
                        (Some(c), None) => Some((c, a[1], true)),
                        (None, Some(c)) => Some((c, a[0], false)),
                        _ => None,
                    } {
                        let xe = self.expr(var, cx, false)?;
                        return Ok(book::exact_float_compare(
                            op,
                            xe,
                            &c,
                            const_left,
                            fl == Repr::F32,
                        ));
                    }
                    // a whole number and a float, both while running: compared exactly
                    let int_side = |r: &Repr| matches!(r, Repr::Int(_));
                    if int_side(&reprs[0]) != int_side(&reprs[1]) {
                        let (xi, xf, int_left) = if int_side(&reprs[0]) {
                            (a[0], a[1], true)
                        } else {
                            (a[1], a[0], false)
                        };
                        let ie = self.expr_as(xi, &Repr::Int(IntTy::I128), cx)?;
                        let fe = self.expr(xf, cx, false)?;
                        let c = quote!(::graph_std::exact::cmp_int_float(#ie, #fe as f64));
                        return Ok(match (op, int_left) {
                            (Op::Eq, _) => quote!(
                                matches!(#c, ::core::option::Option::Some(::core::cmp::Ordering::Equal))
                            ),
                            (Op::Lt, true) => quote!(
                                matches!(#c, ::core::option::Option::Some(::core::cmp::Ordering::Less))
                            ),
                            (Op::Le, true) => quote!(
                                matches!(#c, ::core::option::Option::Some(::core::cmp::Ordering::Less | ::core::cmp::Ordering::Equal))
                            ),
                            (Op::Lt, false) => quote!(
                                matches!(#c, ::core::option::Option::Some(::core::cmp::Ordering::Greater))
                            ),
                            (_, false) => quote!(
                                matches!(#c, ::core::option::Option::Some(::core::cmp::Ordering::Greater | ::core::cmp::Ordering::Equal))
                            ),
                            _ => unreachable!(),
                        });
                    }
                    (self.expr(a[0], cx, false)?, self.expr(a[1], cx, false)?)
                } else if matches!(reprs[0], Repr::Int(_)) {
                    // a whole number compared with an exact constant that is not whole: the
                    // constant rounded so the answer is the exact one (section 2)
                    let frac = |g: &Self, t: TermId| match &g.cx.terms[t as usize] {
                        Term::Const(Value::Num(n)) if !is_whole(n) => Some(n.clone()),
                        _ => None,
                    };
                    if let Some((c, var, const_left)) = match (frac(self, a[0]), frac(self, a[1])) {
                        (Some(c), _) => Some((c, a[1], true)),
                        (None, Some(c)) => Some((c, a[0], false)),
                        _ => None,
                    } {
                        let xr = self.repr(var)?;
                        let ct = Repr::Int(Self::compute_ty(&[&xr, &Repr::Int(IntTy::I64)]));
                        let int_ty = match &ct {
                            Repr::Int(t) => *t,
                            _ => unreachable!(),
                        };
                        let xe = self.expr_as(var, &ct, cx)?;
                        let (fl, ce) = (c.floor(), c.ceil());
                        let (fl, ce) = (int_lit(&fl, int_ty), int_lit(&ce, int_ty));
                        return Ok(match (op, const_left) {
                            (Op::Eq, _) => quote!({ let _ = #xe; false }),
                            // x < c  <=>  x < ceil c ;  x <= c  <=>  x <= floor c
                            (Op::Lt, false) => quote!((#xe < #ce)),
                            (Op::Le, false) => quote!((#xe <= #fl)),
                            // c < x  <=>  x > floor c ;  c <= x  <=>  x >= ceil c
                            (Op::Lt, true) => quote!((#xe > #fl)),
                            (_, true) => quote!((#xe >= #ce)),
                            _ => unreachable!(),
                        });
                    }
                    let ct = Repr::Int(Self::compute_ty(&[&reprs[0], &reprs[1]]));
                    (self.expr_as(a[0], &ct, cx)?, self.expr_as(a[1], &ct, cx)?)
                } else if op != Op::Eq {
                    // `<` and `<=` on texts (by code point, as Rust orders `str`) and on Bools
                    // (`false < true`); no other kind of value has an order in Rust here
                    match (&reprs[0], &reprs[1]) {
                        (Repr::Str, Repr::Str) | (Repr::Bool, Repr::Bool) => {
                            (self.expr(a[0], cx, false)?, self.expr(a[1], cx, false)?)
                        }
                        _ => {
                            return bug(
                                "`<` and `<=` on values of this kind: only numbers, texts and \
                                 Bools are ordered in Rust",
                            )
                        }
                    }
                } else {
                    // the same as a known Bool: the value, or its negation
                    if reprs[0] == Repr::Bool && reprs[1] == Repr::Bool {
                        let known = (self.cx.term_const_bool(a[0]), self.cx.term_const_bool(a[1]));
                        if let (Some(k), _) | (None, Some(k)) = known {
                            let x = if known.0.is_some() { a[1] } else { a[0] };
                            let xe = self.expr_as(x, &Repr::Bool, cx)?;
                            return Ok(if k { quote!(#xe) } else { quote!((!#xe)) });
                        }
                    }
                    // a text compared with a known one: with the literal, nothing made
                    if reprs[0] == Repr::Str && reprs[1] == Repr::Str {
                        for (k, o) in [(a[1], a[0]), (a[0], a[1])] {
                            if let Term::Const(Value::Str(lit)) = &self.cx.terms[k as usize] {
                                let lit = lit.to_string();
                                let xe = self.expr_ref(o, cx)?;
                                return Ok(quote!((#xe == #lit)));
                            }
                        }
                    }
                    // the left side is read in place, not copied
                    let (x, y) = (self.expr_ref(a[0], cx)?, self.expr_as(a[1], &reprs[0], cx)?);
                    let f = self.same_fn(&reprs[0])?;
                    return Ok(quote!(#f(#x, &#y)));
                };
                Ok(match op {
                    Op::Lt => quote!((#x < #y)),
                    Op::Le => quote!((#x <= #y)),
                    _ => quote!((#x == #y)),
                })
            }
            Op::Not => {
                // `!(x == y)` on numbers written `x != y`
                if let Term::Prim(Op::Eq, ab) = self.cx.terms[a[0] as usize].clone() {
                    let x = self.expr_as(a[0], &Repr::Bool, cx)?;
                    let text = x.to_string();
                    if ab.len() == 2
                        && text.matches("==").count() == 1
                        && !text.contains("&&")
                        && !text.contains("||")
                    {
                        if let Ok(ne) = text.replacen("==", "!=", 1).parse::<TokenStream>() {
                            return Ok(ne);
                        }
                    }
                    return Ok(quote!((!#x)));
                }
                let x = self.expr_as(a[0], &Repr::Bool, cx)?;
                Ok(negate(x))
            }
            Op::IsWhole => Ok(quote!(true)),
            Op::ToF64 | Op::ToF32 => {
                let x = self.expr(a[0], cx, false)?;
                // by `From` where it is lossless (a `u32` to an `f64`) and the value is not one
                // a `const fn` can work out anyway (`From` is not `const`)
                if let Repr::Int(it) = self.repr(a[0])? {
                    let (bits, _) = int_bits(it);
                    let fits = if matches!(op, Op::ToF64) {
                        bits <= 32
                    } else {
                        bits <= 16
                    };
                    if fits
                        && !Self::const_body(&x)
                        && uncast(x.clone()).to_string() == x.to_string()
                    {
                        return Ok(quote!(#tt::from(#x)));
                    }
                }
                let x = if matches!(self.repr(a[0])?, Repr::Int(_)) {
                    uncast(x)
                } else {
                    x
                };
                Ok(quote!((#x as #tt)))
            }
            Op::Len => {
                let x = self.expr(a[0], cx, false)?;
                match &reprs[0] {
                    Repr::Tuple(rs) => {
                        let n = Literal::usize_unsuffixed(rs.len());
                        Ok(quote!((#n as #tt)))
                    }
                    _ => Ok(quote!((#x.len() as #tt))),
                }
            }
            Op::TextLen => {
                let x = self.expr(a[0], cx, false)?;
                Ok(quote!((#x.chars().count() as #tt)))
            }
            Op::List(op) => {
                use graph_compiler::value::ListOp as L;
                // whether a list has a member equal to a value (a set made with `in`)
                if matches!(op, L::Contains) {
                    // a list kept as Rust gave it (a copy made member by member is the
                    // list): its members compared where they are
                    let mut src = a[0];
                    if let Term::Each(EachKind::Map, tpl, args) = self.cx.terms[src as usize].clone() {
                        if args.len() == 1 && self.tpl_is_identity(tpl) {
                            src = args[0];
                        }
                    }
                    let sr = self.repr(src)?;
                    if self.default_list_repr(&sr) {
                        if let Repr::Vector(el) = &reprs[0] {
                            if self.repr(a[1])? == **el {
                                let xe = self.expr_ref(src, cx)?;
                                let x = self.expr_ref(a[1], cx)?;
                                return Ok(quote!((#xe).as_slice().contains(#x)));
                            }
                        }
                    }
                    let el = match &reprs[0] {
                        Repr::Vector(e) => (**e).clone(),
                        other => return bug(format!("a list operation on {other:?}")),
                    };
                    // (a run-time vector read where it is, not copied)
                    let v = if reprs[0] == Repr::Vector(Box::new(el.clone())) {
                        self.expr_ref(a[0], cx)?
                    } else {
                        self.expr_as(a[0], &Repr::Vector(Box::new(el.clone())), cx)?
                    };
                    // (as a slice's: a run-time vector has `contains` too, so a list lent as
                    // a slice reads the same)
                    let x = self.expr_as(a[1], &el, cx)?;
                    return Ok(quote!(#v.contains(&#x)));
                }
                // whether no two members are `==` (the library's `is_unique`, which compares
                // each member with those after it): a `HashSet` that stops at the first
                // member already in it; floats, which are not `Hash`, sorted by `total_cmp`
                // (members `==` to each other are then side by side: `-0.0` and `0.0`, never
                // `NaN`) and each compared with the next; anything else member by member, as
                // written. The list is read where it is (a `Vec` Rust gave is not copied).
                if op == L::IsUnique {
                    let (l, el) = match &reprs[0] {
                        Repr::Vector(e) => (self.expr_ref(a[0], cx)?, (**e).clone()),
                        Repr::Tuple(rs) if !rs.is_empty() && rs.iter().all(|x| x == &rs[0]) => {
                            let v = Repr::Vector(Box::new(rs[0].clone()));
                            let e = self.expr_as(a[0], &v, cx)?;
                            (quote!((&#e)), rs[0].clone())
                        }
                        other => return bug(format!("a list operation on {other:?}")),
                    };
                    fn hash(r: &Repr) -> bool {
                        match r {
                            Repr::Int(_)
                            | Repr::Ratio(_)
                            | Repr::BigRatio
                            | Repr::Bool
                            | Repr::Str
                            | Repr::Unit(_) => true,
                            Repr::Tuple(rs) => rs.iter().all(hash),
                            Repr::Array(r, _) | Repr::Vector(r) => hash(r),
                            _ => false,
                        }
                    }
                    // (a list read where it is kept is named there; one made here, once)
                    // (one made here is dropped at the end of the block: the answer is
                    // taken first, as the walk's temporaries outlive the block's locals)
                    let made_here = !tidy::is_place_tokens(&l);
                    let (bind, l) = if made_here {
                        (quote!(let __l = #l;), quote!(__l))
                    } else {
                        (quote!(), l)
                    };
                    let ft = self.ty(&el);
                    return Ok(if hash(&el) && made_here {
                        quote!({
                            #bind
                            let mut __seen = ::std::collections::HashSet::with_capacity(#l.len());
                            let __unique = #l.iter().all(|__x| __seen.insert(__x));
                            __unique
                        })
                    } else if hash(&el) {
                        quote!({
                            let mut __seen = ::std::collections::HashSet::with_capacity(#l.len());
                            #l.iter().all(|__x| __seen.insert(__x))
                        })
                    } else if matches!(el, Repr::F64 | Repr::F32) {
                        quote!({
                            #bind
                            let mut __sorted: ::std::vec::Vec<#ft> = #l.iter().copied().collect();
                            __sorted.sort_by(#ft::total_cmp);
                            __sorted.windows(2).all(|__w| __w[0] != __w[1])
                        })
                    } else {
                        quote!({
                            let __l = #l;
                            let __unique = __l.iter().enumerate().all(|(__i, __a)| __l.iter().skip(__i + 1).all(|__b| __a != __b));
                            __unique
                        })
                    });
                }
                // the whole numbers from one to before another
                if op == L::Range {
                    let Repr::Vector(el) = r else {
                        return bug("a range that is not a list");
                    };
                    let et = self.ty(el);
                    let ct = Repr::Int(IntTy::I128);
                    let (a0, z) = (self.expr_as(a[0], &ct, cx)?, self.expr_as(a[1], &ct, cx)?);
                    return Ok(quote!(#rt::Vector::from(
                        (#a0..#z).map(|__i| __i as #et).collect::<::std::vec::Vec<#et>>()
                    )));
                }
                // a map from `[name, value]` pairs, or whether no name has two values: the
                // pairs walked where they are (a copy of a list made member by member is the
                // list)
                if matches!(op, L::ToMap | L::UniqueKeys) {
                    if let Some((it, owned, exact)) =
                        self.pairs_walk(a[0], op == L::ToMap && matches!(r, Repr::HashMap(..)), cx)?
                    {
                        // (a walk of a slice or a `Vec` knows its length: `len()`)
                        let size = if exact { quote!(__it.len()) } else { quote!(__it.size_hint().0) };
                        let Repr::Vector(el) = &reprs[0] else {
                            return bug("pairs that are not a list");
                        };
                        let Repr::Tuple(rs) = &**el else {
                            return bug("pairs that are not tuples");
                        };
                        let (kt, vt) = (self.ty(&rs[0]), self.ty(&rs[1]));
                        let cleared = self.maps.cleared_maps.iter().any(|m| {
                            matches!(&self.cx.terms[*m as usize],
                                Term::Prim(Op::List(L::ToMap), b) if b.as_slice() == a)
                        });
                        // each name and value, moved out of a list the `fn` owns (a `Copy`
                        // value copied)
                        let (k, v, w) = if owned {
                            (quote!(__k), quote!(__v), quote!(__v))
                        } else if self.is_copy(&rs[1]) {
                            (quote!(__k.clone()), quote!(*__v), quote!(*__v))
                        } else {
                            (quote!(__k.clone()), quote!(__v.clone()), quote!(*__v))
                        };
                        // (a name looked up where it is; copied only into the map)
                        let kref = if owned { quote!(&__k) } else { quote!(__k) };
                        let one_pass = self.maps.option_live.iter().any(|m| {
                            matches!(&self.cx.terms[*m as usize],
                                Term::Prim(Op::List(L::ToMap), b) if b.as_slice() == a)
                        });
                        if op == L::ToMap && matches!(r, Repr::HashMap(..)) && one_pass {
                            // a name given two values: no map
                            return Ok(quote!('build: {
                                let __it = #it;
                                let mut __m: ::std::collections::HashMap<#kt, #vt> =
                                    ::std::collections::HashMap::with_capacity(#size);
                                for (__k, __v) in __it {
                                    match __m.get(#kref) {
                                        Some(__was) if *__was != #w => break 'build None,
                                        Some(_) => {}
                                        None => {
                                            __m.insert(#k, #v);
                                        }
                                    }
                                }
                                Some(__m)
                            }));
                        }
                        return Ok(
                            if op == L::ToMap && matches!(r, Repr::HashMap(..)) && cleared {
                                // a name given two values: nobody is known
                                // (on a name given twice, an empty map: the half-built
                                // one is dropped, its memory given back)
                                quote!('build: {
                                    let __it = #it;
                                    let mut __m: ::std::collections::HashMap<#kt, #vt> =
                                        ::std::collections::HashMap::with_capacity(#size);
                                    for (__k, __v) in __it {
                                        match __m.get(#kref) {
                                            Some(__was) if *__was != #w => {
                                                break 'build ::std::collections::HashMap::new();
                                            }
                                            Some(_) => {}
                                            None => {
                                                __m.insert(#k, #v);
                                            }
                                        }
                                    }
                                    __m
                                })
                            } else if op == L::ToMap && matches!(r, Repr::HashMap(..)) {
                                quote!({
                                    let __it = #it;
                                    let mut __m: ::std::collections::HashMap<#kt, #vt> =
                                        ::std::collections::HashMap::with_capacity(#size);
                                    for (__k, __v) in __it {
                                        __m.insert(#k, #v);
                                    }
                                    __m
                                })
                            } else if op == L::ToMap {
                                quote!({
                                    let mut __m: #rt::Map<#kt, #vt> = #rt::Map::new();
                                    for __p in #it {
                                        __m = __m.insert(__p.0.clone(), __p.1.clone());
                                    }
                                    __m
                                })
                            } else {
                                quote!({
                                    let mut __m: ::std::collections::HashMap<&#kt, &#vt> =
                                        ::std::collections::HashMap::new();
                                    let mut __ok = true;
                                    for __p in #it {
                                        if *__m.entry(&__p.0).or_insert(&__p.1) != &__p.1 {
                                            __ok = false;
                                            break;
                                        }
                                    }
                                    __ok
                                })
                            },
                        );
                    }
                }
                // a sum of a list a walk makes: the walk summed, no list made
                if op == L::Sum {
                    // (`build.parallel`) the walk and the sum at once: a sum of whole numbers
                    // is the same in any order, one of floats only where the struct says so
                    let float = matches!(r, Repr::F64 | Repr::F32);
                    let par = self.chain_at_once(a[0], cx, float).then(|| self.min_len());
                    let outer = std::mem::replace(&mut self.par_walk, par.clone());
                    let inner = self.walk_iter(a[0], cx);
                    self.par_walk = outer;
                    if let Some((lets, src, owned)) = inner? {
                        let v = if owned { quote!(__v) } else { quote!(*__v) };
                        // (floats added in the order `List`'s `sum` adds them, `first +
                        // rest.sum`: from the last; IEEE's `+` does not mind which side is
                        // which, so a sum from the end is that order, unless the struct lets
                        // the order go, `build.parallel`)
                        let src = if float && par.is_none() { quote!(#src.rev()) } else { src };
                        let walk = quote!(#src.map(|__v| #v as #tt).sum::<#tt>());
                        if par.is_some() {
                            return Ok(quote!({
                                use ::graph_std::rayon::prelude::*;
                                #(#lets)*
                                #walk
                            }));
                        }
                        return Ok(if lets.is_empty() { walk } else { quote!({ #(#lets)* #walk }) });
                    }
                }
                // each list input as a run-time vector, with the type of its elements
                let mut xs = Vec::new();
                // (a part's ends are positions, not lists)
                let lists = if op == L::Slice { &a[..1] } else { &a[..] };
                for (i, t) in lists.iter().enumerate() {
                    let el = match &reprs[i] {
                        Repr::Vector(e) => (**e).clone(),
                        Repr::Tuple(rs) if !rs.is_empty() && rs.iter().all(|x| x == &rs[0]) => {
                            rs[0].clone()
                        }
                        other => return bug(format!("a list operation on {other:?}")),
                    };
                    xs.push((
                        self.expr_as(*t, &Repr::Vector(Box::new(el.clone())), cx)?,
                        el,
                    ));
                }
                let (x, el) = &xs[0];
                // (floats by `<` as `sorted` compares them, so `-0.0` and `0.0` keep their order;
                // a list of floats is sorted only where none may be NaN, section 10)
                let by = |el: &Repr| {
                    if matches!(el, Repr::F64 | Repr::F32) {
                        quote!(|a, b| a.partial_cmp(b).expect("no member is NaN"))
                    } else {
                        quote!(|a, b| a.cmp(b))
                    }
                };
                Ok(match op {
                    L::Contains | L::Range => return bug("handled above"),
                    L::IsUnique => return bug("handled above"),
                    L::Slice => {
                        let (f, z) = (self.expr(a[1], cx, false)?, self.expr(a[2], cx, false)?);
                        self.coerce(
                            quote!(#rt::Vector::from(#x.iter().skip(#f as usize).take((#z - #f) as usize).cloned().collect::<::std::vec::Vec<_>>())),
                            &reprs_vec(el),
                            r,
                        )?
                    }
                    // a map from `[name, value]` pairs, and whether no name has two values
                    L::ToMap
                        if matches!(r, Repr::HashMap(..))
                            && self.maps.option_live.iter().any(|m| {
                                matches!(&self.cx.terms[*m as usize],
                                    Term::Prim(Op::List(L::ToMap), b) if b.as_slice() == a)
                            }) =>
                    {
                        let mt = self.ty(r);
                        quote!('build: {
                            let mut __m: #mt = ::std::collections::HashMap::new();
                            for __p in #x.iter() {
                                match __m.get(&__p.0) {
                                    Some(__was) if *__was != __p.1 => break 'build None,
                                    Some(_) => {}
                                    None => {
                                        __m.insert(__p.0.clone(), __p.1.clone());
                                    }
                                }
                            }
                            Some(__m)
                        })
                    }
                    L::ToMap if matches!(r, Repr::HashMap(..)) => {
                        let mt = self.ty(r);
                        quote!({
                            let mut __m: #mt = ::std::collections::HashMap::new();
                            for __p in #x.iter() {
                                __m.insert(__p.0.clone(), __p.1.clone());
                            }
                            __m
                        })
                    }
                    L::ToMap => {
                        let Repr::Map(..) = r else {
                            return bug("pairs to a non-map");
                        };
                        let mt = self.ty(r);
                        quote!({
                            let mut __m: #mt = #rt::Map::new();
                            for __p in #x.iter() {
                                __m = __m.insert(__p.0.clone(), __p.1.clone());
                            }
                            __m
                        })
                    }
                    L::UniqueKeys => {
                        let Repr::Tuple(rs) = el else {
                            return bug("pairs that are not tuples");
                        };
                        let (kt, vt) = (self.ty(&rs[0]), self.ty(&rs[1]));
                        quote!({
                            let mut __m: #rt::Map<#kt, #vt> = #rt::Map::new();
                            let mut __ok = true;
                            for __p in #x.iter() {
                                match __m.get(&__p.0) {
                                    Some(__v) => {
                                        if *__v != __p.1 {
                                            __ok = false;
                                        }
                                    }
                                    None => __m = __m.insert(__p.0.clone(), __p.1.clone()),
                                }
                            }
                            __ok
                        })
                    }
                    L::Distinct => self.coerce(
                        quote!({
                            let mut __out = ::std::vec::Vec::new();
                            for __m in #x.iter() {
                                if !__out.contains(__m) {
                                    __out.push(__m.clone());
                                }
                            }
                            #rt::Vector::from(__out)
                        }),
                        &reprs_vec(el),
                        r,
                    )?,
                    // (floats from the last, as `first + rest.sum` adds them)
                    L::Sum if matches!(r, Repr::F64 | Repr::F32) => quote!(#x.iter().rev().map(|v| *v as #tt).sum::<#tt>()),
                    L::Sum => quote!(#x.iter().map(|v| *v as #tt).sum::<#tt>()),
                    // the members multiplied, each as the product's type
                    L::Product => {
                        let x = &self.list_read_where_it_is(a[0], &reprs[0], el, x, cx)?;
                        let m = self.coerce(quote!(*__v), el, r)?;
                        if matches!(r, Repr::F64 | Repr::F32) {
                            quote!(#x.iter().rev().map(|__v| #m).product::<#tt>())
                        } else {
                            quote!(#x.iter().map(|__v| #m).product::<#tt>())
                        }
                    }
                    // the first of the least (or greatest) members of a list known not to be
                    // empty: whole numbers as Rust's `min` (the first of the least) and `max`
                    // (the last of the greatest, the same number); any other number as
                    // written, `first` against the least of the rest, from the last
                    L::Min | L::Max => {
                        let x = &self.list_read_where_it_is(a[0], &reprs[0], el, x, cx)?;
                        let pick = if op == L::Min { quote!(<=) } else { quote!(>=) };
                        let m = match el {
                            Repr::Int(_) if op == L::Min => quote!(*#x.iter().min().expect("a list known not to be empty")),
                            Repr::Int(_) => quote!(*#x.iter().max().expect("a list known not to be empty")),
                            _ => {
                                let take = if self.is_copy(el) { quote!(.copied()) } else { quote!(.cloned()) };
                                quote!(#x.iter().rev() #take .reduce(|__kept, __x| if __x #pick __kept { __x } else { __kept }).expect("a list known not to be empty"))
                            }
                        };
                        self.coerce(m, el, r)?
                    }
                    // each member with its position, or with the one after it, or beside the
                    // member of another list: one walk, into a list of pairs
                    L::Enumerated | L::Pairs => {
                        let Repr::Vector(pr) = r else {
                            return bug("pairs that are not a list");
                        };
                        let Repr::Tuple(ps) = &**pr else {
                            return bug("pairs that are not pairs");
                        };
                        let (a0, a1) = (self.ty(&ps[0]), self.ty(&ps[1]));
                        let (ps0, ps1) = (ps[0].clone(), ps[1].clone());
                        let body = match op {
                            L::Enumerated => {
                                let m = self.coerce(quote!(__m.clone()), el, &ps1)?;
                                quote!(#x.iter().enumerate().map(|(__i, __m)| (__i as #a0, #m)))
                            }
                            L::Pairs => {
                                let a = self.coerce(quote!(__a.clone()), el, &ps0)?;
                                let b = self.coerce(quote!(__b.clone()), el, &ps1)?;
                                quote!(#x.iter().zip(#x.iter().skip(1)).map(|(__a, __b)| (#a, #b)))
                            }
                            _ => unreachable!(),
                        };
                        quote!(#rt::Vector::from(#body.collect::<::std::vec::Vec<(#a0, #a1)>>()))
                    }
                    // the members last to first, as a Rust programmer copies a list reversed
                    // (a walk of it, `walk_iter`, reads it from the end instead)
                    L::Reversed => {
                        let v = self.list_read_where_it_is(a[0], &reprs[0], el, x, cx)?;
                        self.coerce(
                            quote!(#rt::Vector::from((#v).iter().rev().cloned().collect::<::std::vec::Vec<_>>())),
                            &reprs_vec(el),
                            r,
                        )?
                    }
                    L::Sort => {
                        let cmp = by(el);
                        self.coerce(quote!({ let mut __v = #x.to_vec(); __v.sort_by(#cmp); #rt::Vector::from(__v) }), &reprs_vec(el), r)?
                    }
                })
            }
            Op::Text(op) => {
                use graph_compiler::value::TextOp as T;
                // text inputs by reference; a list of text as a run-time vector
                let mut xs = Vec::new();
                for (i, t) in a.iter().enumerate() {
                    xs.push(match (op, i) {
                        (T::Join, 0) => self.expr_as(*t, &Repr::Vector(Box::new(Repr::Str)), cx)?,
                        _ => match &self.cx.terms[*t as usize] {
                            Term::Const(Value::Str(k)) if i > 0 => {
                                let k: &str = k;
                                quote!(#k)
                            }
                            _ if i > 0 && op == T::Replace => {
                                let e = self.expr(*t, cx, false)?;
                                quote!((#e).as_str())
                            }
                            _ => self.expr(*t, cx, false)?,
                        },
                    });
                }
                let (x, y, z) = (xs.first(), xs.get(1), xs.get(2));
                Ok(match op {
                    T::Split => quote!(#rt::Vector::from(#rt::text::split(&#x, &#y))),
                    T::Chars => quote!(#rt::Vector::from(#rt::text::chars(&#x))),
                    T::Join => quote!({ let __parts = #x; #rt::text::join(__parts.iter(), &#y) }),
                    T::Trim => quote!((#x).trim().to_string()),
                    T::Upper => quote!((#x).to_uppercase()),
                    T::Lower => quote!((#x).to_lowercase()),
                    T::Replace => quote!((#x).replace(#y, #z)),
                    // a regex that is only a text written out, with anything before or after
                    // it, is the `str` method a Rust programmer would write: no regex is built
                    T::Matches => match a.get(1).map(|t| &self.cx.terms[*t as usize]) {
                        Some(Term::Const(Value::Str(re))) => match literal_regex(re) {
                            Some((false, lit, false)) => quote!((::core::convert::AsRef::<str>::as_ref(&#x) == #lit)),
                            Some((false, lit, true)) => quote!((#x).starts_with(#lit)),
                            Some((true, lit, false)) => quote!((#x).ends_with(#lit)),
                            Some((true, lit, true)) => quote!((#x).contains(#lit)),
                            // (round 5) a fixed number of ASCII characters, each one of some:
                            // a slice pattern over the bytes, no regex engine
                            None => match byte_pattern(re) {
                                Some(pats) => quote!(matches!((#x).as_bytes(), [#(#pats),*])),
                                None => quote!(#rt::text::matches(&#x, &#y)),
                            },
                        },
                        _ => quote!(#rt::text::matches(&#x, &#y)),
                    },
                })
            }
            Op::Format => {
                let Term::Const(Value::Str(text)) = &self.cx.terms[a[0] as usize] else {
                    return bug("format without its text");
                };
                // an output written out by `format` already is written here as itself, not
                // again from its parts
                let (text, holes) = self.refold_format(&text.to_string(), &a[1..], a);
                // one hole, a join of the texts a loop makes: written into the one text
                if let ([h], Some((pre, post))) = (holes.as_slice(), one_hole(&text)) {
                    if let Term::Prim(Op::Text(graph_compiler::value::TextOp::Join), j) =
                        self.cx.terms[*h as usize].clone()
                    {
                        if j.len() == 2
                            && (!cx.plan.slots.contains(h) || cx.tpl.is_some() || self.hosted_steps.contains(h))
                            && (!cx.plan.slots.contains(&j[0]) || cx.tpl.is_some())
                            && matches!(
                                self.cx.terms[j[0] as usize],
                                Term::Each(EachKind::Map, _, _)
                            )
                        {
                            return self.fused_join(&j, cx, &pre, &post);
                        }
                    }
                }
                let mut xs = Vec::new();
                for t in &holes {
                    // a replaced text, a text, or a slot, written without a copy
                    if !cx.plan.slots.contains(t) || cx.tpl.is_some() {
                        if let Some(m) = self.display_arg(*t, false, cx)? {
                            xs.push(m);
                            continue;
                        }
                    }
                    // one of some known texts: borrowed from fixed memory
                    if (!cx.plan.slots.contains(t) || cx.tpl.is_some())
                        && matches!(self.cx.terms[*t as usize], Term::Select(..))
                        && self.is_static_text(*t)
                    {
                        xs.push(self.static_text(*t, cx)?.unwrap());
                        continue;
                    }
                    if self.repr(*t)? == Repr::Str {
                        xs.push(self.expr_ref(*t, cx)?);
                    } else {
                        xs.push(self.expr(*t, cx, false)?);
                    }
                }
                Ok(quote!(::std::format!(#text, #(#xs),*)))
            }
            Op::At => self.list_at_or_none(a[0], a[1], r, cx),
            Op::Index => {
                let el = match &reprs[0] {
                    Repr::Vector(e) => (**e).clone(),
                    Repr::Tuple(rs) if !rs.is_empty() && rs.iter().all(|x| x == &rs[0]) => {
                        rs[0].clone()
                    }
                    Repr::Tuple(_) => r.clone(),
                    other => return bug(format!("indexing {other:?}")),
                };
                // the list read where it is when it is a run-time vector already
                let v = if reprs[0] == Repr::Vector(Box::new(el.clone())) {
                    self.expr_ref(a[0], cx)?
                } else {
                    self.expr_as(a[0], &Repr::Vector(Box::new(el.clone())), cx)?
                };
                let i = self.expr(a[1], cx, false)?;
                self.coerce(
                    quote!(#v.get(#i as usize).expect("position proven in range").clone()),
                    &el,
                    r,
                )
            }
            Op::MapAt | Op::Has => {
                let m = self.expr_ref(a[0], cx)?;
                match &reprs[0] {
                    Repr::Map(kr, vr) | Repr::HashMap(kr, vr) => {
                        // the key looked up where it is kept
                        let _ = kr;
                        let k = self.lookup_key(a[0], a[1], cx)?;
                        // one lookup for each key, however often it is asked; a key only
                        // asked about (no value read at it anywhere) is `contains_key`
                        let value_read = self.maps.gets.contains_key(&(a[0], a[1]))
                            || self.cx.terms.iter().any(|x| {
                                matches!(x, Term::Prim(Op::MapAt, b) if b.len() == 2 && b[0] == a[0] && b[1] == a[1])
                            });
                        if (cx.locals || cx.tpl.is_some()) && (op != Op::Has || value_read) {
                            let g = self.got(a[0], a[1], cx)?;
                            return match op {
                                Op::Has => Ok(quote!(#g.is_some())),
                                _ => self.coerce(
                                    quote!(#g.expect("key proven present").clone()),
                                    vr,
                                    r,
                                ),
                            };
                        }
                        match op {
                            Op::Has => Ok(quote!(#m.contains_key(#k))),
                            Op::MapAt => self.coerce(
                                quote!(#m.get(#k).expect("key proven present").clone()),
                                vr,
                                r,
                            ),
                            _ => bug("a map read by key"),
                        }
                    }
                    Repr::Vector(_) => {
                        let ct = Repr::Int(IntTy::I128);
                        let k = self.expr_as(a[1], &ct, cx)?;
                        match op {
                            Op::Has => {
                                Ok(quote!({ let __k = #k; __k >= 0 && (__k as usize) < #m.len() }))
                            }
                            _ => bug("a vector read by key"),
                        }
                    }
                    other => bug(format!("a key lookup in {other:?}")),
                }
            }
            Op::Push => {
                let Repr::Vector(el) = r else {
                    return bug("push to a non-vector");
                };
                let (v, x) = (self.expr_as(a[0], r, cx)?, self.expr_as(a[1], el, cx)?);
                Ok(quote!(#v.push(#x)))
            }
            Op::Concat => {
                let (v, w) = (self.expr_as(a[0], r, cx)?, self.expr_as(a[1], r, cx)?);
                Ok(quote!(#v.concat(&#w)))
            }
            Op::Keys => {
                let m = self.expr(a[0], cx, false)?;
                let own = match &reprs[0] {
                    Repr::Map(k, _) => Repr::Vector(k.clone()),
                    other => return bug(format!("the keys of {other:?}")),
                };
                self.coerce(quote!(#m.keys()), &own, r)
            }
            Op::Assoc => {
                let Repr::Map(kr, vr) = r else {
                    return bug("assoc on a non-map");
                };
                let (m, k, v) = (
                    self.expr_as(a[0], r, cx)?,
                    self.expr_as(a[1], kr, cx)?,
                    self.expr_as(a[2], vr, cx)?,
                );
                Ok(quote!(#m.insert(#k, #v)))
            }
        }
    }

    fn guard_expr(&mut self, g: &Guard, cx: &Ctx) -> G<TokenStream> {
        if guard_is_true(g) {
            return Ok(quote!(true));
        }
        let mut alts = Vec::new();
        for conj in g {
            let mut lits: Vec<_> = conj.iter().copied().collect();
            // A value is one thing. Once the condition says which member of its set it is,
            // or which constant it equals, saying that it is none of the others adds nothing.
            let which = |cx: &Cx, c: TermId| -> Option<(TermId, TermId)> {
                match &cx.terms[c as usize] {
                    Term::TagIs(x, TagKey::Alt(_)) => Some((*x, c)),
                    Term::Same(a, b) => match (&cx.terms[*a as usize], &cx.terms[*b as usize]) {
                        (Term::Const(_), Term::Const(_)) => None,
                        (_, Term::Const(_)) => Some((*a, *b)),
                        (Term::Const(_), _) => Some((*b, *a)),
                        _ => None,
                    },
                    _ => None,
                }
            };
            let chosen: BTreeSet<TermId> = lits
                .iter()
                .filter(|l| l.1)
                .filter_map(|l| which(self.cx, l.0))
                .map(|w| w.0)
                .collect();
            lits.retain(|(c, truth)| {
                *truth || !which(self.cx, *c).is_some_and(|w| chosen.contains(&w.0))
            });
            lits.sort_by_key(|(c, _)| (cx.plan.level.get(c).copied().unwrap_or(0), *c));
            let mut parts = Vec::new();
            let key_lits = lits.clone();
            for (c, truth) in lits {
                if cx.plan.slots.contains(&c) {
                    let (v, opt) = self.slot_place(c, cx);
                    let cr = self.repr(c)?;
                    if cr != Repr::Bool {
                        return bug("a non-boolean condition");
                    }
                    parts.push(if opt {
                        quote!(#v == Some(#truth))
                    } else if truth {
                        quote!(#v)
                    } else {
                        quote!((!#v))
                    });
                } else {
                    let e = self.expr_as(c, &Repr::Bool, cx)?;
                    parts.push(if truth { quote!(#e) } else { quote!(!#e) });
                }
            }
            // A condition of several parts is computed once, where it is first needed, and
            // named: the same conditions guard many values, and writing each out in full
            // every time is what made generated code large and slow to compile.
            if parts.len() > 2 {
                let key: Vec<(TermId, bool)> = key_lits;
                let name = match self.out.clauses.get(&key) {
                    Some(n) => n.clone(),
                    None => {
                        let n = format_ident!("__c{}", self.out.clauses.len());
                        self.out
                            .clause_lets
                            .push(quote!(let #n: bool = #(#parts)&&*;));
                        self.out.clauses.insert(key, n.clone());
                        n
                    }
                };
                alts.push(quote!(#name));
            } else {
                alts.push(quote!((#(#parts)&&*)));
            }
        }
        if alts.is_empty() {
            return Ok(quote!(false));
        }
        if alts.len() > 3 {
            let key: Vec<Vec<(TermId, bool)>> =
                g.iter().map(|c| c.iter().copied().collect()).collect();
            let name = match self.out.guards_seen.get(&key) {
                Some(n) => n.clone(),
                None => {
                    let n = format_ident!("__g{}", self.out.guards_seen.len());
                    self.out
                        .clause_lets
                        .push(quote!(let #n: bool = #(#alts)||*;));
                    self.out.guards_seen.insert(key, n.clone());
                    n
                }
            };
            return Ok(quote!(#name));
        }
        Ok(quote!((#(#alts)||*)))
    }

    /// The Rust `fn` for a template, its instances remembered.
    fn template(&mut self, tpl: usize) -> G<()> {
        if !self.tpls.tpl_done.insert(tpl) {
            return Ok(());
        }
        // a template is a Rust `fn` of its own: the conditions named in whatever is being
        // generated around it are not in its scope
        let saved = (
            std::mem::take(&mut self.out.clauses),
            std::mem::take(&mut self.out.guards_seen),
            std::mem::take(&mut self.out.clause_lets),
            std::mem::take(&mut self.tpls.tpl_slot_opt),
            std::mem::take(&mut self.maps.gets),
            std::mem::take(&mut self.tpls.tpl_locals),
        );
        let r = self.template_body(tpl);
        (
            self.out.clauses,
            self.out.guards_seen,
            self.out.clause_lets,
            self.tpls.tpl_slot_opt,
            self.maps.gets,
            self.tpls.tpl_locals,
        ) = saved;
        r
    }

    fn template_body(&mut self, tpl: usize) -> G<()> {
        let rt = rt();
        let Some(body) = self.cx.templates[tpl].body else {
            return bug("a template with no run-time body");
        };
        let params = self.cx.templates[tpl].params.clone();
        let captured = self.cx.templates[tpl].captured.clone();
        let leaves: BTreeSet<TermId> = captured.iter().copied().collect();
        let p = plan(self.cx, &[body], &leaves);
        let ports: Vec<Port> = Vec::new();
        let cx = Ctx {
            plan: &p,
            tpl: Some(tpl),
            leaves: &captured,
            ports: &ports,
            locals: false,
        };
        let rr = diag(
            self.cx
                .repr_of(&self.cx.templates[tpl].result.clone(), self.span),
        )?;
        let rty = self.ty(&rr);
        let plain = self.tpls.plain_tpls.contains(&tpl);
        let by_ref = self.tpls.ref_tpls.contains(&tpl);
        let answered = self.tpls.answered.get(&tpl).copied();
        // (a template that asks for its own answers: one expression where that asks for each
        // answer once, as its program does)
        if let Some(keep) = answered {
            if let Some((sig, work)) = self.answer_expr(tpl, body, &rr)? {
                let name = self.tpl_ident(tpl);
                return self.answered_template(tpl, keep, &name, &sig, work, &rty);
            }
        }
        let mut sig = Vec::new();
        let mut key = {
            let seed = Literal::u128_suffixed(0x7e39_0000 + tpl as u128);
            quote!(#seed)
        };
        let mut inputs: Vec<(Ident, Repr)> = Vec::new();
        for (i, d) in params.iter().enumerate() {
            inputs.push((
                format_ident!("p{}", i),
                diag(self.cx.repr_of(d, self.span))?,
            ));
        }
        for (j, c) in captured.iter().enumerate() {
            // (a flag folded into the map it guards is not given)
            if self.refuse.false_terms.contains(c) {
                continue;
            }
            inputs.push((format_ident!("c{}", j), self.repr(*c)?));
        }
        for (n, r) in &inputs {
            let t = self.ty(r);
            if by_ref && !self.is_copy(r) {
                sig.push(quote!(#n: &#t));
            } else {
                sig.push(quote!(#n: #t));
            }
            // an instance remembered by the identities of what it was given (only where
            // instances demand each other: a template that recurses)
            if !plain && answered.is_none() {
                let idf = self.id_fn(r)?;
                key = quote!(#rt::mix(#key, #idf(&#n)));
            }
        }
        let (lookup, remember) = (
            quote!(if let Some(__v) = st.get::<#rty>(__key) { return Ok(__v); }),
            quote!(st.put(__key, __r.clone());),
        );
        let mut lets = Vec::new();
        // its locals named as the program reads them, apart from its parameters
        let mut taken: BTreeSet<String> = inputs.iter().map(|(n, _)| n.to_string()).collect();
        self.tpls.tpl_locals.clear();
        for t in &p.order {
            let mut n = self.term_name(*t);
            while !taken.insert(n.clone()) {
                n.push('_');
            }
            self.tpls.tpl_locals.insert(*t, format_ident!("{}", n));
        }
        for t in &p.order {
            if *t == body {
                continue;
            }
            // (a fold over a list's tails: a tail of its key, `rest` or `xs[2..]`, is only ever
            // the key its own member a few keys back is asked at, which the loop keeps: never
            // made)
            if matches!(answered, Some(graph_compiler::Answers::Folded { .. }))
                && (matches!(&self.cx.terms[*t as usize], Term::Field(_, Value::Kw(f)) if &**f == "rest")
                    || matches!(&self.cx.terms[*t as usize], Term::Prim(Op::List(graph_compiler::value::ListOp::Slice), _)))
                && self.cx.asked_back(tpl, *t).is_some()
            {
                continue;
            }
            let (v, tr) = (self.tpls.tpl_locals[t].clone(), self.repr(*t)?);
            if !guard_is_true(&p.guards[t]) {
                self.tpls.tpl_slot_opt.insert(*t);
            }
            // a part of a member given by reference: borrowed, not copied
            let field_of = match self.cx.terms[*t as usize] {
                Term::Field(x, _) if matches!(self.cx.terms[x as usize], Term::Param(..)) => {
                    Some(x)
                }
                _ => None,
            };
            let part_of_param = !self.tpls.tpl_slot_opt.contains(t)
                && by_ref
                && !self.is_copy(&tr)
                && field_of.is_some_and(|x| matches!(self.repr(x), Ok(Repr::Tuple(_))));
            if part_of_param {
                let ty = self.ty(&tr);
                let x = field_of.unwrap();
                let Term::Field(_, k) = self.cx.terms[*t as usize].clone() else {
                    unreachable!()
                };
                let idx = k
                    .as_num()
                    .and_then(|n| usize::try_from(n.to_integer()).ok());
                let Ok(Repr::Tuple(rs)) = self.repr(x) else {
                    unreachable!()
                };
                if let Some(idx) = idx.filter(|i| rs.get(*i) == Some(&tr)) {
                    let xe = self.expr_ref(x, &cx)?;
                    let lit = Literal::usize_unsuffixed(idx);
                    lets.append(&mut self.out.clause_lets);
                    lets.push(quote!(let #v: &#ty = &(#xe).#lit;));
                    self.ref_slots.insert(*t);
                    continue;
                }
            }
            let (ty, e) = (self.ty(&tr), self.expr(*t, &cx, true)?);
            if self.tpls.tpl_slot_opt.contains(t) {
                let g = self.guard_expr(&p.guards[t], &cx)?;
                lets.append(&mut self.out.clause_lets);
                lets.push(
                    quote!(let #v: ::core::option::Option<#ty> = if #g { Some(#e) } else { None };),
                );
            } else {
                lets.append(&mut self.out.clause_lets);
                lets.push(quote!(let #v: #ty = #e;));
            }
        }
        let be = self.expr(body, &cx, true)?;
        // (what the body named on the way, `__found0`, before it)
        lets.append(&mut self.out.clause_lets);
        let br = self.repr(body)?;
        let be = self.coerce(be, &br, &rr)?;
        // a captured list every loop gives as one a store keeps, that the body only walks,
        // counts or reads at a place: a slice, so the loop lends it as it is kept
        if plain && by_ref {
            let whole = quote!(#(#lets)* #be);
            for (j, c) in captured.iter().enumerate() {
                if self.refuse.false_terms.contains(c) {
                    continue;
                }
                let Ok(Repr::Vector(el)) = self.repr(*c) else { continue };
                let n = format_ident!("c{}", j);
                if !slice_reads_only(&whole, &n.to_string()) || !self.given_kept_lists(tpl, j, &el) {
                    continue;
                }
                let et = self.ty(&el);
                if let Some(at) = sig.iter().position(|x| x.to_string().starts_with(&format!("{n} :"))) {
                    sig[at] = quote!(#n: &[#et]);
                    self.tpls.slice_caps.insert((tpl, j));
                }
            }
        }
        let name = self.tpl_ident(tpl);
        if let Some(keep) = answered {
            return self.answered_template(tpl, keep, &name, &sig, quote!(#(#lets)* #be), &rty);
        }
        if plain {
            // a test that instantiates no template: a plain `fn`, nothing remembered; a
            // `const fn` when it reads only numbers and Bools and calls nothing else
            let constness = if !by_ref
                && inputs.iter().all(|(_, r)| self.is_copy(r))
                && self.is_copy(&rr)
                && Self::const_body(&quote!(#(#lets)* #be))
            {
                self.tpls.const_tpls.insert(tpl);
                quote!(const)
            } else {
                quote!()
            };
            self.out.helpers.push(quote! {
                #constness fn #name(#(#sig),*) -> #rty {
                    #(#lets)*
                    #be
                }
            });
            // a text written by `format`: also a `fn` that writes it onto a text being made
            // (a loop that joins such texts writes each in place, making none)
            if let Some(args) = format_args_of(&be) {
                let into = format_ident!("{}_into", name);
                self.out.helpers.push(quote! {
                    fn #into(out: &mut ::std::string::String, #(#sig),*) {
                        #(#lets)*
                        let _ = ::core::write!(out, #args);
                    }
                });
                self.tpls.into_tpls.insert(tpl);
            }
            return Ok(());
        }
        self.out.helpers.push(quote! {
            fn #name(st: &mut #rt::TemplateMemo, #(#sig),*) -> ::core::result::Result<#rty, #rt::Trap> {
                let __key = #key;
                #lookup
                if !st.enter(__key) {
                    return Err(#rt::Trap { failure: ::std::string::String::from("a value demanded its own result: it is defined by itself without end") });
                }
                let __r = (|| -> ::core::result::Result<#rty, #rt::Trap> {
                    #(#lets)*
                    Ok(#be)
                })();
                st.leave(__key);
                let __r = __r?;
                #remember
                Ok(__r)
            }
        });
        Ok(())
    }

    /// A template that asks for its own answers, as a `fn` that recurses (`Term::Call` in a
    /// struct written demand-driven): with `Recomputed`, the `fn` alone (a `const fn` when its
    /// work can be); else given its table last (`answers`), which it reads before working an
    /// answer out and adds the answer to after. Its givens are named as the definition names
    /// them.
    fn answered_template(
        &mut self,
        tpl: usize,
        keep: graph_compiler::Answers,
        name: &Ident,
        sig: &[TokenStream],
        body: TokenStream,
        rty: &TokenStream,
    ) -> G<()> {
        let (of, given, _) = self.cx.answers[&tpl].clone();
        let asked = asked_of(&of, &self.cx.templates[tpl].name);
        let n = self.cx.templates[tpl].params.len();
        let by = given.iter().map(|g| format!("`{g}`")).collect::<Vec<_>>().join(", ");
        let ps: Vec<Ident> = (0..n).map(|i| format_ident!("p{}", i)).collect();
        let key = if n == 1 { quote!(#(#ps)*) } else { quote!((#(#ps),*)) };
        let asking = self.tpls.asking.contains(&tpl);
        // (a body of one expression or one block is not put in another block)
        let one = {
            let v: Vec<proc_macro2::TokenTree> = body.clone().into_iter().collect();
            matches!(v.as_slice(), [proc_macro2::TokenTree::Group(_)])
                || !v.iter().any(|t| matches!(t, proc_macro2::TokenTree::Punct(p) if p.as_char() == ';'))
        };
        let work = if one { body.clone() } else { quote!({ #body }) };
        let f = if let graph_compiler::Answers::Folded { from, window } = keep {
            // a recurrence: one loop from the least key up to the key asked, each member
            // worked out from the `window` before it, kept in locals (`back1` the member one
            // key back, …), as a Rust programmer writes one
            let rr = diag(self.cx.repr_of(&self.cx.templates[tpl].result.clone(), self.span))?;
            let zero = match &rr {
                Repr::Int(t) => int_lit(&Rat::from_integer(0.into()), *t),
                Repr::F64 => quote!(0.0f64),
                Repr::F32 => quote!(0.0f32),
                Repr::Bool => quote!(false),
                // (a struct kept by a store, the member of a rule over lists: the loop's first
                // tail is `[]`, whose member reads none before it, so this is never read)
                Repr::Extern(_) if self.is_copy(&rr) => quote!(<#rty as ::core::default::Default>::default()),
                _ => return bug("a fold whose members are not numbers, Bools or structs"),
            };
            if n != 1 || asking {
                return bug("a fold of more than one given, or whose asks are not seen to end");
            }
            let kd = self.cx.templates[tpl].params[0].clone();
            let kr = diag(self.cx.repr_of(&kd, self.span))?;
            let kt = self.ty(&kr);
            let at = if post::ident_count(body.clone(), "at") == 0 { format_ident!("at") } else { format_ident!("at_") };
            let p0 = format_ident!("p0");
            // a rule keyed by lists: its keys counted by their lengths, so the loop is over the
            // tails of the list asked, shortest (`[]`) first, each the key of one member
            if let Repr::Vector(el) = &kr {
                if window == 0 || from != 0 {
                    return bug("a fold over lists that is not counted from `[]`");
                }
                let et = self.ty(el);
                let g = given.first().cloned().unwrap_or_else(|| at.to_string());
                // (the list asked is named as the definition names its key, `xs`, where nothing
                // else of the work is)
                let at = if g != "x" && g != "k" && !g.starts_with("back") && post::ident_count(body.clone(), &g) == 0 && !post::is_keyword(&g) && g.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                    format_ident!("{}", g)
                } else {
                    at
                };
                if window > 1 {
                    // the members at the tails a few members shorter, kept in locals (`back1`
                    // the member at the tail one shorter, …): each tail's member worked out
                    // from them
                    let backs: Vec<Ident> = (1..=window).map(|i| format_ident!("back{}", i)).collect();
                    let kept = backs.iter().enumerate().map(|(i, b)| format!("`{b}` the member at the tail {} shorter", i + 1)).collect::<Vec<_>>().join(", ");
                    let doc = format!(" {asked} at `{g}`: worked out for each tail of `{g}` from `[]` up, each from the {window} members before it, which are all that is kept ({kept}).");
                    let zeros = backs.iter().map(|_| zero.clone());
                    let shifted = &backs[..window - 1];
                    let back1 = &backs[0];
                    return Ok(self.out.helpers.push(quote! {
                        #[doc = #doc]
                        fn #name(#at: &[#et]) -> #rty {
                            let (#(mut #backs),*) = (#(#zeros),*);
                            for k in (0..=#at.len()).rev() {
                                let #p0 = &#at[k..];
                                let v = #work;
                                (#(#backs),*) = (v, #(#shifted),*);
                            }
                            #back1
                        }
                    }));
                }
                let doc = format!(" {asked} at `{g}`: worked out for each tail of `{g}` from `[]` up, each from the member at the tail one shorter, which is all that is kept (`back1`).");
                // a `match` on the list whose first arm is `[]`: that arm the start, and the
                // other a step given each member, oldest first
                if let Some((base, step)) = self.list_fold_arms(tpl, &rr)? {
                    return Ok(self.out.helpers.push(quote! {
                        #[doc = #doc]
                        fn #name(#at: &[#et]) -> #rty {
                            let mut back1 = #base;
                            for &x in #at.iter().rev() {
                                #step
                            }
                            back1
                        }
                    }));
                }
                return Ok(self.out.helpers.push(quote! {
                    #[doc = #doc]
                    fn #name(#at: &[#et]) -> #rty {
                        let mut back1 = #zero;
                        for k in (0..=#at.len()).rev() {
                            let #p0 = &#at[k..];
                            back1 = #work;
                        }
                        back1
                    }
                }));
            }
            let start = Literal::i128_unsuffixed(from);
            let backs: Vec<Ident> = (1..=window).map(|i| format_ident!("back{}", i)).collect();
            let g = given.first().cloned().unwrap_or_else(|| "p0".into());
            let kept = backs
                .iter()
                .enumerate()
                .map(|(i, b)| format!("`{b}` is `{of}[{g} - {}]`", i + 1))
                .collect::<Vec<_>>()
                .join(", ");
            let doc = format!(" {asked} at `{at}`: worked out for each `{g}` from {from} up to `{at}`, each from the {} before it, which are all that is kept ({kept}).", match window { 1 => "member".to_string(), w => format!("{w} members") });
            let back1 = &backs[0];
            if window == 1 {
                quote! {
                    #[doc = #doc]
                    fn #name(#at: #kt) -> #rty {
                        let mut #back1 = #zero;
                        for #p0 in #start..=#at {
                            #back1 = #work;
                        }
                        #back1
                    }
                }
            } else {
                let zeros = backs.iter().map(|_| zero.clone());
                let shifted = &backs[..window - 1];
                quote! {
                    #[doc = #doc]
                    fn #name(#at: #kt) -> #rty {
                        let (#(mut #backs),*) = (#(#zeros),*);
                        for #p0 in #start..=#at {
                            let v = #work;
                            (#(#backs),*) = (v, #(#shifted),*);
                        }
                        #back1
                    }
                }
            }
        } else if asking {
            // an ask of givens being worked out (`asking`) is `Err`: that answer needs itself
            let rt = rt();
            let mut keys = Vec::new();
            for d in self.cx.templates[tpl].params.clone() {
                let r = diag(self.cx.repr_of(&d, self.span))?;
                keys.push(self.ty(&r));
            }
            let kt = if keys.len() == 1 { quote!(#(#keys)*) } else { quote!((#(#keys),*)) };
            let failure = format!("{asked} asks for itself with the same {by}: it has no value");
            let mark = quote! {
                if !asking.insert(#key) {
                    return Err(#rt::Trap { failure: ::std::string::String::from(#failure) });
                }
            };
            if keep == graph_compiler::Answers::Recomputed {
                let doc = format!(" {asked} at {by}, worked out again at each ask; `Err` when it asks for an answer it is working out (`asking`, the {by} being worked on): that answer needs itself.");
                quote! {
                    #[doc = #doc]
                    fn #name(#(#sig,)* asking: &mut ::std::collections::HashSet<#kt>) -> ::core::result::Result<#rty, #rt::Trap> {
                        #mark
                        let v = #work;
                        asking.remove(&#key);
                        Ok(v)
                    }
                }
            } else {
                let (table, _, _) = self.answers_table(tpl, keep)?;
                let doc = format!(" {asked} at {by}: kept in `answers`, by {by}; `Err` when it asks for an answer it is working out (`asking`): that answer needs itself.");
                quote! {
                    #[doc = #doc]
                    fn #name(#(#sig,)* answers: &mut #table, asking: &mut ::std::collections::HashSet<#kt>) -> ::core::result::Result<#rty, #rt::Trap> {
                        if let Some(v) = answers.get(&#key) {
                            return Ok(*v);
                        }
                        #mark
                        let v = #work;
                        asking.remove(&#key);
                        answers.insert(#key, v);
                        Ok(v)
                    }
                }
            }
        } else if keep == graph_compiler::Answers::Recomputed {
            let doc = format!(" {asked} at {by}, worked out again at each ask.");
            let constness = if Self::const_body(&body) { quote!(const) } else { quote!() };
            quote! {
                #[doc = #doc]
                #constness fn #name(#(#sig),*) -> #rty {
                    #body
                }
            }
        } else {
            let (table, _, _) = self.answers_table(tpl, keep)?;
            let doc = format!(" {asked} at {by}: kept in `answers`, by {by}.");
            quote! {
                #[doc = #doc]
                fn #name(#(#sig,)* answers: &mut #table) -> #rty {
                    if let Some(v) = answers.get(&#key) {
                        return *v;
                    }
                    let v = #work;
                    answers.insert(#key, v);
                    v
                }
            }
        };
        // the givens as the definition names them, where no other name of the `fn` is theirs
        let mut f = f;
        for (i, g) in given.iter().enumerate().take(n) {
            if post::ident_count(f.clone(), g) == 0 {
                f = rename_ident(f, &format!("p{i}"), Some(&format_ident!("{}", g)));
            }
        }
        self.out.helpers.push(f);
        Ok(())
    }

    /// The work of a template that asks for its own answers, as one expression with no step
    /// named (`if n < 2 { … } else { fib(n - 1).checked_add(fib(n - 2)) … }`), and its
    /// parameters; `None` when that expression would ask for an answer more times than the
    /// template's work does (a step read in two places), so its steps are named instead.
    fn answer_expr(&mut self, tpl: usize, body: TermId, rr: &Repr) -> G<Option<(Vec<TokenStream>, TokenStream)>> {
        let empty = Plan {
            order: vec![],
            slots: BTreeSet::new(),
            guards: BTreeMap::new(),
            reads_ports: BTreeMap::new(),
            reads_slots: BTreeMap::new(),
            level: BTreeMap::new(),
            cyclic: false,
        };
        let ports: Vec<Port> = Vec::new();
        let cx = Ctx { plan: &empty, tpl: Some(tpl), leaves: &[], ports: &ports, locals: false };
        let mut sig = Vec::new();
        for (i, d) in self.cx.templates[tpl].params.clone().iter().enumerate() {
            let r = diag(self.cx.repr_of(d, self.span))?;
            let (n, t) = (format_ident!("p{}", i), self.ty(&r));
            sig.push(quote!(#n: #t));
        }
        self.out.clause_lets.clear();
        self.tpls.tpl_locals.clear();
        self.tpls.tpl_slot_opt.clear();
        let e = self.expr_as(body, rr, &cx)?;
        let lets = std::mem::take(&mut self.out.clause_lets);
        let work = quote!(#(#lets)* #e);
        // each place the work asks, once
        let name = self.tpl_ident(tpl).to_string();
        let asks = {
            let (mut n, mut seen, mut stack) = (0, BTreeSet::new(), vec![body]);
            while let Some(t) = stack.pop() {
                if !seen.insert(t) {
                    continue;
                }
                if matches!(self.cx.terms[t as usize], Term::Call(y, _) if y == tpl) {
                    n += 1;
                }
                stack.extend(self.cx.terms[t as usize].children());
            }
            n
        };
        Ok((post::ident_count(work.clone(), &name) <= asks).then_some((sig, work)))
    }

    /// A list a step only reads, read where it is kept (a `Vec` Rust gave, or a store whose
    /// members are `el`): not copied member by member first. `made` where it is neither.
    fn list_read_where_it_is(&mut self, t: TermId, tr: &Repr, el: &Repr, made: &TokenStream, cx: &Ctx) -> G<TokenStream> {
        Ok(match tr {
            Repr::Vector(_) => self.expr_ref(t, cx)?,
            other if self.list_elem_repr(other).as_ref() == Some(el) => self.expr_ref(t, cx)?,
            _ => made.clone(),
        })
    }

    /// A fold over a list's tails (`postlude.folds` of a rule over lists) whose work is a
    /// choice on whether its key is `[]`: the member at `[]` and the step, as Rust (the
    /// statements that set `back1`, its steps read twice named before it), the step reading
    /// the key's first member as `x` and nothing else of the key (its member at the rest is
    /// `back1`). `None` for any other work, written as a loop over the tails.
    fn list_fold_arms(&mut self, tpl: usize, rr: &Repr) -> G<Option<(TokenStream, TokenStream)>> {
        let Some(body) = self.cx.templates[tpl].body else { return Ok(None) };
        let strip = |cx: &graph_compiler::Cx, mut t: TermId| {
            while let Term::Cast(x) = cx.terms[t as usize] {
                t = x;
            }
            t
        };
        let key = |cx: &graph_compiler::Cx, t: TermId| matches!(cx.terms[strip(cx, t) as usize], Term::Param(y, 0) if y == tpl);
        let Term::Select(c, a, b) = self.cx.terms[strip(self.cx, body) as usize].clone() else { return Ok(None) };
        // (`len <= 0`, `len == 0`, `len < 1`: the key is `[]`)
        let empty = match &self.cx.terms[strip(self.cx, c) as usize] {
            Term::Prim(op @ (Op::Le | Op::Eq | Op::Lt), xs) if xs.len() == 2 => {
                let len = matches!(&self.cx.terms[strip(self.cx, xs[0]) as usize], Term::Prim(Op::Len, l) if l.len() == 1 && key(self.cx, l[0]));
                let n = match &self.cx.terms[strip(self.cx, xs[1]) as usize] {
                    Term::Const(Value::Num(r)) if r.is_integer() => num_traits::ToPrimitive::to_i64(&r.to_integer()),
                    _ => None,
                };
                len && matches!((op, n), (Op::Le | Op::Eq, Some(0)) | (Op::Lt, Some(1)))
            }
            _ => false,
        };
        if !empty {
            return Ok(None);
        }
        let empty_plan = Plan {
            order: vec![],
            slots: BTreeSet::new(),
            guards: BTreeMap::new(),
            reads_ports: BTreeMap::new(),
            reads_slots: BTreeMap::new(),
            level: BTreeMap::new(),
            cyclic: false,
        };
        let ports: Vec<Port> = Vec::new();
        let cx = Ctx { plan: &empty_plan, tpl: Some(tpl), leaves: &[], ports: &ports, locals: false };
        self.out.clause_lets.clear();
        let base = self.expr_as(a, rr, &cx)?;
        if !self.out.clause_lets.is_empty() {
            self.out.clause_lets.clear();
            return Ok(None);
        }
        // (a step the step reads twice, `smooth` of a struct whose `rate` reads it too: worked
        // out once, before it, `let smooth = …;`; the steps counted where they are reached
        // first, so a step inside one read twice is not named apart)
        let mut times: BTreeMap<TermId, usize> = BTreeMap::new();
        let mut stack = vec![b];
        while let Some(t) = stack.pop() {
            let n = times.entry(t).or_insert(0);
            *n += 1;
            if *n == 1 {
                stack.extend(self.cx.terms[t as usize].children());
            }
        }
        let twice: Vec<TermId> = times
            .iter()
            .filter(|(t, n)| **n >= 2 && matches!(self.cx.terms[**t as usize], Term::Prim(..) | Term::Select(..) | Term::MkRecord(_)))
            .map(|(t, _)| *t)
            .collect();
        let depth = self.locals.subst.len();
        let mut named = Vec::new();
        let mut taken: BTreeSet<String> = ["back1", "x", "p0"].iter().map(|s| s.to_string()).collect();
        for t in twice {
            let tr = match self.repr(t) {
                Ok(r) => r,
                Err(_) => continue,
            };
            let e = match self.expr_as(t, &tr, &cx) {
                Ok(e) => e,
                Err(e) => {
                    self.locals.subst.truncate(depth);
                    return Err(e);
                }
            };
            let mut n = self.term_name(t);
            while !taken.insert(n.clone()) {
                n.push('_');
            }
            let id = format_ident!("{}", n);
            named.push(quote!(let #id = #e;));
            self.locals.subst.push((t, quote!(#id)));
        }
        let step = self.expr_as(b, rr, &cx);
        self.locals.subst.truncate(depth);
        let step = step?;
        let lets = std::mem::take(&mut self.out.clause_lets);
        let step = quote!(#(#named)* #(#lets)* back1 = #step;);
        // the key's first member, as the step reads it, is the loop's `x`
        let mut firsts = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut stack = vec![b];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            if let Term::Field(x, k) = &self.cx.terms[t as usize] {
                if key(self.cx, *x) && k.as_num().is_some_and(|n| num_traits::Zero::is_zero(n)) {
                    firsts.insert(t);
                    continue;
                }
            }
            stack.extend(self.cx.terms[t as usize].children());
        }
        let mut text = step.to_string();
        for f in firsts {
            let read = self.expr(f, &cx, false)?.to_string();
            text = text.replace(&read, "x");
        }
        self.out.clause_lets.clear();
        let Ok(step) = text.parse::<TokenStream>() else { return Ok(None) };
        if post::ident_count(step.clone(), "p0") > 0 || post::ident_count(base.clone(), "p0") > 0 {
            return Ok(None);
        }
        Ok(Some((base, step)))
    }

    /// The Rust type of a template's table of answers, the expression that makes an empty
    /// one, and what it keeps, in words: graph-std's `Lru` of the capacity said, or a
    /// `HashMap` that keeps every answer; keyed by its givens (one, or a tuple of them).
    fn answers_table(&mut self, tpl: usize, keep: graph_compiler::Answers) -> G<(TokenStream, TokenStream, String)> {
        let mut keys = Vec::new();
        for d in self.cx.templates[tpl].params.clone() {
            let r = diag(self.cx.repr_of(&d, self.span))?;
            keys.push(self.ty(&r));
        }
        let key = if keys.len() == 1 { quote!(#(#keys)*) } else { quote!((#(#keys),*)) };
        let rr = diag(self.cx.repr_of(&self.cx.templates[tpl].result.clone(), self.span))?;
        let v = self.ty(&rr);
        Ok(match keep {
            graph_compiler::Answers::Lru(c) => {
                let cap = Literal::usize_unsuffixed(c);
                (
                    quote!(::graph_std::Lru<#key, #v>),
                    quote!(::graph_std::Lru::new(#cap)),
                    format!("the {} most recently used", thousands(c)),
                )
            }
            _ => (
                quote!(::std::collections::HashMap<#key, #v>),
                quote!(::std::collections::HashMap::new()),
                "every one".to_string(),
            ),
        })
    }

    // ------------------------------------------------------------ the graph type

    /// A struct Rust runs. It is written twice when a first writing finds what its values'
    /// own `fn`s should have known (an input one of them may own, see `Prepass`): the
    /// second writes them knowing it.
    ///
    /// Its items go in a private module of the program's name for it, re-exported: helpers
    /// take plain names there (an item of the module shadows whatever `use super::*` brings
    /// in) and nothing of the module but the struct's types reaches the crate. A helper two
    /// structs need is written in each.
    fn graph(&mut self, ge: &GraphExport) -> G<TokenStream> {
        let outer = std::mem::take(&mut self.out.helpers);
        self.module_reset();
        self.pre = Prepass::default();
        // the outputs known when compiling are constants of the struct, not values it works
        // out: what runs is the struct of the others
        let mut run = ge.clone();
        run.outputs.clear();
        // each output's index among those that run (none for a known one)
        let mut run_index: Vec<Option<usize>> = Vec::new();
        let mut known = Vec::new();
        // a whole known struct (`speed.unit`) is one constant of its plain type; a struct
        // value equal to one written before is named by where it is (`Self::SPEED_UNIT.dims`)
        let mut written: Vec<(String, TokenStream)> = Vec::new();
        for i in 0..=ge.outputs.len() {
            for ks in ge.known_structs.iter().filter(|k| k.at == i) {
                let osp = self.src.output(ge.span, &ks.name);
                let cname = Ident::new(&upper_snake(&ks.name), osp);
                let graph_compiler::book::lower::PlainVal::Struct(t, _) = &ks.value else {
                    return bug("a known struct output that is not a struct");
                };
                let ty = format_ident!("{}", t, span = osp).into_token_stream();
                let value = plain_val(&ks.value, &self.plain_types, None, &written);
                plain_record(&ks.value, &self.plain_types, quote!(Self::#cname), &mut written);
                known.push(KnownOut {
                    name: ks.name.to_lowercase(),
                    cname,
                    ty,
                    value,
                });
            }
            let Some(o) = ge.outputs.get(i) else { break };
            let mut k = o.term;
            while let Term::Cast(x) = self.cx.terms[k as usize] {
                k = x;
            }
            match self.cx.terms[k as usize].clone() {
                Term::Const(v) => {
                    let (ty, value, _) = self.known_tokens(&v, ge.span, true)?;
                    let osp = self.src.output(ge.span, &o.name);
                    let lower = o.name.to_lowercase();
                    let name = if lower != o.name && !ge.outputs.iter().any(|x| x.name == lower) {
                        lower
                    } else {
                        o.name.to_string()
                    };
                    known.push(KnownOut {
                        name,
                        cname: Ident::new(&upper_snake(&o.name), osp),
                        ty,
                        value,
                    });
                    run_index.push(None);
                }
                _ => {
                    run_index.push(Some(run.outputs.len()));
                    run.outputs.push(o.clone());
                }
            }
        }
        // the listed fields as they run: a known field is a constant, and a struct of known
        // fields only is none
        fn runs(s: &graph_compiler::Shape, ix: &[Option<usize>]) -> Option<graph_compiler::Shape> {
            use graph_compiler::Shape;
            match s {
                Shape::Out(o) => ix.get(*o).copied().flatten().map(Shape::Out),
                Shape::Struct { ty, fields } => {
                    let fields: Vec<(String, Shape)> = fields
                        .iter()
                        .filter_map(|(f, x)| runs(x, ix).map(|x| (f.clone(), x)))
                        .collect();
                    (!fields.is_empty()).then(|| Shape::Struct { ty: ty.clone(), fields })
                }
            }
        }
        run.listed = ge
            .listed
            .iter()
            .filter_map(|l| {
                runs(&l.shape, &run_index).map(|shape| graph_compiler::Listed { name: l.name.to_string(), shape })
            })
            .collect();
        let ge = &run;
        self.out.known = known;
        self.running = ge.parallel;
        // demand-driven where it can be (`lazy.rs`), else settled (`graph_pass`)
        let lazy = match self.lazy_pass(ge) {
            Ok(x) => Ok(x),
            Err(e) => {
                self.lazy = false;
                Err(e)
            }
        };
        self.maps.option_live.clear();
        let r = match lazy {
            Ok(Some(ts)) => Ok(ts),
            Err(e) => Err(e),
            Ok(None) => {
                self.out.helpers.clear();
                self.module_reset();
                match self.graph_pass(ge) {
            Ok(Ok(ts)) => Ok(ts),
            Ok(Err(pre)) => {
                self.pre = pre;
                match self.graph_pass(ge) {
                    Ok(Ok(ts)) => Ok(ts),
                    Ok(Err(_)) => bug("a struct written a third time"),
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        }
            }
        };
        let r = r.map_err(|e| self.name_the_output(ge, e));
        self.running = graph_compiler::Running::default();
        self.pre = Prepass::default();
        self.out.known.clear();
        // the struct types it outputs: one item each, for every struct that outputs it
        for t in std::mem::take(&mut self.out.types) {
            if !self.names.out_types.iter().any(|x| x.0 == t.0) {
                self.names.out_types.push(t);
            }
        }
        let inner = std::mem::replace(&mut self.out.helpers, outer);
        self.module_reset();
        // the program's paths are written from the invocation, one module out
        let decls = shift_relative(r?, 1);
        // (two that say the same are written once by `tidy`'s `share_fns`)
        let helpers: Vec<TokenStream> = inner
            .into_iter()
            .map(|h| shift_relative(h, 1))
            .collect();
        let mut used = BTreeSet::new();
        let decls = short_paths(decls, &mut used);
        let helpers: Vec<TokenStream> = helpers
            .into_iter()
            .map(|h| short_paths(h, &mut used))
            .collect();
        let uses: Vec<TokenStream> = SHORT_PATHS
            .iter()
            .filter(|(_, n, import)| *import && used.contains(*n))
            .map(|(p, _, _)| use_line(p))
            .collect();
        // in snake case (`mod price` for `Price`), and not the name of another item of the
        // expansion (an included file's module)
        let mut mn = upper_snake(&ge.name).to_lowercase();
        while self.names.mod_taken.contains(&mn) {
            mn.push('_');
        }
        self.names.mod_taken.insert(mn.clone());
        let m = match nav::ident(&mn, ge.span) {
            Some(m) => m,
            None => format_ident!("{}_", mn, span = ge.span),
        };
        let n = &ge.rust_name;
        // (all of the module's public items: its struct's four types; a re-export a crate does
        // not use is no warning when it is one `use` of them all)
        let _ = n;
        Ok(quote! {
            pub use #m::*;
            mod #m {
                use super::*;
                #(#uses)*
                #decls
                #(#helpers)*
            }
        })
    }

    /// Forget what the module being written holds (its helpers are written again in the
    /// next).
    /// An exported set of many values (`Count: in 0..=99`): the Rust type its members have,
    /// named for the set (`pub type Count = u8;`), as `Window` names its pool; and, when the
    /// set is narrower than that type, its test, a `const fn` where it can be
    /// (`pub const fn is_count(x: u8) -> bool`). A value of the type is what a struct's door
    /// takes, so the set is no newtype: Rust code tests a value with the `fn` before it gives
    /// it, or gives it and reads the struct's refusal.
    /// The Rust type of a set narrower than the Rust type of its members (the designer,
    /// 2026-11-24: "parse, don't validate"): a struct of one private field that only its
    /// `new` makes, testing the value with the set's test `tpl` (a template of one
    /// parameter). One type per set, whatever names it: the program's name for the set when
    /// it has one (the first written as itself; the other names are `pub type` aliases),
    /// else `hint` in UpperCamel (the field's name), with `owner` before it if another type
    /// has that name. `None` when the test holds for every value (nothing to check) or the
    /// test reads the value at another Rust type.
    fn newtype(&mut self, desc: &Rc<graph_compiler::value::Desc>, tpl: usize, hint: &str, owner: &str, named: Option<&str>, span: Span) -> G<Option<Ident>> {
        let Some(body) = self.cx.templates[tpl].body else { return Ok(None) };
        if self.cx.term_const_bool(body) == Some(true) {
            return Ok(None);
        }
        let r = diag(self.cx.repr_of(desc, span))?;
        let seen = diag(self.cx.repr_of(&self.cx.templates[tpl].params[0].clone(), span))?;
        if seen != r {
            return Ok(None);
        }
        let upper = graph_compiler::book::lower::upper_camel;
        // the same set: by its name, or (for a set of numbers, Bools or texts, whose
        // description says all of it) by what it is
        let scalar = matches!(r, Repr::Int(_) | Repr::Ratio(_) | Repr::BigRatio | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Str);
        // (round 5) ... and only when the description does say all of it: a set narrower than
        // its Rust type described as the whole type (`Str: r"[A-Z]{3}"` is described `Str`)
        // is not every set of that description (the REPL's `label: Order.label;` is no `Code`)
        let whole_type = match (&**desc, &r) {
            (Desc::Str, _) | (Desc::F64, _) | (Desc::F32, _) => true,
            (Desc::Range { lo: Some(l), hi: Some(h), whole: true }, Repr::Int(t)) => {
                let (tl, th) = int_bounds(*t);
                l.to_integer().to_string() == tl.to_string() && h.to_integer().to_string() == th.to_string() && l.is_integer() && h.is_integer()
            }
            _ => false,
        };
        let scalar = scalar && !whole_type;
        if let Some((_, id, _)) = self
            .names
            .newtypes
            .iter()
            .find(|x| scalar && *x.0 == **desc)
        {
            return Ok(Some(id.clone()));
        }
        if let Some((_, id)) = self.names.newtype_sets.iter().find(|x| named == Some(x.0.as_str())) {
            return Ok(Some(id.clone()));
        }
        // the program's names of this set: the first written as itself, then the others
        let names: Vec<graph_compiler::book::lower::NamedSet> = self
            .named_sets
            .iter()
            .filter(|n| (scalar && *n.desc == **desc) || named == Some(n.name.as_str()) || named.is_some_and(|m| n.alias_of.as_deref() == Some(m)))
            .cloned()
            .collect();
        let own = names
            .iter()
            .find(|n| named == Some(n.name.as_str()))
            .or_else(|| names.iter().find(|n| n.alias_of.is_none()))
            .or(names.first())
            .cloned();
        // (a name of the program is the program's to give: its own set takes it)
        let program_name = own.as_ref().map(|n| upper(&n.name));
        let taken = |g: &Self, n: &str| {
            g.names.newtypes.iter().any(|x| x.1 == n)
                || (g.names.mod_taken.contains(n) && program_name.as_deref() != Some(n))
                || g.names.out_types.iter().any(|x| x.0 == n)
                || g.plain_types.iter().any(|t| t.name == n)
                || g.stores.values().any(|s| s.name == n)
        };
        let (mut name, set_name, site_span) = match &own {
            Some(n) => (upper(&n.name), n.name.to_string(), n.span),
            None => (upper(hint), hint.to_string(), span),
        };
        if own.is_none() && taken(self, &name) {
            name = format!("{owner}{name}");
        }
        while taken(self, &name) {
            name.push('_');
        }
        let id = format_ident!("{}", name, span = site_span);
        let copy = self.is_copy(&r);
        // the test, its parameter `p0`, as an associated `fn` of the type
        let outer = std::mem::take(&mut self.out.helpers);
        self.module_reset();
        let span0 = self.span;
        self.span = span;
        self.tpls.plain_tpls.insert(tpl);
        if !copy {
            self.tpls.ref_tpls.insert(tpl);
        }
        let made = self.template(tpl);
        self.span = span0;
        let inner = std::mem::replace(&mut self.out.helpers, outer);
        self.module_reset();
        made?;
        let mut fns: Vec<syn::ItemFn> = inner.iter().filter_map(|t| syn::parse2::<syn::ItemFn>(t.clone()).ok()).collect();
        if fns.is_empty() {
            return bug("a set's test with no `fn`");
        }
        let own = self.tpl_ident(tpl).to_string();
        let at = fns.iter().position(|f| f.sig.ident == own).unwrap_or(0);
        let mut test = fns.remove(at);
        let rest: Vec<TokenStream> = inner
            .iter()
            .filter(|t| syn::parse2::<syn::ItemFn>((*t).clone()).map_or(true, |f| f.sig.ident != test.sig.ident))
            .cloned()
            .collect();
        test.sig.ident = format_ident!("test");
        test.vis = syn::Visibility::Inherited;
        // the same Rust type and the same test: the same set, one type
        let key = format!("{} {} {}", self.ty(&r), quote!(#test), quote!(#(#rest)*));
        if let Some((_, other)) = self.names.newtype_tests.iter().find(|x| x.0 == key) {
            return Ok(Some(other.clone()));
        }
        self.names.newtype_tests.push((key, id.clone()));
        self.names.newtype_sets.push((set_name.clone(), id.clone()));
        self.names.newtypes.push((desc.clone(), id.clone(), copy));
        let test_const = test.sig.constness.is_some();
        let ty = self.ty(&r);
        let shown = match self.show_each(body, &["x".to_string()]) {
            Some((t, noun)) => Some(format!("`{t}` does not hold for every {noun}")),
            None => self.show_test(body, &["x".to_string()], 0).map(|t| format!("`{t}` does not hold")),
        }
        .unwrap_or_else(|| format!("not in `{set_name}`"));
        let site = self.cx.site(site_span);
        let (line, column) = self.site_at(site);
        let (l, c) = (Literal::u32_unsuffixed(line), Literal::u32_unsuffixed(column));
        let rt = rt();
        let mut ds = vec![quote!(Clone)];
        if copy {
            ds.push(quote!(Copy));
        }
        ds.extend([quote!(Debug), quote!(PartialEq)]);
        let no_float = self.no_float(&r, 0);
        if no_float {
            ds.extend([quote!(Eq), quote!(Hash)]);
        }
        if matches!(r, Repr::Int(_) | Repr::Bool | Repr::Str | Repr::F64 | Repr::F32) {
            if no_float {
                ds.extend([quote!(PartialOrd), quote!(Ord)]);
            } else {
                ds.push(quote!(PartialOrd));
            }
        }
        // `Default` when the default value of the Rust type is in the set
        let default_in = self
            .default_value(&r)
            .and_then(|v| self.eval_known(body, &[v], 0))
            .is_some_and(|v| v == self.cx.bool_val(true));
        if default_in {
            ds.push(quote!(Default));
        }
        let doc = format!(" `{set_name}`: a value of it is one of the set; `new` tests it.");
        let rdoc = format!(" A value is refused when it is not in `{set_name}`.");
        let edoc = format!(" [`Self::REFUSAL`] when `v` is not in `{set_name}`.");
        let nconst = if test_const && copy { quote!(const) } else { quote!() };
        // a test of one expression is written in `new`; a longer one is a `fn` of the type
        let one_expr = match test.block.stmts.as_slice() {
            [syn::Stmt::Expr(e, None)] if copy => Some(e.clone()),
            _ => None,
        };
        let (call, get) = if copy {
            (
                quote!(Self::test(v)),
                quote! {
                    /// The value.
                    pub const fn get(self) -> #ty {
                        self.0
                    }
                },
            )
        } else {
            (
                quote!(Self::test(&v)),
                quote! {
                    /// The value.
                    pub const fn get(&self) -> &#ty {
                        &self.0
                    }
                    /// The value, given back.
                    pub fn into_inner(self) -> #ty {
                        self.0
                    }
                },
            )
        };
        let aliases: Vec<TokenStream> = names
            .iter()
            .filter(|n| upper(&n.name) != name)
            .map(|n| {
                let a = format_ident!("{}", upper(&n.name), span = n.span);
                let adoc = format!(" `{}`: the same set as `{set_name}`.", n.name);
                quote!(#[doc = #adoc] pub type #a = #id;)
            })
            .collect();
        // (one on a value given by reference: on `v` where it is read through a method or a
        // field, `v.as_str()`, else on `&v`)
        let by_ref_expr = match test.block.stmts.as_slice() {
            [syn::Stmt::Expr(e, None)] if !copy => Some(quote!(#e)),
            _ => None,
        };
        let (call, test) = match (one_expr, by_ref_expr) {
            (Some(e), _) => (
                rename_ident(quote!(#e), "p0", Some(&format_ident!("v"))),
                quote!(),
            ),
            (None, Some(e)) => {
                let to = if only_dotted(&e, "p0") { quote!(v) } else { quote!((&v)) };
                (with_ident(e, "p0", &to), quote!())
            }
            (None, None) => (call, quote!(#test)),
        };

        // a test that is a `match` or an `if` is worked out before the `if` that reads it
        // (no block in a condition, as clippy's `blocks_in_conditions` asks)
        let mut test_e = syn::parse2::<syn::Expr>(call.clone()).ok();
        while let Some(syn::Expr::Paren(p)) = test_e {
            test_e = Some(*p.expr);
        }
        let (bind_ok, call) = match test_e {
            Some(e @ (syn::Expr::Match(_) | syn::Expr::If(_) | syn::Expr::Block(_))) => (quote!(let ok = #e;), quote!(ok)),
            _ => (quote!(), call),
        };
        let item = quote! {
            #[doc = #doc]
            #[derive(#(#ds),*)]
            pub struct #id(#ty);
            impl #id {
                #[doc = #rdoc]
                pub const REFUSAL: #rt::Refusal = #rt::Refusal::new(#set_name, "", #shown, #l, #c);
                /// # Errors
                ///
                #[doc = #edoc]
                pub #nconst fn new(v: #ty) -> ::core::result::Result<Self, #rt::Refusal> {
                    #bind_ok
                    if #call {
                        Ok(Self(v))
                    } else {
                        Err(Self::REFUSAL)
                    }
                }
                #get
                #test
            }
            #(#rest)*
            #(#aliases)*
        };
        let item = rename_ident(item, "p0", Some(&format_ident!("x")));
        self.names.out_types.push((name, item));
        Ok(Some(id))
    }

    fn set_item(&mut self, st: &graph_compiler::book::lower::SetItem) -> G<TokenStream> {
        let r = diag(self.cx.repr_of(&st.desc, st.span))?;
        let ty = self.ty(&r);
        let camel = graph_compiler::book::lower::upper_camel(&st.name);
        let alias = Ident::new(&camel, st.span);
        let name = &st.name;
        let doc = format!(" `{name}`: {}.", st.text);
        let Some(tpl) = st.test else {
            let all = " Every value of the type is in the set.";
            return Ok(quote! {
                #[doc = #doc]
                #[doc = #all]
                pub type #alias = #ty;
            });
        };
        // a set narrower than its Rust type is a type of its own (`newtype`), written here
        // unless a struct's input made it already
        let before = self.names.out_types.len();
        if self.newtype(&st.desc, tpl, &st.name, "", Some(&st.name), st.span)?.is_some() {
            if self.names.out_types.len() > before {
                return Ok(self.names.out_types.pop().unwrap().1);
            }
            return Ok(quote!());
        }
        let outer = std::mem::take(&mut self.out.helpers);
        self.module_reset();
        let span = self.span;
        self.span = st.span;
        self.tpls.plain_tpls.insert(tpl);
        if !self.is_copy(&r) {
            self.tpls.ref_tpls.insert(tpl);
        }
        let made = self.template(tpl);
        self.span = span;
        let inner = std::mem::replace(&mut self.out.helpers, outer);
        self.module_reset();
        made?;
        // the test's `fn`, public, its parameter `x` (a text borrowed as a `&str`)
        let mut f: syn::ItemFn = match inner.iter().find_map(|t| syn::parse2::<syn::ItemFn>(t.clone()).ok()) {
            Some(f) => f,
            None => return bug("a set's test with no `fn`"),
        };
        let body = f.block.to_token_stream().to_string();
        let x = if body.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == "x") {
            None
        } else {
            Some(format_ident!("x"))
        };
        let rename = |ts: TokenStream| -> TokenStream { rename_ident(ts, "p0", x.as_ref()) };
        f.vis = syn::parse_quote!(pub);
        let sig = &f.sig;
        let (constness, fname, output) = (&sig.constness, &sig.ident, &sig.output);
        let param = match &r {
            Repr::Str => quote!(p0: &str),
            _ if self.is_copy(&r) => quote!(p0: #ty),
            _ => quote!(p0: &#ty),
        };
        let block = &f.block;
        let fdoc = format!(" Whether a value of [`{camel}`] is in `{name}`.");
        let item = quote! {
            #[doc = #doc]
            pub type #alias = #ty;
            #[doc = #fdoc]
            #[must_use]
            pub #constness fn #fname(#param) #output #block
        };
        Ok(rename(item))
    }

    fn module_reset(&mut self) {
        self.tpls.tpl_done.clear();
        self.tpls.answered.clear();
        self.tpls.asking.clear();
        self.names.tpl_idents.borrow_mut().clear();
        self.maps.tables.clear();
        self.tpls.same_fns.clear();
        self.tpls.id_fns.clear();
        self.refuse.asserts.clear();
        self.maps.known_lists.clear();
        self.maps.known_makers.clear();
        self.names.named_consts.clear();
    }

    fn graph_pass(&mut self, ge: &GraphExport) -> G<Result<TokenStream, Prepass>> {
        let rt = rt();
        self.span = ge.span;
        self.out.clauses.clear();
        self.maps.gets.clear();
        self.out.guards_seen.clear();
        self.out.clause_lets.clear();
        self.refuse.refusals.clear();
        self.refuse.owner = ge.name.to_string();
        self.out.whole.clear();
        let name = Ident::new(&ge.rust_name, ge.span);
        let inputs_name = Ident::new(&format!("{}Inputs", ge.rust_name), ge.span);
        let settled_name = Ident::new(&format!("{}Settled", ge.rust_name), ge.span);
        let outputs_name = Ident::new(&format!("{}Outputs", ge.rust_name), ge.span);
        // outputs, each at its own representation
        let (roots, out_reprs) = self.output_roots(ge)?;
        let p = self.settle_plan(&roots)?;
        // the struct's fields: each input by its own name, each output's slot by the
        // output's, other slots by their term; nothing clashes
        let mut taken: BTreeSet<String> = BTreeSet::new();
        for n in ["memo", "ok", "g"] {
            taken.insert(n.to_string());
        }
        let mut fresh = |want: String| -> Ident {
            // (a keyword of Rust takes the generator's `_`, as a local does)
            let mut n = match is_keyword(&want) {
                true => format!("{want}_"),
                false => want,
            };
            while !taken.insert(n.clone()) {
                n.push('_');
            }
            format_ident!("{}", n)
        };
        self.port_fields = ge.ports.iter().map(|p| fresh(p.name.to_string())).collect();
        self.names.slot_names.clear();
        for (o, out) in ge.outputs.iter().enumerate() {
            if !self.names.slot_names.contains_key(&roots[o]) {
                let n = fresh(out.name.to_string());
                self.names.slot_names.insert(roots[o], n);
            }
        }
        // other values by the field the program reads them through (`db`, `class`)
        for t in &p.order {
            if !self.names.slot_names.contains_key(t) {
                let n = fresh(self.term_name(*t));
                self.names.slot_names.insert(*t, n);
            }
        }
        let dirty: Vec<Ident> = p
            .order
            .iter()
            .map(|t| fresh(format!("{}_dirty", self.names.slot_names[t])))
            .collect();
        // one flag for each value outputs are read from (outputs of one value share it)
        let mut changed_of: BTreeMap<TermId, Ident> = BTreeMap::new();
        let mut changed: Vec<Ident> = Vec::new();
        for (o, out) in ge.outputs.iter().enumerate() {
            let c = match changed_of.get(&roots[o]) {
                Some(c) => c.clone(),
                None => {
                    let c = fresh(format!("{}_changed", out.name));
                    changed_of.insert(roots[o], c.clone());
                    c
                }
            };
            changed.push(c);
        }
        let flags: Vec<Ident> = changed_of.values().cloned().collect();
        let stale_f = fresh("stale".to_string());
        // `new` works everything out and a slot always holds its value, unless settling can
        // stop (a template instance that demands itself): then `settle` works it out
        let has_tpl = self.uses_templates(&roots);
        let eager = !self.can_trap(&roots);
        self.slot_opt = p
            .order
            .iter()
            .filter(|t| !eager || !guard_is_true(&p.guards[t]))
            .copied()
            .collect();
        // Where no value walks a list, everything is a few operations: one `stale` flag for
        // the struct, and `settle` works every value out again and compares each output.
        // a Rust function named with `extern` is not `const`
        let calls_rust = {
            let mut seen = BTreeSet::new();
            let mut stack: Vec<TermId> = roots.clone();
            let mut found = false;
            while let Some(t) = stack.pop() {
                if !seen.insert(t) {
                    continue;
                }
                if matches!(self.cx.terms[t as usize], Term::Extern(..)) {
                    found = true;
                    break;
                }
                stack.extend(self.cx.terms[t as usize].children());
            }
            found
        };
        // (a Rust function is not worked out again with the others: it may cost anything)
        let grouped = eager && !self.has_loops(&roots) && !calls_rust;
        // values that read no input, directly or through others: worked out once, in `new`
        let mut fixed: BTreeSet<TermId> = BTreeSet::new();
        if eager {
            for t in &p.order {
                if p.reads_ports[t].is_empty()
                    && p.reads_slots[t].iter().all(|x| fixed.contains(x))
                    && !self.slot_opt.contains(t)
                {
                    fixed.insert(*t);
                }
            }
        }
        // A value read by one other value only (not an output, not fixed) is worked out
        // inside the value that reads it, its host: a local there (or, under a guard, written
        // where it is read), not a field of the struct.
        let root_set: BTreeSet<TermId> = roots.iter().copied().collect();
        let mut readers: BTreeMap<TermId, Vec<TermId>> = BTreeMap::new();
        for t in &p.order {
            for x in self.slot_reads(*t, &p) {
                readers.entry(x).or_default().push(*t);
            }
        }
        let mut host_of: BTreeMap<TermId, TermId> = BTreeMap::new();
        if eager {
            for t in p.order.iter().rev() {
                if root_set.contains(t) {
                    continue;
                }
                // a value known when the program is compiled and made in `const` code: written
                // where it is read, not kept
                if fixed.contains(t) {
                    if self.known_const(*t) {
                        host_of.insert(*t, *t);
                    }
                    continue;
                }
                if let Some([r]) = readers.get(t).map(|v| v.as_slice()) {
                    let h = *host_of.get(r).unwrap_or(r);
                    host_of.insert(*t, h);
                } else if self.is_cheap(*t, &p) || self.displayed_only(*t, &readers) {
                    // cheap, and read by several: worked out again in each that reads it
                    // (it costs less than a field and a flag); its host is any of them. (A
                    // text with some characters replaced, only written into others, is
                    // replaced as it is written: nothing is made.)
                    host_of.insert(*t, *t);
                }
            }
        }
        // what each value (not hosted) reads, as its own `fn` reads it: inputs and values
        let mut eff_reads: BTreeMap<TermId, (BTreeSet<usize>, BTreeSet<TermId>)> = BTreeMap::new();
        let cx = Ctx {
            plan: &p,
            tpl: None,
            leaves: &[],
            ports: &ge.ports,
            locals: false,
        };
        let index: BTreeMap<TermId, usize> =
            p.order.iter().enumerate().map(|(i, t)| (*t, i)).collect();

        let mut fields = Vec::new();
        let mut inits = Vec::new();
        let mut input_fields = Vec::new();
        let mut methods = Vec::new();
        let mut snapshot = Vec::new();
        let mut stale_checks = Vec::new();
        let mut new_checks = Vec::new();
        // an input a door test proves is not 0, and that only that test reads at the door: a
        // `NonZero…`, so that what divides by it needs no test of its own
        self.nonzero.clear();
        if eager {
            for (k, (tpl, reads, _)) in ge.checks.iter().enumerate() {
                let [i] = reads.as_slice() else { continue };
                let i = *i;
                let alone = ge
                    .checks
                    .iter()
                    .enumerate()
                    .all(|(k2, c)| k2 == k || !c.1.contains(&i))
                    && !ge.doors.iter().any(|d| d.0 == i);
                if !alone || !self.tests_nonzero(*tpl) {
                    continue;
                }
                let Ok(Repr::Int(it)) = self.cx.repr_of(&ge.ports[i].ty, ge.ports[i].span) else {
                    continue;
                };
                let n = it.name();
                let nz = format_ident!("NonZero{}{}", n[..1].to_uppercase(), &n[1..]);
                self.nonzero.insert(i, quote!(::core::num::#nz));
            }
        }
        // an input whose set is narrower than its Rust type is of the set's own type, whose
        // `new` tests it (`newtype`); one whose test holds for every value is not tested
        self.port_nt.clear();
        let mut no_door: BTreeSet<usize> = BTreeSet::new();
        for (i, tpl) in ge.doors.clone() {
            let port = &ge.ports[i];
            let body = self.cx.templates[tpl].body;
            if body.is_none_or(|b| self.cx.term_const_bool(b) == Some(true)) {
                no_door.insert(i);
                continue;
            }
            let named = self
                .set_of
                .iter()
                .find(|x| x.0 == ge.rust_name && !x.1 && x.2 == i)
                .map(|x| x.3.clone());
            if let Some(id) = self.newtype(&port.ty, tpl, &port.name, &ge.rust_name, named.as_deref(), port.span)? {
                self.port_nt.insert(i, id);
                no_door.insert(i);
            }
        }
        let any_door = !ge.checks.is_empty() || ge.doors.iter().any(|d| !no_door.contains(&d.0));
        // the struct's conditions: each a template over the inputs it reads, tested in `new`
        // on the inputs, and in the setter of each input it reads on the value being set
        let (door_checks, cond_fns, mut door_memo) = self.door_conditions(ge)?;
        new_checks.extend(door_checks);
        let call = door_call;

        // `new`: everything worked out from the inputs, as locals, when nothing needs `settle`
        let mut walked: BTreeMap<TermId, BTreeSet<usize>> = BTreeMap::new();
        let mut gets_of: BTreeMap<TermId, BTreeSet<(TermId, TermId)>> = BTreeMap::new();
        let mut into_written: BTreeSet<TermId> = BTreeSet::new();
        let capacity = fresh("capacity".to_string());
        // change flags every settle sets (not cleared first)
        let mut assigned: BTreeSet<String> = BTreeSet::new();
        let mut done_lookups: BTreeSet<String> = BTreeSet::new();
        // the lookups a group makes once: named after the key
        let mut lookup_names: BTreeMap<(TermId, TermId), Ident> = BTreeMap::new();
        for (m, k) in self.pre.shared.values().flatten() {
            if !lookup_names.contains_key(&(*m, *k)) {
                let kn = match self.cx.terms[*k as usize] {
                    Term::Port(i) => ge.ports[i].name.clone(),
                    _ => "key".to_string(),
                };
                lookup_names.insert((*m, *k), fresh(format!("found_{kn}")));
            }
        }
        let mut new_lets = Vec::new();
        let mut node_fns = Vec::new();
        let mut fn_parts: Vec<(Ident, Vec<TokenStream>, TokenStream, TokenStream)> = Vec::new();
        let mut new_calls: BTreeMap<TermId, TokenStream> = BTreeMap::new();
        let mut node_calls: BTreeMap<TermId, TokenStream> = BTreeMap::new();
        if eager {
            for (i, port) in ge.ports.iter().enumerate() {
                let (pf, user) = (&self.port_fields[i], Ident::new(&port.name, port.span));
                // (one kept as a `NonZero…` is bound by its door test)
                if !self.nonzero.contains_key(&i) {
                    new_lets.push(quote!(let #pf = inputs.#user;));
                }
            }
            if has_tpl {
                new_lets.push(
                    quote!(let mut memo = #rt::TemplateMemo::new(#rt::DEFAULT_MEMO_CAPACITY);),
                );
                inits.push(quote!(memo));
            }
            for (j, t) in p.order.iter().enumerate() {
                if host_of.contains_key(t) {
                    continue;
                }
                let slot = self.names.slot_names[t].clone();
                let tr = self.repr(*t)?;
                let ty = self.ty(&tr);
                // the value's own `fn`: what it reads as parameters (a `Copy` value by value,
                // any other by reference), the values it hosts, the guard (if any) and the
                // work, written once
                self.out.clauses.clear();
                self.maps.gets.clear();
                self.out.guards_seen.clear();
                self.locals.local_reads.borrow_mut().clear();
                self.locals.local_memo.set(false);
                self.locals.moved_ports = self.pre.moved.get(t).cloned().unwrap_or_default();
                self.locals.walked_ports.clear();
                let shared: Vec<((TermId, TermId), Ident)> = self
                    .pre
                    .shared
                    .get(t)
                    .into_iter()
                    .flatten()
                    .map(|mk| (*mk, lookup_names[mk].clone()))
                    .collect();
                for (mk, id) in &shared {
                    self.maps.gets.insert(*mk, id.clone());
                }
                // a text output a settle makes again starts as long as the old one
                let text_out = eager
                    && !grouped
                    && !calls_rust
                    && root_set.contains(t)
                    && !self.pre.into.contains(t)
                    && self.repr(*t).is_ok_and(|r| r == Repr::Str);
                self.texts.text_capacity = text_out.then(|| capacity.clone());
                // the values worked out inside this one: what it reads, through values that are
                // not fields, in order
                let mut need: BTreeSet<TermId> = BTreeSet::new();
                let mut stack: Vec<TermId> = p.reads_slots[t].iter().copied().collect();
                while let Some(x) = stack.pop() {
                    if host_of.contains_key(&x) && need.insert(x) {
                        stack.extend(p.reads_slots[&x].iter().copied());
                    }
                }
                let hosted: Vec<TermId> = p
                    .order
                    .iter()
                    .filter(|x| need.contains(x))
                    .copied()
                    .collect();
                self.locals.owned_locals = hosted.iter().copied().collect();
                // a local read once, outside any loop, is moved where it is read
                self.locals.moved_locals = hosted
                    .iter()
                    .copied()
                    .filter(|x| {
                        // its readers here (another value's `fn` works it out again for itself)
                        let here: Vec<TermId> = readers
                            .get(x)
                            .into_iter()
                            .flatten()
                            .copied()
                            .filter(|r| r == t || need.contains(r))
                            .collect();
                        matches!(here.as_slice(), [r] if self.reads_once(*r, *x, &p))
                    })
                    .collect();
                // a hosted value under a guard is written where it is read (under its guard)
                let mut hp = p.clone();
                for x in &hosted {
                    if !guard_is_true(&p.guards[x])
                        || self.joined_only(*x, &readers)
                        || self.displayed_only(*x, &readers)
                    {
                        hp.slots.remove(x);
                    }
                }
                let hcx = Ctx {
                    plan: &hp,
                    tpl: None,
                    leaves: &[],
                    ports: &ge.ports,
                    locals: true,
                };
                let mut lets = Vec::new();
                for x in &hosted {
                    if hp.slots.contains(x) && self.static_text_local(*x, *t, &need, &readers, &p) {
                        // one of some known texts, only written out or kept in a plain store:
                        // borrowed from fixed memory
                        let n = self.names.slot_names[x].clone();
                        let xe = self.static_text(*x, &hcx)?.unwrap();
                        lets.append(&mut self.out.clause_lets);
                        lets.push(quote!(let #n: &'static str = #xe;));
                        continue;
                    }
                    if hp.slots.contains(x) {
                        let (n, xr) = (self.names.slot_names[x].clone(), self.repr(*x)?);
                        let (xt, xe) = (self.ty(&xr), self.expr(*x, &hcx, true)?);
                        lets.append(&mut self.out.clause_lets);
                        lets.push(quote!(let #n: #xt = #xe;));
                    }
                }
                let e = self.expr(*t, &hcx, true)?;
                let g = self.guard_expr(&p.guards[t], &hcx)?;
                self.locals.owned_locals.clear();
                self.locals.moved_locals.clear();
                lets.append(&mut self.out.clause_lets);
                // a local nothing reads any more (a test a checked operation took over) is
                // not written, and what only it read is not a parameter
                gets_of.insert(*t, self.maps.gets.keys().copied().collect());
                let lets = prune_lets(lets, &[&e, &g]);
                let mut live = BTreeSet::new();
                for x in lets.iter().chain([&e, &g]) {
                    token_idents(x.clone(), &mut live);
                }
                // an input read once, by walking its pairs: one this `fn` could own
                for i in std::mem::take(&mut self.locals.walked_ports) {
                    let n = self.port_fields[i].to_string();
                    let uses = lets
                        .iter()
                        .chain([&e, &g])
                        .map(|x| ident_count(x.clone(), &n))
                        .sum::<usize>();
                    if uses == 1 {
                        walked.entry(*t).or_default().insert(i);
                    }
                }
                let moved = std::mem::take(&mut self.locals.moved_ports);
                let opt = self.slot_opt.contains(t);
                let mut params = Vec::new();
                let mut at_new = Vec::new();
                let mut at_settle = Vec::new();
                let mut reads: Vec<(Ident, Repr, bool, bool)> = Vec::new();
                let used: BTreeSet<_> = std::mem::take(&mut *self.locals.local_reads.borrow_mut())
                    .into_iter()
                    .filter(|u| {
                        let n = match u {
                            Ok(i) => self.port_fields[*i].to_string(),
                            Err(x) => self.names.slot_names[x].to_string(),
                        };
                        live.contains(&n)
                    })
                    .collect();
                let mut er = (BTreeSet::new(), BTreeSet::new());
                for u in &used {
                    match u {
                        Ok(i) => {
                            er.0.insert(*i);
                        }
                        Err(x) if !hosted.contains(x) && x != t => {
                            er.1.insert(*x);
                        }
                        Err(_) => {}
                    }
                }
                eff_reads.insert(*t, er);
                let used: Vec<_> = used
                    .into_iter()
                    .filter(|u| !matches!(u, Err(x) if hosted.contains(x) || x == t))
                    .collect();
                for u in used {
                    match u {
                        Ok(i) => {
                            let r = diag(self.cx.repr_of(&ge.ports[i].ty, ge.ports[i].span))?;
                            reads.push((self.port_fields[i].clone(), r, false, moved.contains(&i)));
                        }
                        Err(x) => {
                            let r = self.repr(x)?;
                            reads.push((
                                self.names.slot_names[&x].clone(),
                                r,
                                self.slot_opt.contains(&x),
                                false,
                            ));
                        }
                    }
                }
                for (n, r, o, owned) in reads {
                    let nz = ge
                        .ports
                        .iter()
                        .enumerate()
                        .find(|(i, _)| self.port_fields[*i] == n)
                        .and_then(|(i, _)| self.nonzero.get(&i).cloned());
                    let rt_ = nz.unwrap_or_else(|| self.ty(&r));
                    let ty_ = if o {
                        quote!(::core::option::Option<#rt_>)
                    } else {
                        rt_
                    };
                    if self.is_copy(&r) || owned {
                        params.push(quote!(#n: #ty_));
                        at_new.push(quote!(#n));
                        at_settle.push(quote!(self.#n));
                    } else {
                        params.push(quote!(#n: &#ty_));
                        at_new.push(quote!(&#n));
                        at_settle.push(quote!(&self.#n));
                    }
                }
                if let Some(c) = self.texts.text_capacity.take() {
                    if lets
                        .iter()
                        .chain([&e, &g])
                        .any(|x| ident_count(x.clone(), &c.to_string()) > 0)
                    {
                        params.push(quote!(#c: usize));
                        at_new.push(quote!(0));
                        at_settle.push(quote!(self.#slot.len()));
                    }
                }
                // a lookup the group made, given
                for ((m, _), id) in &shared {
                    if lets
                        .iter()
                        .chain([&e, &g])
                        .any(|x| ident_count(x.clone(), &id.to_string()) > 0)
                    {
                        let vt = match self.repr(*m)? {
                            Repr::HashMap(_, v) | Repr::Map(_, v) => self.ty(&v),
                            _ => return bug("a shared lookup in what is not a map"),
                        };
                        params.push(quote!(#id: ::core::option::Option<&#vt>));
                        at_new.push(quote!(#id));
                        at_settle.push(quote!(#id));
                        // (the value reads the map and the key, through the group)
                        if let Some(er) = eff_reads.get_mut(t) {
                            er.1.insert(*m);
                            if let Term::Port(ki) = self.cx.terms[ge_key(&shared, id) as usize] {
                                er.0.insert(ki);
                            }
                        }
                        if done_lookups.insert(id.to_string()) {
                            let (Term::Port(ki), Some(mn)) = (
                                &self.cx.terms[ge_key(&shared, id) as usize],
                                self.names.slot_names.get(m),
                            ) else {
                                return bug("a shared lookup");
                            };
                            let kn = &self.port_fields[*ki];
                            new_lets.push(quote!(let #id = #mn.get(&#kn);));
                        }
                    }
                }
                let (ret, body) = if opt {
                    (
                        quote!(::core::option::Option<#ty>),
                        quote!(#(#lets)* if #g { Some(#e) } else { None }),
                    )
                } else {
                    (quote!(#ty), quote!(#(#lets)* #e))
                };
                // a free `fn` of the module, named as the value (not as anything it reads)
                let f = {
                    // (nor what the methods that call it name their own: a setter's `v`)
                    let mut names: BTreeSet<String> =
                        ["v", "inputs", "memo"].map(String::from).into();
                    token_idents(quote!(#(#params)* #body), &mut names);
                    let mut n = slot.to_string();
                    while names.contains(&n) || names.contains(&format!("{n}_into")) {
                        n.push('_');
                    }
                    format_ident!("{}", n)
                };
                // a value made with templates: their memo, and their `Result` (which, with no
                // instance that demands itself, is never an error)
                let uses_memo = self.locals.local_memo.get();
                // a text written over its old one: an `_into` that clears it and writes
                let into = self.pre.into.contains(t)
                    && !opt
                    && !uses_memo
                    && lets.is_empty()
                    && format_args_of(&e).is_some();
                if into {
                    let args = format_args_of(&e).unwrap();
                    let fi = format_ident!("{}_into", f);
                    let lit = match &self.cx.terms[*t as usize] {
                        Term::Prim(Op::Format, a) => match &self.cx.terms[a[0] as usize] {
                            Term::Const(Value::Str(text)) => {
                                let (text, _) =
                                    self.refold_format(&text.clone(), &a[1..], &a.clone());
                                let (pieces, _) = format_split(&text);
                                pieces.concat().replace("{{", "{").replace("}}", "}").len()
                            }
                            _ => 0,
                        },
                        _ => 0,
                    };
                    let named: BTreeSet<String> = {
                        let mut n = BTreeSet::new();
                        token_idents(args.clone(), &mut n);
                        n
                    };
                    let lens: Vec<TokenStream> = params
                        .iter()
                        .filter_map(|p| {
                            let ts: Vec<proc_macro2::TokenTree> = p.clone().into_iter().collect();
                            let ty: TokenStream = ts.iter().skip(2).cloned().collect();
                            match ts.first() {
                                Some(proc_macro2::TokenTree::Ident(n))
                                    if named.contains(&n.to_string())
                                        && ty.to_string().replace(' ', "")
                                            == "&::std::string::String" =>
                                {
                                    Some(quote!(#n.len()))
                                }
                                _ => None,
                            }
                        })
                        .collect();
                    let lit = Literal::usize_unsuffixed(lit);
                    // the text written onto: `out`, unless the value reads something so named
                    let buf = {
                        let mut ids = BTreeSet::new();
                        token_idents(quote!(#(#params)* #args), &mut ids);
                        format_ident!("{}", if ids.contains("out") { "buf" } else { "out" })
                    };
                    node_fns.push(quote! {
                        fn #fi(#buf: &mut ::std::string::String, #(#params),*) {
                            #buf.clear();
                            #buf.reserve(#lit #(+ #lens)*);
                            let _ = ::core::write!(#buf, #args);
                        }
                    });
                    node_calls.insert(*t, quote!(#fi(&mut self.#slot, #(#at_settle),*);));
                    into_written.insert(*t);
                    new_lets.push(quote!(let mut #slot = ::std::string::String::new();));
                    new_lets.push(quote!(#fi(&mut #slot, #(#at_new),*);));
                    inits.push(quote!(#slot));
                    continue;
                }
                let (call_new, call_settle) = if uses_memo {
                    params.insert(0, quote!(memo: &mut #rt::TemplateMemo));
                    node_fns.push(quote! {
                        fn #f(#(#params),*) -> ::core::result::Result<#ret, #rt::Trap> {
                            Ok({ #body })
                        }
                    });
                    (
                        quote!(match #f(&mut memo, #(#at_new),*) { Ok(v) => v, Err(_) => unreachable!("nothing here can trap") }),
                        quote!(match #f(&mut self.memo, #(#at_settle),*) { Ok(v) => v, Err(_) => unreachable!("nothing here can trap") }),
                    )
                } else {
                    fn_parts.push((f.clone(), params.clone(), ret.clone(), body.clone()));
                    (quote!(#f(#(#at_new),*)), quote!(#f(#(#at_settle),*)))
                };
                node_calls.insert(*t, call_settle);
                new_calls.insert(*t, call_new.clone());
                let d = &dirty[j];
                new_lets.push(quote!(let #slot: #ret = #call_new;));
                // grouped: a value that is not an output is a local of `new` and `settle`
                if grouped && !root_set.contains(t) && !fixed.contains(t) {
                    continue;
                }
                // a flag of its own only where the struct calls Rust (else a group's flag)
                if !grouped && calls_rust {
                    if opt {
                        inits.push(quote!(#d: #slot.is_none()));
                    } else if !fixed.contains(t) {
                        inits.push(quote!(#d: false));
                    }
                }
                inits.push(quote!(#slot));
            }
            self.out.clauses.clear();
            self.maps.gets.clear();
            self.out.guards_seen.clear();
        } else {
            for (j, t) in p.order.iter().enumerate() {
                let (slot, d) = (&self.names.slot_names[t], &dirty[j]);
                inits.push(quote!(#slot: None));
                inits.push(quote!(#d: true));
            }
            inits.push(quote!(ok: false));
            if has_tpl {
                inits.push(quote!(memo: #rt::TemplateMemo::new(#rt::DEFAULT_MEMO_CAPACITY)));
            }
        }
        for c in &flags {
            inits.push(quote!(#c: false));
        }
        if grouped {
            inits.push(quote!(#stale_f: false));
        }
        // `const fn` throughout where every value is a number or a Bool and nothing calls
        // what `const` code may not (a store, a text, an allocation)
        let copy_ok = ge.ports.iter().all(|pt| {
            self.cx
                .repr_of(&pt.ty, pt.span)
                .is_ok_and(|r| self.is_copy(&r))
        }) && out_reprs.iter().all(|r| self.is_copy(r))
            && p.order
                .iter()
                .filter(|t| !host_of.contains_key(t))
                .all(|t| self.repr(*t).is_ok_and(|r| self.is_copy(&r)));
        // the door tests, written first: a struct whose tests are all `const fn` may be `const`
        for d in &ge.doors {
            self.door_template(d.1)?;
        }
        let tests_const = ge
            .checks
            .iter()
            .all(|c| self.tpls.const_tpls.contains(&c.0))
            && ge.doors.iter().all(|d| self.tpls.const_tpls.contains(&d.1));
        let const_ok = eager
            && !calls_rust
            && copy_ok
            && !has_tpl
            && tests_const
            && fn_parts.iter().all(|(_, _, _, b)| Self::const_body(b));
        let constness = if const_ok { quote!(const) } else { quote!() };
        // a value nothing reads any more (a copy of a list that what read it now walks in
        // its place) is not worked out
        let mut dead: BTreeSet<TermId> = BTreeSet::new();
        if eager {
            loop {
                let mut more = false;
                for t in p.order.iter().rev() {
                    if root_set.contains(t)
                        || host_of.contains_key(t)
                        || dead.contains(t)
                        || !eff_reads.contains_key(t)
                    {
                        continue;
                    }
                    let read = p.order.iter().any(|r| {
                        !dead.contains(r)
                            && match eff_reads.get(r) {
                                Some(er) => er.1.contains(t),
                                // (a hosted value's reads are its host's)
                                None => !host_of.contains_key(r) && p.reads_slots[r].contains(t),
                            }
                    });
                    if !read {
                        dead.insert(*t);
                        more = true;
                    }
                }
                if !more {
                    break;
                }
            }
        }
        let dead_names: BTreeSet<String> = dead
            .iter()
            .map(|t| self.names.slot_names[t].to_string())
            .collect();
        fn_parts.retain(|(f, ..)| !dead_names.contains(&f.to_string()));
        new_lets.retain(|l| {
            let mut it = l.clone().into_iter();
            !matches!((it.next(), it.next()),
                (Some(proc_macro2::TokenTree::Ident(k)), Some(proc_macro2::TokenTree::Ident(n)))
                    if k == "let" && dead_names.contains(&n.to_string()))
        });
        // a value's own `fn` of numbers and Bools is `const` on its own
        let prim = |ts: &TokenStream| {
            matches!(
                ts.to_string().as_str(),
                "f64"
                    | "f32"
                    | "bool"
                    | "i8"
                    | "i16"
                    | "i32"
                    | "i64"
                    | "i128"
                    | "u8"
                    | "u16"
                    | "u32"
                    | "u64"
            )
        };
        for (f, params, ret, body) in std::mem::take(&mut fn_parts) {
            let own_const = !calls_rust
                && prim(&ret)
                && params.iter().all(|p| {
                    let ts: Vec<proc_macro2::TokenTree> = p.clone().into_iter().collect();
                    ts.len() >= 3 && prim(&ts[2..].iter().cloned().collect())
                })
                && Self::const_body(&body);
            let constness = if own_const {
                quote!(const)
            } else {
                constness.clone()
            };
            node_fns.push(quote! {
                #constness fn #f(#(#params),*) -> #ret {
                    #body
                }
            });
        }

        // Values that read the same inputs change together: one flag for each such group
        // (an input's setter marks the groups that read it). A value reading another reads
        // all its inputs too, so a group is worked out after every group it reads.
        let mut tports: BTreeMap<TermId, BTreeSet<usize>> = BTreeMap::new();
        for t in &p.order {
            if let Some(er) = eff_reads.get(t) {
                let mut set = er.0.clone();
                for x in &er.1 {
                    if let Some(px) = tports.get(x) {
                        set.extend(px.iter().copied());
                    }
                }
                tports.insert(*t, set);
            }
        }
        // (a struct that calls Rust functions keeps a flag per value: a value worked out
        // equal stops the change there, and a Rust function may cost anything)
        let use_groups = eager && !grouped && !calls_rust;
        let mut group_sets: Vec<BTreeSet<usize>> = Vec::new();
        if use_groups {
            for t in &p.order {
                if fixed.contains(t) || host_of.contains_key(t) || dead.contains(t) {
                    continue;
                }
                let set = tports.get(t).cloned().unwrap_or_default();
                if !group_sets.contains(&set) {
                    group_sets.push(set);
                }
            }
            group_sets.sort_by_key(|g| g.len());
        }
        let group_of = |t: &TermId| -> Option<usize> {
            let set = tports.get(t).cloned().unwrap_or_default();
            group_sets.iter().position(|g| *g == set)
        };
        let mut group_flags: Vec<Ident> = Vec::new();
        for g in 0..group_sets.len() {
            let first = p
                .order
                .iter()
                .find(|t| {
                    !fixed.contains(t)
                        && !host_of.contains_key(t)
                        && !dead.contains(t)
                        && group_of(t) == Some(g)
                })
                .unwrap();
            // named after an output of the group, if it has one
            let named = p
                .order
                .iter()
                .find(|t| {
                    root_set.contains(t)
                        && !host_of.contains_key(t)
                        && !dead.contains(t)
                        && group_of(t) == Some(g)
                })
                .unwrap_or(first);
            let n = self.names.slot_names[named].to_string();
            group_flags.push(fresh(format!("{}_stale", n.trim_end_matches('_'))));
        }
        // An input read only through the values worked out from it alone is not kept: its
        // setter works them out, keeps those that something else reads, and marks what reads
        // them only when they changed (rule 1: keep a reduction of an input, not the input).
        // input -> (its group, the group's values, those kept)
        let mut reduced: BTreeMap<usize, (usize, Vec<TermId>, Vec<TermId>)> = BTreeMap::new();
        if use_groups {
            let reads_port = |t: &TermId, i: usize| match eff_reads.get(t) {
                Some(er) => er.0.contains(&i),
                None => !host_of.contains_key(t) && p.reads_ports[t].contains(&i),
            };
            for (i, port) in ge.ports.iter().enumerate() {
                // (a reduction is kept in the place of an input that owns memory: a number
                // kept as itself costs no more than what is worked out from it)
                let copy =
                    diag(self.cx.repr_of(&port.ty, port.span)).is_ok_and(|r| self.is_copy(&r));
                if copy || cond_fns.iter().any(|c| c.1.contains(&i))
                {
                    continue;
                }
                let Some(g) = group_sets
                    .iter()
                    .position(|s| s.len() == 1 && s.contains(&i))
                else {
                    continue;
                };
                let members: Vec<TermId> = p
                    .order
                    .iter()
                    .copied()
                    .filter(|t| {
                        !fixed.contains(t) && !host_of.contains_key(t) && group_of(t) == Some(g)
                    })
                    .collect();
                let outside_reads = p
                    .order
                    .iter()
                    .any(|t| !members.contains(t) && !host_of.contains_key(t) && reads_port(t, i));
                let reads_fixed = members.iter().any(|t| {
                    eff_reads
                        .get(t)
                        .is_some_and(|er| er.1.iter().any(|x| fixed.contains(x)))
                });
                if members.is_empty()
                    || outside_reads
                    || reads_fixed
                    || members
                        .iter()
                        .any(|t| root_set.contains(t) || self.slot_opt.contains(t))
                {
                    continue;
                }
                let kept: Vec<TermId> = members
                    .iter()
                    .copied()
                    .filter(|m| {
                        p.order.iter().any(|r| {
                            !members.contains(r)
                                && !host_of.contains_key(r)
                                && eff_reads.get(r).is_some_and(|er| er.1.contains(m))
                        })
                    })
                    .collect();
                reduced.insert(i, (g, members, kept));
            }
        }
        // worked out together (one `stale` flag): an input read by one value only, which
        // reads nothing else, is kept as that value (worked out by the setter)
        let mut reduced_one: BTreeMap<usize, (TermId, Ident)> = BTreeMap::new();
        if grouped {
            for (i, port) in ge.ports.iter().enumerate() {
                // (a condition on this input alone is tested on the value given; one that
                // also reads another input reads this one where it is kept)
                let copy =
                    diag(self.cx.repr_of(&port.ty, port.span)).is_ok_and(|r| self.is_copy(&r));
                if cond_fns.iter().any(|c| c.1.contains(&i) && c.1.len() > 1) {
                    continue;
                }
                let readers_of: Vec<TermId> = p
                    .order
                    .iter()
                    .copied()
                    .filter(|t| !host_of.contains_key(t) && !fixed.contains(t))
                    .filter(|t| match eff_reads.get(t) {
                        Some(er) => er.0.contains(&i),
                        None => p.reads_ports[t].contains(&i),
                    })
                    .collect();
                let [m] = readers_of.as_slice() else { continue };
                let only_i = eff_reads
                    .get(m)
                    .is_some_and(|er| er.0.len() == 1 && er.1.is_empty());
                // (a number is reduced only to an output: kept as itself it costs no more than
                // a value worked out from it)
                if !only_i || self.slot_opt.contains(m) || (copy && !root_set.contains(m)) {
                    continue;
                }
                let n = &self.names.slot_names[m];
                let field = if root_set.contains(m) {
                    // what the setter worked out; the output is what the last settle reported
                    fresh(format!("next_{}", n))
                } else {
                    n.clone()
                };
                reduced_one.insert(i, (*m, field));
            }
        }
        let reduced_groups_pre: BTreeSet<usize> = reduced.values().map(|r| r.0).collect();
        // an input not kept (reduced), read by one value only, by walking its pairs once:
        // that value's `fn` owns it and moves its members out
        if !self.pre.done {
            let mut pre = Prepass {
                done: true,
                ..Prepass::default()
            };
            for i in reduced.keys().chain(reduced_one.keys()) {
                let rs: Vec<TermId> = p
                    .order
                    .iter()
                    .copied()
                    .filter(|t| {
                        !host_of.contains_key(t)
                            && !dead.contains(t)
                            && eff_reads.get(t).is_some_and(|er| er.0.contains(i))
                    })
                    .collect();
                if let [m] = rs.as_slice() {
                    if walked.get(m).is_some_and(|w| w.contains(i)) {
                        pre.moved.entry(*m).or_default().insert(*i);
                    }
                }
            }
            // a lookup that two or more values of one group make, of a map kept in a field by
            // an input's key: once for the group
            for (g, _) in group_sets.iter().enumerate() {
                if reduced_groups_pre.contains(&g) {
                    continue;
                }
                let members: Vec<TermId> = p
                    .order
                    .iter()
                    .copied()
                    .filter(|t| {
                        !fixed.contains(t)
                            && !host_of.contains_key(t)
                            && !dead.contains(t)
                            && group_of(t) == Some(g)
                    })
                    .collect();
                let mut count: BTreeMap<(TermId, TermId), usize> = BTreeMap::new();
                for t in &members {
                    for mk in gets_of.get(t).into_iter().flatten() {
                        *count.entry(*mk).or_default() += 1;
                    }
                }
                for ((m, k), n) in count {
                    let field_map = p.slots.contains(&m)
                        && !host_of.contains_key(&m)
                        && group_of(&m) != Some(g)
                        && matches!(self.repr(m), Ok(Repr::HashMap(..) | Repr::Map(..)));
                    let key_ok = match self.cx.terms[k as usize].clone() {
                        Term::Port(i) => matches!(
                            (self.repr(m), self.cx.repr_of(&ge.ports[i].ty, ge.ports[i].span)),
                            (Ok(Repr::HashMap(kr, _) | Repr::Map(kr, _)), Ok(pr)) if *kr == pr
                        ),
                        _ => false,
                    };
                    if n < 2 || !field_map || !key_ok {
                        continue;
                    }
                    for t in &members {
                        if gets_of.get(t).is_some_and(|s| s.contains(&(m, k))) {
                            pre.shared.entry(*t).or_default().push((m, k));
                        }
                    }
                }
            }
            for t in &roots {
                let Some(g) = group_of(t) else { continue };
                let alone = p.order.iter().all(|x| {
                    x == t
                        || host_of.contains_key(x)
                        || dead.contains(x)
                        || fixed.contains(x)
                        || group_of(x) != Some(g)
                });
                let reads_parts = match (&self.cx.terms[*t as usize], eff_reads.get(t)) {
                    (Term::Prim(Op::Format, a), Some(er)) if er.0.is_empty() => {
                        let a = a.clone();
                        let Term::Const(Value::Str(text)) = &self.cx.terms[a[0] as usize] else {
                            continue;
                        };
                        let (_, holes) = self.refold_format(text, &a[1..], &a);
                        holes.iter().copied().collect::<BTreeSet<_>>() == er.1
                    }
                    _ => false,
                };
                if alone
                    && reads_parts
                    && !reduced_groups_pre.contains(&g)
                    && !self.slot_opt.contains(t)
                    && self.repr(*t).is_ok_and(|r| r == Repr::Str)
                    && self.keeps_parts_apart(*t)
                {
                    pre.into.insert(*t);
                }
            }
            if !pre.moved.is_empty() || !pre.shared.is_empty() || !pre.into.is_empty() {
                return Ok(Err(pre));
            }
        }
        // every input reduced to an output, nothing kept: the struct is stale exactly when
        // what a setter worked out differs from what the last settle reported (no flag)
        let no_stale = !reduced_one.is_empty()
            && (0..ge.ports.len()).all(|i| reduced_one.contains_key(&i))
            && reduced_one
                .values()
                .all(|(m, f)| *f != self.names.slot_names[m]);
        let mut stale_test = quote!(self.#stale_f);
        if no_stale {
            let mut ds = Vec::new();
            for (m, f) in reduced_one.values() {
                let n = self.names.slot_names[m].clone();
                let mr = self.repr(*m)?;
                ds.push(self.differs_tokens(&mr, quote!(self.#f), quote!(self.#n))?);
            }
            stale_test = quote!(#(#ds)||*);
        }
        let mut dropped: BTreeSet<String> = dead_names.clone();
        let mut group_locals: BTreeSet<String> = BTreeSet::new();
        if no_stale {
            dropped.insert(stale_f.to_string());
        }
        // (an input reduced at its setter is kept as given too: `to_inputs` gives it back)
        for (_, (g, members, kept)) in &reduced {
            dropped.insert(group_flags[*g].to_string());
            for m in members.iter().filter(|m| !kept.contains(m)) {
                dropped.insert(self.names.slot_names[m].to_string());
            }
        }
        let reduced_groups: BTreeSet<usize> = reduced.values().map(|r| r.0).collect();
        // the inputs each group's values read themselves (not through another group's)
        let mut direct_ports: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); group_sets.len()];
        for t in &p.order {
            if host_of.contains_key(t) || dead.contains(t) {
                continue;
            }
            if let (Some(g), Some(er)) = (group_of(t), eff_reads.get(t)) {
                direct_ports[g].extend(er.0.iter().copied());
            }
        }
        // the groups that read a value, other than its own
        let reader_groups = |t: &TermId| -> BTreeSet<usize> {
            p.order
                .iter()
                .filter(|r| {
                    !host_of.contains_key(r)
                        && !dead.contains(r)
                        && eff_reads.get(r).is_some_and(|er| er.1.contains(t))
                })
                .filter_map(|r| group_of(r))
                .filter(|h| Some(*h) != group_of(t))
                .collect()
        };
        for (g, flag) in group_flags.iter().enumerate() {
            if reduced_groups.contains(&g) {
                continue;
            }
            let unset: Vec<TokenStream> = p
                .order
                .iter()
                .filter(|t| {
                    self.slot_opt.contains(t) && !host_of.contains_key(t) && group_of(t) == Some(g)
                })
                .map(|t| {
                    let n = &self.names.slot_names[t];
                    quote!(#n.is_none())
                })
                .collect();
            // first in the literal: it reads slots the literal then moves
            inits.insert(
                0,
                if unset.is_empty() {
                    quote!(#flag: false)
                } else {
                    quote!(#flag: #(#unset)||*)
                },
            );
        }

        let mut put_parts: Vec<PutParts> = Vec::new();
        // a kept field given anew by `update`: what it does, by port
        for (i, port) in ge.ports.iter().enumerate() {
            let pf = self.port_fields[i].clone();
            let user = Ident::new(&port.name, port.span);
            let marks: Vec<TokenStream> = p
                .order
                .iter()
                .enumerate()
                .filter(|(_, t)| match eff_reads.get(t) {
                    Some(er) => er.0.contains(&i),
                    None => !host_of.contains_key(t) && p.reads_ports[t].contains(&i),
                })
                .map(|(j, _)| {
                    let d = &dirty[j];
                    quote!(self.#d = true;)
                })
                .collect();
            let marks: Vec<TokenStream> = if grouped && !marks.is_empty() {
                vec![quote!(self.#stale_f = true;)]
            } else if use_groups {
                // the groups that read the input themselves; those that read it through
                // another group's values are marked by that group, if they changed
                group_sets
                    .iter()
                    .zip(&group_flags)
                    .enumerate()
                    .filter(|(gi, (g, _))| {
                        g.contains(&i)
                            && !reduced_groups.contains(gi)
                            && direct_ports[*gi].contains(&i)
                    })
                    .map(|(_, (_, f))| quote!(self.#f = true;))
                    .collect()
            } else {
                marks
            };
            let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
            let pt = self.ty(&pr);
            // what Rust gives: the set's own type, when it has one
            let given_ty = match self.port_nt.get(&i) {
                Some(id) => quote!(#id),
                None => pt.clone(),
            };
            let nz = self.nonzero.get(&i).cloned();
            // a setter marks what reads the input, when the value is a new one
            let set_differs = match nz {
                Some(_) => self.differs_tokens(&pr, quote!(self.#pf.get()), quote!(v.get()))?,
                None => self.differs_tokens(&pr, quote!(self.#pf), quote!(v))?,
            };
            input_fields.push(quote!(pub #user: #given_ty));
            let kept_ty = nz.clone().unwrap_or_else(|| pt.clone());
            fields.push(quote!(#pf: #kept_ty));
            if eager {
                inits.push(quote!(#pf));
            } else {
                inits.push(quote!(#pf: inputs.#user.clone()));
            }
            // the door: a value Rust gives is tested against the input's set, in `new` and in
            // its setter; a kept field's first value too (book section 12), since what `next`
            // gives it after that is in its set only if the first value was
            let mut door_set = None;
            if let Some(tpl) = ge.doors.iter().find(|d| d.0 == i && !no_door.contains(&i)).map(|d| d.1) {
                let site = self.cx.site(port.span);
                let site = self.refusal(tpl, &[port.name.to_string()], None, Some(&port.name), site);
                let (f, plain) = self.door_template(tpl)?;
                door_memo |= !plain;
                // the test reads the value as its plain fields
                let seen = diag(
                    self.cx
                        .repr_of(&self.cx.templates[tpl].params[0].clone(), port.span),
                )?;
                let (at_new, at_set) = if self.is_copy(&pr) {
                    (
                        self.coerce(quote!(inputs.#user), &pr, &seen)?,
                        self.coerce(quote!(v), &pr, &seen)?,
                    )
                } else if pr == seen && self.tpls.ref_tpls.contains(&tpl) {
                    (quote!(&inputs.#user), quote!(&v))
                } else {
                    (
                        self.coerce(quote!(inputs.#user.clone()), &pr, &seen)?,
                        self.coerce(quote!(v.clone()), &pr, &seen)?,
                    )
                };
                let (tn, ts) = (call(&f, plain, vec![at_new]), call(&f, plain, vec![at_set]));
                new_checks.push(quote! {
                    if !#tn {
                        return Err(Self::#site);
                    }
                });
                door_set = Some(quote! {
                    if !#ts {
                        return Err(Self::#site);
                    }
                });
            }
            {
                    let setter = Ident::new(&format!("set_{}", port.name), port.span);
                    // the conditions that read this input, on the value being set
                    let mut cond_tests = Vec::new();
                    for (f, reads, site, plain, by_ref) in cond_fns.iter().filter(|c| c.1.contains(&i)) {
                        let args: Vec<TokenStream> = reads
                            .iter()
                            .map(|j| {
                                let copy = self
                                    .cx
                                    .repr_of(&ge.ports[*j].ty, ge.ports[*j].span)
                                    .is_ok_and(|r| self.is_copy(&r));
                                let o = &self.port_fields[*j];
                                match (*j == i, copy, *by_ref) {
                                    (true, true, _) => quote!(v),
                                    (true, false, true) => quote!(&v),
                                    (true, false, false) => quote!(v.clone()),
                                    (false, true, _) => quote!(self.#o),
                                    (false, false, true) => quote!(&self.#o),
                                    (false, false, false) => quote!(self.#o.clone()),
                                }
                            })
                            .collect();
                        if let Some(nz) = &nz {
                            cond_tests.push(quote! {
                                let Some(v) = #nz::new(v) else {
                                    return Err(Self::#site);
                                };
                            });
                            continue;
                        }
                        let test = call(f, *plain, args);
                        cond_tests.push(quote! {
                            if !#test {
                                return Err(Self::#site);
                            }
                        });
                    }
                    let mut tests: Vec<TokenStream> = door_set.iter().cloned().collect();
                    tests.extend(cond_tests);
                    // a refusal names the first statement, in the program's order, that fails
                    let sites = self.refusal_sites();
                    tests.sort_by_key(|t| refusal_key(t, &sites));
                    let errs = self.errors_doc(&tests, Some(&port.name));
                    let memo_decl = if door_memo {
                        quote!(let mut __door_memo = #rt::TemplateMemo::new(1);)
                    } else {
                        quote!()
                    };
                    // a `Copy` input is given as itself (and its setter may be `const`); one
                    // of a set's own type as that type, read as the value it holds
                    let (arg, conv) = if let Some(id) = self.port_nt.get(&i) {
                        (quote!(v: #id), quote!(let v = v.0;))
                    } else if self.is_copy(&pr) {
                        (quote!(v: #pt), quote!())
                    } else {
                        (
                            quote!(v: impl ::core::convert::Into<#pt>),
                            quote!(let v = v.into();),
                        )
                    };
                    if let Some((m, field)) = reduced_one.get(&i) {
                        let (n, call) = (self.names.slot_names[m].clone(), new_calls[m].clone());
                        let mr = self.repr(*m)?;
                        let differs = self.differs_tokens(&mr, quote!(self.#field), quote!(#n))?;
                        let ok = if tests.is_empty() {
                            quote!()
                        } else {
                            quote!(Ok(()))
                        };
                        let ret = if tests.is_empty() {
                            quote!()
                        } else {
                            quote!(-> ::core::result::Result<(), #rt::Refusal>)
                        };
                        let update = if no_stale {
                            quote!(self.#field = #call;)
                        } else {
                            quote! {
                                let #n = #call;
                                if #differs {
                                    self.#field = #n;
                                    #(#marks)*
                                }
                            }
                        };
                        let _ = (ok, ret);
                        let take = quote!(let #pf = v;);
                        let raw = raw_store(&pf, self.is_copy(&pr));
                        put_parts.push(PutParts {
                            port: i,
                            setter: setter.clone(),
                            doc: quote!(#[doc = " Set this input: what the struct reads of it is worked out now."]),
                            errs: errs.clone(),
                            arg: arg.clone(),
                            conv: conv.clone(),
                            memo: memo_decl.clone(),
                            tests: tests.clone(),
                            kept_ty: pt.clone(),
                            body: quote!(#raw #take #update),
                        });
                    } else if let Some((_, members, kept)) = reduced.get(&i) {
                        // what is worked out from it alone, here; what reads that, marked if
                        // it changed
                        let mut work = vec![quote!(let #pf = v;)];
                        let conv = conv.clone();
                        for m in members {
                            let (n, call) =
                                (self.names.slot_names[m].clone(), new_calls[m].clone());
                            work.push(quote!(let #n = #call;));
                        }
                        // each kept value compared; a group is marked if one it reads
                        // (directly or through other values) changed
                        let mut keep = Vec::new();
                        let mut cs = Vec::new();
                        for (k, m) in kept.iter().enumerate() {
                            let n = self.names.slot_names[m].clone();
                            let mr = self.repr(*m)?;
                            let d = self.differs_tokens(&mr, quote!(self.#n), quote!(#n))?;
                            let c = format_ident!("__changed{}", k);
                            work.push(quote!(let #c = #d;));
                            keep.push(quote!(self.#n = #n;));
                            cs.push(c);
                        }
                        // what a group reads of the kept values itself (a group that reads
                        // them through another group's values is marked by that group): a map
                        // it only looks keys up in reaches it only if one of those keys now
                        // finds another value (rule 4); anything else, if it changed
                        let mut marks: Vec<TokenStream> = Vec::new();
                        for (g, f) in group_flags.iter().enumerate() {
                            if reduced_groups.contains(&g) || !group_sets[g].contains(&i) {
                                continue;
                            }
                            let gm: Vec<TermId> = p
                                .order
                                .iter()
                                .copied()
                                .filter(|t| !host_of.contains_key(t) && group_of(t) == Some(g))
                                .collect();
                            let mut parts: Vec<TokenStream> = Vec::new();
                            let mut asked: BTreeSet<String> = BTreeSet::new();
                            for t in &gm {
                                let Some(er) = eff_reads.get(t) else { continue };
                                for x in er.1.iter() {
                                    let Some(k) = kept.iter().position(|m| m == x) else {
                                        continue;
                                    };
                                    let part = match self.key_test(&gm, *x, i, &p, &host_of, &cx)? {
                                        Some(test) => test,
                                        None => {
                                            let c = &cs[k];
                                            quote!(#c)
                                        }
                                    };
                                    if asked.insert(part.to_string()) {
                                        parts.push(part);
                                    }
                                }
                            }
                            if parts.is_empty() {
                                continue;
                            }
                            // asked before the new values are kept, and only if the group
                            // is not already to be worked out again
                            let c = format_ident!("__reaches{}", g);
                            work.push(quote!(let #c = self.#f || #(#parts)||*;));
                            marks.push(quote!(self.#f = #c;));
                        }
                        let tail: Vec<TokenStream> = keep.iter().chain(&marks).cloned().collect();
                        let work = prune_lets(work, &tail.iter().collect::<Vec<_>>());
                        let ok = if tests.is_empty() {
                            quote!()
                        } else {
                            quote!(Ok(()))
                        };
                        let ret = if tests.is_empty() {
                            quote!()
                        } else {
                            quote!(-> ::core::result::Result<(), #rt::Refusal>)
                        };
                        let _ = (ok, ret);
                        let raw = raw_store(&pf, self.is_copy(&pr));
                        put_parts.push(PutParts {
                            port: i,
                            setter: setter.clone(),
                            doc: quote! {
                                /// Set this input: what is worked out from it alone is worked out
                                /// now; what reads that, by `settle`, if it changed.
                            },
                            errs: errs.clone(),
                            arg: arg.clone(),
                            conv,
                            memo: memo_decl.clone(),
                            tests: tests.clone(),
                            kept_ty: pt.clone(),
                            body: quote!(#raw #(#work)* #(#keep)* #(#marks)*),
                        });
                    } else {
                        put_parts.push(PutParts {
                            port: i,
                            setter: setter.clone(),
                            doc: if tests.is_empty() {
                                quote!(#[doc = " Set this input; what reads it is worked out again by `settle`."])
                            } else {
                                quote! {
                                    /// Set this input, if the struct's conditions hold with it;
                                    /// what reads it is worked out again by `settle`.
                                }
                            },
                            errs: errs.clone(),
                            arg: arg.clone(),
                            conv: conv.clone(),
                            memo: memo_decl.clone(),
                            tests: tests.clone(),
                            kept_ty: nz.clone().unwrap_or_else(|| pt.clone()),
                            body: quote! {
                                if #set_differs {
                                    self.#pf = v;
                                    #(#marks)*
                                }
                            },
                        });
                    }
                }
        }

        // the setters: one `fn` each, or, where it tests something, the setter and the
        // `put_…` it and `update` call once the tests pass
        let mut put_names: BTreeMap<usize, Ident> = BTreeMap::new();
        for pp in &put_parts {
            let PutParts { setter, doc, errs, arg, conv, memo, tests, kept_ty, body, .. } = pp;
            if tests.is_empty() {
                methods.push(quote! {
                    #doc
                    pub #constness fn #setter(&mut self, #arg) {
                        #conv
                        #body
                    }
                });
                continue;
            }
            let put = format_ident!("put_{}", ge.ports[pp.port].name);
            let pdoc = format!(" `{}`, tested: given to what reads it.", ge.ports[pp.port].name);
            methods.push(quote! {
                #doc
                #errs
                pub #constness fn #setter(&mut self, #arg) -> ::core::result::Result<(), #rt::Refusal> {
                    #conv
                    #memo
                    #(#tests)*
                    self.#put(v);
                    Ok(())
                }
                #[doc = #pdoc]
                #constness fn #put(&mut self, v: #kept_ty) {
                    #body
                }
            });
            put_names.insert(pp.port, put);
        }

        // nodes: each worked out when something it reads has changed
        let mut node_code = Vec::new();
        let mut group_body = Vec::new();
        let mut group_values: Vec<TermId> = Vec::new();
        let mut group_code: Vec<Vec<TokenStream>> = vec![Vec::new(); group_sets.len()];
        for (j, t) in p.order.iter().enumerate() {
            // a hosted value is worked out inside its host
            if host_of.contains_key(t) || dead.contains(t) {
                continue;
            }
            let slot = self.names.slot_names[t].clone();
            let tr = self.repr(*t)?;
            let ty = self.ty(&tr);
            let opt = self.slot_opt.contains(t);
            fields.push(if opt {
                quote!(#slot: ::core::option::Option<#ty>)
            } else {
                quote!(#slot: #ty)
            });
            if fixed.contains(t) {
                continue;
            }
            if grouped {
                // worked out again with the others, as locals, then each output compared
                if !root_set.contains(t) {
                    fields.pop();
                }
                group_values.push(*t);
                continue;
            }
            if use_groups {
                // worked out with its group: stored, and an output compared
                let g = group_of(t).unwrap();
                let call = node_calls[t].clone();
                // a value only its own group reads: a local of the group's work, not a field
                if !root_set.contains(t) && !opt && reader_groups(t).is_empty() {
                    fields.pop();
                    dropped.insert(slot.to_string());
                    group_locals.insert(slot.to_string());
                    group_code[g].push(quote!(let #slot = #call;));
                    continue;
                }
                let flag = roots
                    .iter()
                    .position(|r| r == t)
                    .map(|o| changed[o].clone());
                // the groups that read it are marked when it changed
                let rmarks: Vec<TokenStream> = reader_groups(t)
                    .into_iter()
                    .map(|h| {
                        let f = &group_flags[h];
                        quote!(self.#f = true;)
                    })
                    .collect();
                let code = match (opt, flag) {
                    // a text that changed with its parts: written over, and changed
                    (false, Some(c)) if into_written.contains(t) => quote! {
                        #call
                        self.#c = true;
                        #(#rmarks)*
                    },
                    (false, Some(c)) => {
                        let differs = self.differs_tokens(&tr, quote!(self.#slot), quote!(__v))?;
                        let then = if rmarks.is_empty() {
                            quote!()
                        } else {
                            quote!(if self.#c { #(#rmarks)* })
                        };
                        quote! {
                            let __v: #ty = #call;
                            self.#c = #differs;
                            self.#slot = __v;
                            #then
                        }
                    }
                    (false, None) if !rmarks.is_empty() => {
                        let differs = self.differs_tokens(&tr, quote!(self.#slot), quote!(__v))?;
                        quote! {
                            let __v: #ty = #call;
                            if #differs {
                                self.#slot = __v;
                                #(#rmarks)*
                            }
                        }
                    }
                    (false, None) => quote!(self.#slot = #call;),
                    (true, Some(c)) => quote! {
                        if let Some(__v) = #call {
                            self.#c = self.#slot.as_ref() != Some(&__v);
                            self.#slot = Some(__v);
                            if self.#c { #(#rmarks)* }
                        }
                    },
                    (true, None) => quote! {
                        if let Some(__v) = #call {
                            if self.#slot.as_ref() != Some(&__v) {
                                #(#rmarks)*
                            }
                            self.#slot = Some(__v);
                        }
                    },
                };
                group_code[g].push(code);
                continue;
            }
            let d = &dirty[j];
            fields.push(quote!(#d: bool));
            stale_checks.push(quote!(self.#d));
            let (e, g) = match node_calls.get(t) {
                // the value's own `fn`, which tests its guard itself
                Some(call) => (call.clone(), quote!(true)),
                None => {
                    let e = self.expr(*t, &cx, true)?;
                    let g = self.guard_expr(&p.guards[t], &cx)?;
                    node_code.append(&mut self.out.clause_lets);
                    (e, g)
                }
            };
            let marks: Vec<_> = p
                .order
                .iter()
                .filter(|r| match eff_reads.get(r) {
                    Some(er) => er.1.contains(t),
                    None => !host_of.contains_key(r) && p.reads_slots[r].contains(t),
                })
                .map(|r| {
                    let k = &dirty[index[r]];
                    quote!(self.#k = true;)
                })
                .collect();
            let outs: Vec<_> = roots
                .iter()
                .enumerate()
                .filter(|(_, r)| *r == t)
                .take(1)
                .map(|(o, _)| {
                    let c = &changed[o];
                    quote!(self.#c = true;)
                })
                .collect();
            let cond = if g.to_string() == "true" {
                quote!(self.#d)
            } else {
                quote!(self.#d && #g)
            };
            let (differs, store) = if opt {
                let same = self.same_tokens(&tr, quote!((*old)), quote!(__v))?;
                (
                    quote!(!self.#slot.as_ref().is_some_and(|old| #same)),
                    quote!(self.#slot = Some(__v);),
                )
            } else {
                let differs = self.differs_tokens(&tr, quote!(self.#slot), quote!(__v))?;
                (differs, quote!(self.#slot = __v;))
            };
            if node_calls.contains_key(t) && opt {
                // worked out only where its guard holds; until then it stays to do
                node_code.push(quote! {
                    if self.#d {
                        if let Some(__v) = #e {
                            if #differs {
                                #store
                                #(#marks)*
                                #(#outs)*
                            }
                            self.#d = false;
                        }
                    }
                });
                continue;
            }
            node_code.push(quote! {
                if #cond {
                    let __v: #ty = #e;
                    if #differs {
                        #store
                        #(#marks)*
                        #(#outs)*
                    }
                    self.#d = false;
                }
            });
        }
        // the lookups a group makes once, first in its work
        for (g, code) in group_code.iter_mut().enumerate() {
            let mut lets: Vec<TokenStream> = Vec::new();
            let mut seen = BTreeSet::new();
            for (t, mks) in &self.pre.shared {
                if group_of(t) != Some(g) {
                    continue;
                }
                for mk in mks {
                    if !seen.insert(*mk) {
                        continue;
                    }
                    let id = &lookup_names[mk];
                    let mn = &self.names.slot_names[&mk.0];
                    let Term::Port(ki) = self.cx.terms[mk.1 as usize] else {
                        return bug("a shared lookup");
                    };
                    let kn = &self.port_fields[ki];
                    lets.push(quote!(let #id = self.#mn.get(&self.#kn);));
                }
            }
            if !lets.is_empty() {
                code.splice(0..0, lets);
            }
        }
        // a group's locals are read as locals there
        if !group_locals.is_empty() {
            for code in group_code.iter_mut() {
                for c in code.iter_mut() {
                    *c = self_fields_as_locals(c.clone(), &group_locals);
                }
            }
        }
        // a group no setter marks, marked only by groups worked out before it: its flag is a
        // local of `settle` (it is never set between settles)
        let setters_name = |f: &Ident| {
            let n = f.to_string();
            methods.iter().any(|m| ident_count(m.clone(), &n) > 0)
        };
        let mut local_flags: Vec<Ident> = Vec::new();
        for (h, (code, flag)) in group_code.iter().zip(&group_flags).enumerate() {
            if dropped.contains(&flag.to_string()) {
                continue;
            }
            let n = flag.to_string();
            let later = group_code
                .iter()
                .zip(&group_flags)
                .skip(h + 1)
                .any(|(c, _)| c.iter().any(|x| ident_count(x.clone(), &n) > 0));
            let init_false = inits
                .iter()
                .any(|i| i.to_string() == quote!(#flag: false).to_string());
            if !setters_name(flag)
                && !later
                && init_false
                && !code.iter().any(|x| ident_count(x.clone(), &n) > 0)
            {
                local_flags.push(flag.clone());
                dropped.insert(n);
                node_code.push(quote! {
                    if #flag {
                        #(#code)*
                    }
                });
                continue;
            }
            fields.push(quote!(#flag: bool));
            stale_checks.push(quote!(self.#flag));
            node_code.push(quote! {
                if self.#flag {
                    #(#code)*
                    self.#flag = false;
                }
            });
        }
        if !local_flags.is_empty() {
            let names: BTreeSet<String> = local_flags.iter().map(|f| f.to_string()).collect();
            for c in node_code.iter_mut().chain(snapshot.iter_mut()) {
                *c = self_fields_as_locals(c.clone(), &names);
            }
            snapshot.splice(
                0..0,
                local_flags.iter().map(|f| quote!(let mut #f = false;)),
            );
        }
        if grouped {
            // an input's reduction, kept in its place
            for (m, field) in reduced_one.values() {
                let n = self.names.slot_names[m].clone();
                let mr = self.repr(*m)?;
                let ty = self.ty(&mr);
                fields.push(quote!(#field: #ty));
                if *field == n {
                    inits.push(quote!(#n));
                } else if self.is_copy(&mr) {
                    inits.insert(0, quote!(#field: #n));
                } else {
                    inits.insert(0, quote!(#field: #n.clone()));
                }
            }
            // the inputs, and the values worked out once, read where they are kept
            for (i, port) in ge.ports.iter().enumerate() {
                if reduced_one.contains_key(&i) {
                    continue;
                }
                let pf = &self.port_fields[i];
                let copy =
                    diag(self.cx.repr_of(&port.ty, port.span)).is_ok_and(|r| self.is_copy(&r));
                let read = p.order.iter().any(|t| match eff_reads.get(t) {
                    Some(er) => er.0.contains(&i),
                    None => !host_of.contains_key(t) && p.reads_ports[t].contains(&i),
                });
                if !read {
                    continue;
                }
                group_body.push(if copy {
                    quote!(let #pf = self.#pf;)
                } else {
                    quote!(let #pf = &self.#pf;)
                });
            }
            for t in &p.order {
                if fixed.contains(t) && !host_of.contains_key(t) {
                    let n = self.names.slot_names[t].clone();
                    let copy = self.repr(*t).is_ok_and(|r| self.is_copy(&r));
                    group_body.push(if copy {
                        quote!(let #n = self.#n;)
                    } else {
                        quote!(let #n = &self.#n;)
                    });
                }
            }
            for t in &group_values {
                let (n, call) = (self.names.slot_names[t].clone(), &new_calls[t]);
                if let Some((_, field)) = reduced_one.values().find(|r| r.0 == *t) {
                    // kept by the setter
                    let copy = self.repr(*t).is_ok_and(|r| self.is_copy(&r));
                    group_body.push(if copy {
                        quote!(let #n = self.#field;)
                    } else {
                        quote!(let #n = self.#field.clone();)
                    });
                    continue;
                }
                group_body.push(quote!(let #n = #call;));
            }
            // then each output kept, and compared with what it was
            for t in &group_values {
                if !root_set.contains(t) {
                    continue;
                }
                let n = self.names.slot_names[t].clone();
                let tr = self.repr(*t)?;
                match roots
                    .iter()
                    .position(|r| r == t)
                    .map(|o| changed[o].clone())
                {
                    Some(c) if !self.slot_opt.contains(t) => {
                        let differs = self.differs_tokens(&tr, quote!(self.#n), quote!(#n))?;
                        group_body.push(quote! {
                            self.#c = #differs;
                            self.#n = #n;
                        });
                    }
                    Some(c) => group_body.push(quote! {
                        self.#c = self.#n != #n;
                        self.#n = #n;
                    }),
                    None => group_body.push(quote!(self.#n = #n;)),
                }
            }
            fields.push(quote!(#stale_f: bool));
            stale_checks.push(stale_test.clone());
            let clear = if no_stale {
                quote!()
            } else {
                quote!(self.#stale_f = false;)
            };
            // every output a number the setters worked out: each compared once and taken
            let plain: Option<Vec<TokenStream>> = if no_stale {
                group_values
                    .iter()
                    .map(|t| {
                        let (_, field) = reduced_one.values().find(|r| r.0 == *t)?;
                        let o = roots.iter().position(|r| r == t)?;
                        let tr = self.repr(*t).ok()?;
                        if !self.is_copy(&tr) || self.slot_opt.contains(t) {
                            return None;
                        }
                        let (n, c) = (self.names.slot_names[t].clone(), changed[o].clone());
                        let d = self
                            .differs_tokens(&tr, quote!(self.#field), quote!(self.#n))
                            .ok()?;
                        assigned.insert(c.to_string());
                        Some(quote! {
                            self.#c = #d;
                            self.#n = self.#field;
                        })
                    })
                    .collect()
            } else {
                None
            };
            match plain {
                Some(code) => node_code.extend(code),
                None => {
                    assigned.clear();
                    node_code.push(quote! {
                        if #stale_test {
                            #(#group_body)*
                            #clear
                        }
                    });
                }
            }
        }
        for c in &flags {
            fields.push(quote!(#c: bool));
        }
        if !eager {
            fields.push(quote!(ok: bool));
        }
        if has_tpl {
            fields.push(quote!(memo: #rt::TemplateMemo));
        }

        // outputs
        let (getters, borrows_struct, out_fields, out_inits, out_types) =
            self.output_getters(ge, &roots, &out_reprs, &changed);
        self.out.types = out_types;
        // with the outputs known when compiling, each in its place among the outputs: a
        // getter that gives the constant (not a field of `…Outputs`: a constant is read from
        // the struct's type, and nothing of it is copied into each value)
        let (getters, out_fields, out_inits, known_consts) = {
            let known = self.out.known.clone();
            // the listed fields in the order the struct writes them, then the known ones
            let mut gs: Vec<TokenStream> = getters.into_iter().map(|x| x.1).collect();
            let (mut fs, mut is, mut cs) = (Vec::new(), Vec::new(), Vec::new());
            for k in &known {
                let osp = self.src.output(ge.span, &k.name);
                let (f, c, ty, value) = (Ident::new(&k.name, osp), &k.cname, &k.ty, &k.value);
                let doc = format!(" `{}`, known when compiling.", k.name);
                cs.push(quote! {
                    #[doc = #doc]
                    pub const #c: #ty = #value;
                });
                // (a path through a field written in capitals, `dims.A`)
                let allow = if k.name.chars().any(|c| c.is_uppercase()) {
                    quote!(#[allow(non_snake_case)])
                } else {
                    quote!()
                };
                gs.push(quote! {
                    #allow
                    pub const fn #f(self) -> #ty {
                        #name::#c
                    }
                });
            }
            fs.extend(out_fields.into_iter().map(|x| x.1));
            is.extend(out_inits.into_iter().map(|x| x.1));
            (gs, fs, is, cs)
        };

        // methods are found at the struct that makes them
        let m = |n: &str| Ident::new(n, ge.span);
        let (m_new, m_settle, m_settled, m_is_stale, m_to_outputs) = (
            m("new"),
            m("settle"),
            m("settled"),
            m("is_stale"),
            m("to_outputs"),
        );
        // what is not kept: the fields named first in a field or an init
        let lead = |ts: &TokenStream| -> Option<String> {
            match ts.clone().into_iter().next() {
                Some(proc_macro2::TokenTree::Ident(i)) => Some(i.to_string()),
                _ => None,
            }
        };
        fields.retain(|f| !lead(f).is_some_and(|n| dropped.contains(&n)));
        inits.retain(|f| !lead(f).is_some_and(|n| dropped.contains(&n)));
        let mut new_checks_sorted = new_checks.clone();
        let sites = self.refusal_sites();
        new_checks_sorted.sort_by_key(|t| refusal_key(t, &sites));
        let refusal_items: Vec<TokenStream> =
            self.refuse.refusals.iter().map(|r| r.1.clone()).collect();
        // a number worked out from numbers, read once, by the literal: worked out there
        let prim_ports: BTreeSet<String> = ge
            .ports
            .iter()
            .zip(&self.port_fields)
            .filter(|(p, _)| {
                matches!(
                    self.cx.repr_of(&p.ty, p.span),
                    Ok(Repr::Bool | Repr::F64 | Repr::F32 | Repr::Int(_))
                )
            })
            .map(|(_, f)| f.to_string())
            .collect();
        // an input of a set's own type is read as the value it holds
        let nt_names: BTreeSet<String> =
            self.port_nt.keys().map(|i| ge.ports[*i].name.clone()).collect();
        let new_checks_sorted: Vec<TokenStream> =
            new_checks_sorted.into_iter().map(|t| unwrap_given(t, &nt_names)).collect();
        let mut new_lets: Vec<TokenStream> =
            new_lets.into_iter().map(|t| unwrap_given(t, &nt_names)).collect();
        let mut inits: Vec<TokenStream> = inits.into_iter().map(|t| unwrap_given(t, &nt_names)).collect();
        // an input reduced at its setter, not `Copy`, is kept as given too: a copy taken
        // before the reduction moves it
        if eager {
            for i in reduced_one.keys().chain(reduced.keys()) {
                let port = &ge.ports[*i];
                let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
                if self.is_copy(&pr) {
                    continue;
                }
                let (pf, user) = (self.port_fields[*i].clone(), Ident::new(&port.name, port.span));
                let given = format_ident!("given_{}", pf);
                let read = unwrap_given(quote!(inputs.#user), &nt_names);
                new_lets.insert(0, quote!(let #given = #read.clone();));
                for x in inits.iter_mut() {
                    if lead(x).as_deref() == Some(&pf.to_string()) {
                        *x = quote!(#pf: #given);
                    }
                }
            }
        }
        // `to_inputs`: the inputs the next settle works from, as Rust gives them
        let mut give_back = Vec::new();
        let mut all_copy_inputs = true;
        for (i, port) in ge.ports.iter().enumerate() {
            let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
            let copy = self.is_copy(&pr);
            all_copy_inputs &= copy;
            let (pf, user) = (self.port_fields[i].clone(), Ident::new(&port.name, port.span));
            let mut read = if self.nonzero.contains_key(&i) { quote!(self.#pf.get()) } else { quote!(self.#pf) };
            if !copy {
                read = quote!(#read.clone());
            }
            if let Some(id) = self.port_nt.get(&i) {
                read = quote!(#id(#read));
            }
            give_back.push(quote!(#user: #read));
        }
        let to_inputs_const = if all_copy_inputs { quote!(const) } else { quote!() };
        // `update`: the struct's conditions tested on the inputs `f` leaves, as `new` tests
        // them; then each input given to what its setter does (a kept field: what the next
        // settle reads)
        let mut update_calls = Vec::new();
        for (i, port) in ge.ports.iter().enumerate() {
            let (pf, user) = (self.port_fields[i].clone(), Ident::new(&port.name, port.span));
            let inner = if self.port_nt.contains_key(&i) {
                quote!(inputs.#user.0)
            } else {
                quote!(inputs.#user)
            };
            if let Some(put) = put_names.get(&i) {
                let arg = if self.nonzero.contains_key(&i) { quote!(#pf) } else { inner };
                update_calls.push((i, quote!(self.#put(#arg);)));
            } else if let Some(pp) = put_parts.iter().find(|p| p.port == i) {
                let setter = &pp.setter;
                update_calls.push((i, quote!(self.#setter(inputs.#user);)));
            }
        }
        let (update_ret, update_ok, update_errors) = if any_door {
            (
                quote!(-> ::core::result::Result<(), #rt::Refusal>),
                quote!(Ok(())),
                {
                    let d = self.errors_doc(&new_checks_sorted, None);
                    quote!(#[doc = ""] #d)
                },
            )
        } else {
            (quote!(), quote!(), quote!())
        };
        let update_door_store = if any_door && door_memo {
            quote!(let mut __door_memo = #rt::TemplateMemo::new(1);)
        } else {
            quote!()
        };
        // where every test reads one input, its setter tests them all: it goes first, and
        // refused, nothing has changed; the others follow (no test written twice)
        let tested: BTreeSet<usize> = ge
            .checks
            .iter()
            .flat_map(|c| c.1.iter().copied())
            .chain(ge.doors.iter().filter(|d| !no_door.contains(&d.0)).map(|d| d.0))
            .collect();
        let one_tested = match tested.iter().collect::<Vec<_>>().as_slice() {
            [i] if put_names.contains_key(i) && !door_memo => Some(**i),
            _ => None,
        };
        let (checks_in_update, update_calls) = match one_tested {
            Some(i) => {
                let port = &ge.ports[i];
                let user = Ident::new(&port.name, port.span);
                let setter = &put_parts.iter().find(|p| p.port == i).unwrap().setter;
                let mut calls = vec![quote!(self.#setter(inputs.#user)?;)];
                calls.extend(update_calls.into_iter().filter(|c| c.0 != i).map(|c| c.1));
                (Vec::new(), calls)
            }
            None => (new_checks_sorted.clone(), update_calls.into_iter().map(|c| c.1).collect()),
        };
        let update_fns = quote! {
            /// The inputs the next `settle` works from, as Rust gives them.
            pub #to_inputs_const fn to_inputs(&self) -> #inputs_name {
                #inputs_name { #(#give_back,)* }
            }
            /// Changes several inputs at once: `f` is given the inputs as they are; the
            /// struct's conditions are tested on all of them as `f` leaves them, and then each
            /// is given to what its setter does (only what changed is worked out again).
            /// Refused, nothing changes.
            #update_errors
            pub fn update(&mut self, f: impl FnOnce(&mut #inputs_name)) #update_ret {
                let mut inputs = self.to_inputs();
                f(&mut inputs);
                #update_door_store
                #(#checks_in_update)*
                #(#update_calls)*
                #update_ok
            }
        };
        let (new_lets, inits) = inline_scalar_lets(new_lets, inits, &prim_ports);
        let new_lets = merge_input_lets(new_lets, &inputs_name, input_fields.len());
        // the literal lists the fields as the struct declares them
        // the listed structs kept whole: their steps' fields become fields of them
        let wholes = self.out.whole.clone();
        let (fields, inits) = if wholes.is_empty() {
            (fields, inits)
        } else {
            let leaf = |n: &str| wholes.iter().any(|w| w.leaves.iter().any(|l| l.0 == n));
            let mut leaf_inits: BTreeMap<String, TokenStream> = BTreeMap::new();
            let mut rest_inits = Vec::new();
            for x in inits {
                match lead(&x) {
                    Some(n) if leaf(&n) => {
                        let v: Vec<proc_macro2::TokenTree> = x.clone().into_iter().collect();
                        let e: TokenStream = if v.len() > 2 { v[2..].iter().cloned().collect() } else { x.clone() };
                        leaf_inits.insert(n, e);
                    }
                    _ => rest_inits.push(x),
                }
            }
            let mut new_fields = Vec::new();
            for f in fields {
                match lead(&f) {
                    Some(n) if leaf(&n) => {
                        let w = wholes.iter().find(|w| w.leaves.iter().any(|l| l.0 == n)).unwrap();
                        if w.leaves[0].0 == n {
                            let (field, ty) = (&w.field, whole_ty(&w.literal));
                            new_fields.push(quote!(#field: #ty));
                            let lit = whole_literal(w.literal.clone(), &leaf_inits);
                            rest_inits.push(quote!(#field: #lit));
                        }
                    }
                    _ => new_fields.push(f),
                }
            }
            (new_fields, rest_inits)
        };
        let inits = literal_order(&fields, inits);
        let (new_ret, new_ok) = if any_door {
            (
                quote!(::core::result::Result<Self, #rt::Refusal>),
                quote!(Ok(Self { #(#inits,)* })),
            )
        } else {
            (quote!(Self), quote!(Self { #(#inits,)* }))
        };
        let door_store = if any_door && door_memo {
            quote!(let mut __door_memo = #rt::TemplateMemo::new(1);)
        } else {
            quote!()
        };
        if !eager {
            stale_checks.insert(0, quote!(!self.ok));
        }
        let stale_any = if stale_checks.is_empty() {
            quote!(false)
        } else {
            quote!(#(#stale_checks)||*)
        };
        // reading fields and comparing them is `const`
        let stale_const = if const_ok || reads_fields_only(&stale_any, true) {
            quote!(const)
        } else {
            quote!()
        };
        let resets: Vec<_> = flags
            .iter()
            .filter(|c| !assigned.contains(&c.to_string()))
            .map(|c| quote!(self.#c = false;))
            .collect();
        let (memo_reset, ok_false, ok_true) = (
            if has_tpl {
                quote!(self.memo.reset_progress();)
            } else {
                quote!()
            },
            if eager {
                quote!()
            } else {
                quote!(self.ok = false;)
            },
            if eager {
                quote!()
            } else {
                quote!(self.ok = true;)
            },
        );
        let work = quote! {
            #ok_false
            #(#resets)*
            #memo_reset
            #(#snapshot)*
            #(#node_code)*
            #ok_true
        };
        let fallible = self.can_trap(&roots);
        let (settle_ret, settle_fns, trap_ty, try_settle) = if !eager {
            // template instances return `Result`: a trap, or (when none can trap) never
            let body = if fallible {
                quote!(self.__settle()?; Ok(#settled_name { g: self }))
            } else {
                quote!(if self.__settle().is_err() { unreachable!("nothing here can trap") } #settled_name { g: self })
            };
            let ret = if fallible {
                quote!(::core::result::Result<#settled_name<'_>, #rt::Trap>)
            } else {
                quote!(#settled_name<'_>)
            };
            (
                ret.clone(),
                quote! {
                    /// Bring every output up to date with the current inputs.
                    pub fn #m_settle(&mut self) -> #ret {
                        #body
                    }
                    fn __settle(&mut self) -> ::core::result::Result<(), #rt::Trap> {
                        #work
                        Ok(())
                    }
                },
                if fallible {
                    quote!(#rt::Trap)
                } else {
                    quote!(::core::convert::Infallible)
                },
                if fallible {
                    quote!(self.#m_settle())
                } else {
                    quote!(Ok(self.#m_settle()))
                },
            )
        } else {
            let ret = quote!(#settled_name<'_>);
            (
                ret.clone(),
                quote! {
                    /// Bring every output up to date with the current inputs.
                    pub #constness fn #m_settle(&mut self) -> #ret {
                        #work
                        #settled_name { g: self }
                    }
                },
                quote!(::core::convert::Infallible),
                quote!(Ok(self.#m_settle())),
            )
        };
        let _ = settle_ret;
        // a struct that cannot trap always has a last settle: the view itself
        let (settled_ret, settled_body, _settled_mode) = if eager {
            (
                quote!(#settled_name<'_>),
                quote!(#settled_name { g: self }),
                format_ident!("view"),
            )
        } else {
            (
                quote!(::core::option::Option<#settled_name<'_>>),
                quote!(if self.ok { Some(#settled_name { g: self }) } else { None }),
                format_ident!("option"),
            )
        };
        let memo_methods = if has_tpl {
            quote! {
                /// Set how many template instances are remembered.
                pub fn with_memo_capacity(mut self, entries: usize) -> Self {
                    self.memo = #rt::TemplateMemo::new(entries);
                    self
                }
                /// How many template instances have been worked out; for tests and tuning.
                pub fn template_evaluations(&self) -> u64 {
                    self.memo.evaluations
                }
            }
        } else {
            quote!()
        };
        let new_mode = if any_door {
            format_ident!("result")
        } else {
            format_ident!("ok")
        };
        let settle_mode = if try_settle.to_string().starts_with("Ok") {
            format_ident!("ok")
        } else {
            format_ident!("result")
        };
        let (input_err, _try_new) = if any_door {
            (quote!(#rt::Refusal), quote!(#name::#m_new(inputs)))
        } else {
            (
                quote!(::core::convert::Infallible),
                quote!(Ok(#name::#m_new(inputs))),
            )
        };
        // a `Result` is must-use already
        let new_must = if any_door {
            quote!()
        } else {
            quote!(#[must_use])
        };
        let settled_doc = if eager {
            " The outputs of the last settle."
        } else {
            " The last successful settle, if the struct has not trapped since."
        };
        let new_errors = self.errors_doc(&new_checks_sorted, None);
        // the view's lifetime is named only where a getter returns a borrow of the struct
        let view_impl = if borrows_struct {
            quote!(impl<'a> #settled_name<'a>)
        } else {
            quote!(impl #settled_name<'_>)
        };
        let main_impl = quote! {
            #(#node_fns)*
            impl #name {
                #(#known_consts)*
                #(#refusal_items)*
                #new_errors
                #new_must
                pub #constness fn #m_new(inputs: #inputs_name) -> #new_ret {
                    #door_store
                    #(#new_checks_sorted)*
                    #(#new_lets)*
                    #new_ok
                }
                #memo_methods
                #update_fns
                #(#methods)*
                /// Would `settle` do any work?
                pub #stale_const fn #m_is_stale(&self) -> bool {
                    #stale_any
                }
                #settle_fns
                #[doc = #settled_doc]
                pub const fn #m_settled(&self) -> #settled_ret {
                    #settled_body
                }
            }
            #view_impl {
                #(#getters)*
                /// The outputs by value.
                #[must_use]
                pub #constness fn #m_to_outputs(self) -> #outputs_name {
                    #outputs_name { #(#out_inits,)* }
                }
            }
            #rt::impl_graph!(#name, #inputs_name, #outputs_name, #input_err, #new_mode, settle #trap_ty, #settle_mode);
        };
        self.out.helpers.push(read_whole(main_impl, &wholes));
        // the inputs: `Default` when each has one (`X::new(Default::default())`)
        // (not when `new` may refuse some inputs: the default ones may be among them);
        // `Clone, Debug, PartialEq` when every input's type has them, `Eq, Hash` with no float
        let (inputs_derive, outputs_derive, main_derive) =
            self.type_derives(ge, &out_reprs, has_tpl)?;
        let allow = naming_allow;
        let (a_main, a_in, a_set, a_out) = (
            allow(&name, &fields),
            allow(&inputs_name, &input_fields),
            allow(&settled_name, &[]),
            allow(&outputs_name, &out_fields),
        );
        Ok(Ok(quote! {
            #main_derive
            #a_main
            pub struct #name {
                #(#fields,)*
            }
            #inputs_derive
            #a_in
            pub struct #inputs_name {
                #(#input_fields,)*
            }
            #[derive(Clone, Copy)]
            #a_set
            pub struct #settled_name<'a> {
                g: &'a #name,
            }
            #outputs_derive
            #a_out
            pub struct #outputs_name {
                #(#out_fields,)*
            }
        }))
    }

    /// The outputs of a struct Rust runs, each at its own representation (a root of the plan
    /// each), and an output that is on each side of a choice an operation on what another
    /// output is on that side, rewritten to read that output.
    fn output_roots(&mut self, ge: &GraphExport) -> G<(Vec<TermId>, Vec<Repr>)> {
        let mut roots = Vec::new();
        let mut out_reprs = Vec::new();
        for o in &ge.outputs {
            let or = diag(self.cx.repr_of(&o.desc, ge.span)).map_err(|mut d| {
                d.message = format!("the output `{}`: {}", o.name, d.message);
                d
            })?;
            let tr = self.repr(o.term)?;
            let root = if tr == or && !is_trivial(self.cx, o.term) {
                o.term
            } else {
                self.cx.term(Term::Cast(o.term), o.desc.clone())
            };
            // a trivial root still needs a slot of its own to compare
            roots.push(root);
            out_reprs.push(or);
        }
        // an output that is, on each side of a choice, an operation on what another output is
        // on that side reads that output (`big: next.total > 5` reads `next.total`, not the
        // sum it is made of again)
        for o in 0..roots.len() {
            let Term::Select(c, x, kx) = self.cx.terms[roots[o] as usize].clone() else {
                continue;
            };
            let Term::Prim(op, args) = self.cx.terms[x as usize].clone() else {
                continue;
            };
            if !matches!(op, Op::Lt | Op::Le | Op::Eq | Op::Add | Op::Sub | Op::Mul) {
                continue;
            }
            for v in roots.clone() {
                let Term::Select(c2, y, ky) = self.cx.terms[v as usize].clone() else {
                    continue;
                };
                let at: Vec<usize> = (0..args.len()).filter(|j| args[*j] == y).collect();
                let [j] = at.as_slice() else { continue };
                if c2 != c || v == roots[o] || self.repr(v)? != self.repr(y)? {
                    continue;
                }
                // the operation on the other side's constant is this side's constant
                let num = |t: TermId| match &self.cx.terms[t as usize] {
                    Term::Const(Value::Num(n)) => Some(Rat::clone(n)),
                    _ => None,
                };
                let vals: Option<Vec<Rat>> = (0..args.len())
                    .map(|i| if i == *j { num(ky) } else { num(args[i]) })
                    .collect();
                let Some(vals) = vals else { continue };
                let same = match (op, vals.as_slice()) {
                    (Op::Lt, [a, b]) => self.cx.term_const_bool(kx) == Some(a < b),
                    (Op::Le, [a, b]) => self.cx.term_const_bool(kx) == Some(a <= b),
                    (Op::Eq, [a, b]) => self.cx.term_const_bool(kx) == Some(a == b),
                    (Op::Add, [a, b]) => num(kx) == Some(graph_compiler::value::Rat::clone(&std::rc::Rc::new(a + b))),
                    (Op::Sub, [a, b]) => num(kx) == Some(graph_compiler::value::Rat::clone(&std::rc::Rc::new(a - b))),
                    (Op::Mul, [a, b]) => num(kx) == Some(graph_compiler::value::Rat::clone(&std::rc::Rc::new(a * b))),
                    _ => false,
                };
                if !same {
                    continue;
                }
                let mut na = args.clone();
                na[*j] = v;
                let d = self.cx.term_desc[x as usize].clone();
                let nt = self.cx.term(Term::Prim(op, na), d);
                if self.repr(nt)? == out_reprs[o] {
                    roots[o] = nt;
                    break;
                }
            }
        }
        Ok((roots, out_reprs))
    }

    /// The plan of a struct Rust runs (`graph::plan`) for these roots, with a `format` that
    /// writes outputs written by `format` worked out after them.
    fn settle_plan(&mut self, roots: &[TermId]) -> G<Plan> {
        self.texts.out_formats = roots
            .iter()
            .copied()
            .filter(|r| matches!(self.cx.terms[*r as usize], Term::Prim(Op::Format, _)))
            .collect();
        let mut p = plan(self.cx, roots, &BTreeSet::new());
        if p.cyclic {
            return bug(
                "a value needed only under a condition that itself depends on that value lazily",
            );
        }
        // a `format` that writes outputs written by `format` reads them: worked out after them
        let mut changed_reads = false;
        for t in p.order.clone() {
            let r: BTreeSet<TermId> = self.slot_reads(t, &p).into_iter().collect();
            if r != p.reads_slots[&t] {
                p.reads_slots.insert(t, r);
                changed_reads = true;
            }
        }
        if changed_reads {
            let mut done: BTreeSet<TermId> = BTreeSet::new();
            let mut order = Vec::new();
            let mut left = p.order.clone();
            while !left.is_empty() {
                let before = left.len();
                left.retain(|t| {
                    let ready = p.reads_slots[t]
                        .iter()
                        .all(|x| done.contains(x) || !p.slots.contains(x) || x == t);
                    if ready {
                        done.insert(*t);
                        order.push(*t);
                    }
                    !ready
                });
                if left.len() == before {
                    order.extend(left.drain(..));
                }
            }
            p.order = order;
        }
        Ok(p)
    }

    /// The struct's conditions: each a template over the inputs it reads, tested in `new` on
    /// the inputs (the tests, in order), and in the setter of each input it reads on the
    /// value being set (each template's `fn`, the inputs it reads, its refusal and whether it
    /// needs no memo); and whether any needs the door's memo.
    #[allow(clippy::type_complexity)]
    fn door_conditions(
        &mut self,
        ge: &GraphExport,
    ) -> G<(
        Vec<TokenStream>,
        Vec<(Ident, Vec<usize>, Ident, bool, bool)>,
        bool,
    )> {
        let mut new_checks = Vec::new();
        let call = door_call;
        let mut cond_fns = Vec::new();
        let mut door_memo = false;
        for (k, (tpl, reads, cspan)) in ge.checks.iter().enumerate() {
            let site = self.cx.site(*cspan);
            let field = ge.check_fields.get(k).cloned().flatten();
            let names: Vec<String> = reads.iter().map(|j| ge.ports[*j].name.clone()).collect();
            let site = self.refusal(*tpl, &names, field.as_deref(), None, site);
            // a plain test reads an input that is not `Copy` (a list, a text) where it is,
            // borrowed, when the test is given it as it is
            let as_given = self.cx.templates[*tpl].params.len() == reads.len()
                && reads.iter().zip(self.cx.templates[*tpl].params.clone()).all(|(j, d)| {
                    let (a, b) = (
                        self.cx.repr_of(&ge.ports[*j].ty, ge.ports[*j].span),
                        self.cx.repr_of(&d, ge.ports[*j].span),
                    );
                    matches!((a, b), (Ok(a), Ok(b)) if a == b)
                });
            let (f, plain) = self.door_template_reading(*tpl, as_given)?;
            if !self.tpls.tpl_given.contains_key(tpl) {
                self.in_place_fns.insert(f.to_string());
            }
            door_memo |= !plain;
            let by_ref = self.tpls.ref_tpls.contains(tpl);
            let copies: Vec<bool> = reads
                .iter()
                .map(|j| {
                    self.cx
                        .repr_of(&ge.ports[*j].ty, ge.ports[*j].span)
                        .is_ok_and(|r| self.is_copy(&r))
                })
                .collect();
            let at_new: Vec<TokenStream> = reads
                .iter()
                .zip(&copies)
                .map(|(j, copy)| {
                    let u = Ident::new(&ge.ports[*j].name, ge.ports[*j].span);
                    if *copy {
                        quote!(inputs.#u)
                    } else if by_ref {
                        quote!(&inputs.#u)
                    } else {
                        quote!(inputs.#u.clone())
                    }
                })
                .collect();
            if let (Some(nz), [i]) = (self.nonzero.get(&reads[0]).cloned(), reads.as_slice()) {
                let (pf, u) = (
                    &self.port_fields[*i],
                    Ident::new(&ge.ports[*i].name, ge.ports[*i].span),
                );
                new_checks.push(quote! {
                    let Some(#pf) = #nz::new(inputs.#u) else {
                        return Err(Self::#site);
                    };
                });
                cond_fns.push((f, reads.clone(), site, plain, by_ref));
                continue;
            }
            let test = call(&f, plain, at_new);
            new_checks.push(quote! {
                if !#test {
                    return Err(Self::#site);
                }
            });
            cond_fns.push((f, reads.clone(), site, plain, by_ref));
        }
        Ok((new_checks, cond_fns, door_memo))
    }

    /// The derives of a struct Rust runs, of its inputs and of its outputs: `Default` exactly
    /// when the default inputs pass the door, `Eq` and `Hash` where no float is held.
    fn type_derives(
        &mut self,
        ge: &GraphExport,
        out_reprs: &[Repr],
        has_tpl: bool,
    ) -> G<(TokenStream, TokenStream, TokenStream)> {
        let mut all_default = true;
        let mut all_ours = true;
        let mut no_float = true;
        let mut all_copy = true;
        for port in &ge.ports {
            let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
            all_default &= self.has_default(&pr, 0);
            all_ours &= self.has_default(&pr, 0)
                || matches!(pr, Repr::Extern(id) if self.stores.get(&id).is_some_and(|s| s.plain));
            no_float &= self.no_float(&pr, 0);
            all_copy &= self.is_copy(&pr);
        }
        // `Default` exactly when the default inputs pass the door: each test, worked out
        // here on the default values, holds
        let defaults_pass = all_default && self.defaults_pass(ge);
        let mut ds = Vec::new();
        if all_ours {
            ds.push(quote!(Clone));
            if all_copy {
                ds.push(quote!(Copy));
            }
            ds.extend([quote!(Debug), quote!(PartialEq)]);
            if no_float {
                ds.extend([quote!(Eq), quote!(Hash)]);
            }
        }
        if defaults_pass {
            ds.push(quote!(Default));
        }
        let inputs_derive = if ds.is_empty() {
            quote!()
        } else {
            quote!(#[derive(#(#ds),*)])
        };
        let mut out_ours = true;
        let mut out_no_float = true;
        let mut out_copy = true;
        for r in out_reprs {
            out_ours &= self.has_default(r, 0)
                || matches!(r, Repr::Extern(id) if self.stores.get(id).is_some_and(|s| s.plain));
            out_no_float &= self.no_float(r, 0);
            out_copy &= self.is_copy(r);
        }
        let out_copy = if out_copy { quote!(Copy,) } else { quote!() };
        let outputs_derive = match (out_ours, out_no_float) {
            (true, true) => quote!(#[derive(Clone, #out_copy Debug, PartialEq, Eq, Hash)]),
            (true, false) => quote!(#[derive(Clone, #out_copy Debug, PartialEq)]),
            _ => quote!(#[derive(Clone, #out_copy Debug)]),
        };
        // the running struct is plain data: `Clone, Debug` when its values' types have them
        // (no memo of template instances)
        let main_derive = if all_ours && out_ours && !has_tpl {
            quote!(#[derive(Clone, Debug)])
        } else {
            quote!()
        };
        Ok((inputs_derive, outputs_derive, main_derive))
    }

    /// The getters of the settled view, one per field the struct lists with its
    /// `…_changed`, and the outputs' struct: its fields and how the view fills them, each
    /// with the index of the first output it is made of (where it goes among the known
    /// ones); whether a getter borrows the struct (an output that is not `Copy`); and the
    /// Rust struct types of the listed fields that hold a struct (name, item).
    #[allow(clippy::type_complexity)]
    fn output_getters(
        &mut self,
        ge: &GraphExport,
        roots: &[TermId],
        out_reprs: &[Repr],
        changed: &[Ident],
    ) -> (
        Vec<(usize, TokenStream)>,
        bool,
        Vec<(usize, TokenStream)>,
        Vec<(usize, TokenStream)>,
        Vec<(String, TokenStream)>,
    ) {
        use graph_compiler::Shape;
        let mut getters = Vec::new();
        let mut borrows_struct = false;
        let mut out_fields = Vec::new();
        let mut out_inits = Vec::new();
        let mut types: Vec<(String, TokenStream)> = Vec::new();
        for l in &ge.listed {
            let osp = self.src.output(ge.span, &l.name);
            let (g, gc) = (
                Ident::new(&l.name, osp),
                Ident::new(&format!("{}_changed", l.name), osp),
            );
            let o = match &l.shape {
                Shape::Out(o) => *o,
                Shape::Struct { .. } => {
                    let first = first_out(&l.shape).unwrap_or(0);
                    let mut flags: Vec<Ident> = Vec::new();
                    let (ty, value, copy) = self.struct_out(ge, &l.name, &l.shape, roots, out_reprs, changed, &mut types, &mut flags);
                    out_fields.push((first, quote!(pub #g: #ty)));
                    // kept whole, and lent: each step it is made of is a field of it (when
                    // every step always holds its value, and no other struct is made of it)
                    let mut leaves = Vec::new();
                    whole_leaves(&l.shape, &mut Vec::new(), &mut |o, path| {
                        leaves.push((self.names.slot_names[&roots[o]].clone(), path.to_vec(), roots[o]));
                    });
                    let free = leaves.iter().all(|(slot, _, t)| {
                        !self.slot_opt.contains(t)
                            && !self.out.whole.iter().any(|w| w.leaves.iter().any(|x| x.0 == *slot))
                    }) && leaves.iter().map(|x| x.0.to_string()).collect::<BTreeSet<_>>().len() == leaves.len();
                    if free {
                        self.out.whole.push(Whole {
                            field: g.clone(),
                            literal: value.clone(),
                            leaves: leaves.into_iter().map(|(a, b, _)| (a, b)).collect(),
                        });
                        borrows_struct = true;
                        out_inits.push((
                            first,
                            if copy { quote!(#g: self.g.#g) } else { quote!(#g: self.g.#g.clone()) },
                        ));
                        getters.push((
                            first,
                            quote! {
                                pub const fn #g(self) -> &'a #ty {
                                    &self.g.#g
                                }
                                /// Whether this output changed in the last settle.
                                pub const fn #gc(self) -> bool {
                                    #(self.g.#flags)||*
                                }
                            },
                        ));
                        continue;
                    }
                    out_inits.push((first, quote!(#g: self.#g())));
                    // a struct of `Copy` values by value (as one is read: its fields are
                    // the struct's own); else a copy of each field
                    let gconst = if copy { quote!(const) } else { quote!() };
                    getters.push((
                        first,
                        quote! {
                            pub #gconst fn #g(self) -> #ty {
                                #value
                            }
                            /// Whether this output changed in the last settle.
                            pub const fn #gc(self) -> bool {
                                #(self.g.#flags)||*
                            }
                        },
                    ));
                    continue;
                }
            };
            let ty = self.ty(&out_reprs[o]);
            let slot = self.names.slot_names[&roots[o]].clone();
            let opt = self.slot_opt.contains(&roots[o]);
            let copy = self.is_copy(&out_reprs[o]);
            // an output in a set that is a type of its own is one of that type (made by
            // the struct: the compiler proved it is in the set)
            let nt = self
                .set_of
                .iter()
                .find(|x| x.0 == ge.rust_name && x.1 && x.2 == o)
                .and_then(|x| self.names.newtype_sets.iter().find(|n| n.0 == x.3))
                    .and_then(|(_, id)| self.names.newtypes.iter().find(|n| n.1 == *id && n.2))
                .map(|n| n.1.clone());
            if let (Some(nt), true, false) = (&nt, copy, opt) {
                out_fields.push((o, quote!(pub #g: #nt)));
                out_inits.push((o, quote!(#g: #nt(self.g.#slot))));
                let c = &changed[o];
                getters.push((
                    o,
                    quote! {
                        pub const fn #g(self) -> #nt {
                            #nt(self.g.#slot)
                        }
                        /// Whether this output changed in the last settle.
                        pub const fn #gc(self) -> bool {
                            self.g.#c
                        }
                    },
                ));
                continue;
            }
            out_fields.push((o, quote!(pub #g: #ty)));
            out_inits.push((
                o,
                match (copy, opt) {
                    (true, false) => quote!(#g: self.g.#slot),
                    (true, true) => quote!(#g: self.g.#slot.expect("output settled")),
                    (false, false) => quote!(#g: self.g.#slot.clone()),
                    (false, true) => quote!(#g: self.g.#slot.clone().expect("output settled")),
                },
            ));
            // a `Copy` value by value, a text as a `&str`, anything else by reference
            // (a borrow of the struct, not of the view: it outlives the view)
            borrows_struct |= !copy;
            let (ret, read) = match (copy, out_reprs[o] == Repr::Str, opt) {
                (true, _, false) => (quote!(#ty), quote!(self.g.#slot)),
                (true, _, true) => (quote!(#ty), quote!(self.g.#slot.expect("output settled"))),
                (false, true, false) => (quote!(&'a str), quote!(self.g.#slot.as_str())),
                (false, true, true) => (
                    quote!(&'a str),
                    quote!(self.g.#slot.as_deref().expect("output settled")),
                ),
                (false, false, false) => (quote!(&'a #ty), quote!(&self.g.#slot)),
                (false, false, true) => (
                    quote!(&'a #ty),
                    quote!(self.g.#slot.as_ref().expect("output settled")),
                ),
            };
            let c = &changed[o];
            // a read of a field is `const` (but `as_deref`)
            let gconst = if opt && out_reprs[o] == Repr::Str {
                quote!()
            } else {
                quote!(const)
            };
            getters.push((
                o,
                quote! {
                    pub #gconst fn #g(self) -> #ret {
                        #read
                    }
                    /// Whether this output changed in the last settle.
                    pub const fn #gc(self) -> bool {
                        self.g.#c
                    }
                },
            ));
        }
        (getters, borrows_struct, out_fields, out_inits, types)
    }

    /// A listed field that holds a struct: its Rust type, the type named by the compiler (its
    /// definition's) unless an item of another shape has that name already, then named by
    /// the export and the path (`OutF`); its item (and those of the structs in it), added to
    /// `types` once; its value as the settled view reads it from the steps it is made of;
    /// the change flags of those steps (each once); and whether every field is `Copy`.
    #[allow(clippy::too_many_arguments)]
    fn struct_out(
        &mut self,
        ge: &GraphExport,
        path: &str,
        shape: &graph_compiler::Shape,
        roots: &[TermId],
        out_reprs: &[Repr],
        changed: &[Ident],
        types: &mut Vec<(String, TokenStream)>,
        flags: &mut Vec<Ident>,
    ) -> (Ident, TokenStream, bool) {
        use graph_compiler::Shape;
        let Shape::Struct { ty, fields } = shape else {
            return (format_ident!("_"), quote!(), true);
        };
        let mut fs = Vec::new();
        let mut inits = Vec::new();
        let (mut copy, mut no_float, mut ours) = (true, true, true);
        let mut upper = false;
        for (f, s) in fields {
            let fi = format_ident!("{}", f);
            upper |= f.chars().any(|c| c.is_uppercase());
            match s {
                Shape::Out(o) => {
                    let r = &out_reprs[*o];
                    let c = self.is_copy(r);
                    copy &= c;
                    no_float &= self.no_float(r, 0);
                    ours &= self.has_default(r, 0)
                        || matches!(r, Repr::Extern(id) if self.stores.get(id).is_some_and(|s| s.plain));
                    let t = self.ty(r);
                    fs.push(quote!(pub #fi: #t));
                    let slot = self.names.slot_names[&roots[*o]].clone();
                    let opt = self.slot_opt.contains(&roots[*o]);
                    inits.push(match (c, opt) {
                        (true, false) => quote!(#fi: self.g.#slot),
                        (true, true) => quote!(#fi: self.g.#slot.expect("output settled")),
                        (false, false) => quote!(#fi: self.g.#slot.clone()),
                        (false, true) => quote!(#fi: self.g.#slot.clone().expect("output settled")),
                    });
                    if !flags.contains(&changed[*o]) {
                        flags.push(changed[*o].clone());
                    }
                }
                Shape::Struct { .. } => {
                    let (t, v, c) = self.struct_out(ge, &format!("{path}_{f}"), s, roots, out_reprs, changed, types, flags);
                    copy &= c;
                    // (what the inner struct derives, this one can)
                    let inner = types.iter().chain(&self.names.out_types).find(|x| x.0 == t.to_string()).map(|x| x.1.to_string()).unwrap_or_default();
                    no_float &= inner.contains("Hash");
                    ours &= inner.contains("PartialEq");
                    fs.push(quote!(pub #fi: #t));
                    inits.push(quote!(#fi: #v));
                }
            }
        }
        let mut ds = vec![quote!(Clone)];
        if copy {
            ds.push(quote!(Copy));
        }
        ds.push(quote!(Debug));
        if ours {
            ds.push(quote!(PartialEq));
            if no_float {
                ds.extend([quote!(Eq), quote!(Hash)]);
            }
        }
        let allow = if upper { quote!(#[allow(non_snake_case)]) } else { quote!() };
        let item = |name: &Ident| {
            let doc = format!(" The fields of a `{ty}` worked out as the program runs: its known fields are constants of the struct that runs it, and a field Rust gives is not given back.");
            quote! {
                #[doc = #doc]
                #[derive(#(#ds),*)]
                #allow
                pub struct #name { #(#fs,)* }
            }
        };
        // a plain store of the definition with these fields, of these types: that store's
        // type (`Above5`, a struct Rust gives and is given back)
        let store = self.stores.iter().find_map(|(id, st)| {
            let book::InfoKind::Struct(sf) = &st.kind else { return None };
            if !st.plain || st.name != *ty || sf.len() != fields.len() {
                return None;
            }
            for (f, s) in fields {
                let Shape::Out(o) = s else { return None };
                let d = st.field_descs.get(f)?;
                if self.cx.repr_of(d, ge.span).ok()? != out_reprs[*o] {
                    return None;
                }
            }
            Some(*id)
        });
        if let Some(id) = store {
            let _ = id;
            let n = format_ident!("{}", ty);
            return (n.clone(), quote!(#n { #(#inits),* }), copy);
        }
        // the definition's name, unless something else is called so
        let same = |n: &str, types: &[(String, TokenStream)]| -> Option<bool> {
            let mine = item(&format_ident!("{}", n)).to_string();
            if let Some(x) = types.iter().chain(&self.names.out_types).find(|x| x.0 == n) {
                return Some(x.1.to_string() == mine);
            }
            if self.names.mod_taken.contains(n)
                || self.plain_types.iter().any(|t| t.name == n)
                || self.stores.values().any(|s| s.name == n)
            {
                return Some(false);
            }
            None
        };
        let mut name = ty.clone();
        if same(&name, types) == Some(false) {
            name = format!("{}{}", ge.rust_name, graph_compiler::book::lower::upper_camel(path));
            while same(&name, types) == Some(false) {
                name.push('_');
            }
        }
        let id = format_ident!("{}", name);
        if same(&name, types).is_none() {
            types.push((name, item(&id)));
        }
        (id.clone(), quote!(#id { #(#inits),* }), copy)
    }

    /// The Rust name of a template's `fn`: what it is (`each`, `member_xs`, `condition`),
    /// and its number.
    fn tpl_ident(&self, tpl: usize) -> Ident {
        if let Some(i) = self.names.tpl_idents.borrow().get(&tpl) {
            return i.clone();
        }
        let given = self.tpls.tpl_given.get(&tpl).cloned();
        let name: String = given
            .clone()
            .unwrap_or_else(|| self.cx.templates[tpl].name.clone())
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let name = match given {
            Some(_) => name,
            None => name
                .trim_end_matches(|c: char| c.is_ascii_digit() || c == '_')
                .to_string(),
        };
        let name = if name.is_empty() || is_keyword(&name) {
            format!("{name}_")
        } else {
            name
        };
        // (a free `fn` of the struct's module: not the name of one of its values' `fn`s, nor
        // of another template's; a number only where two would clash. A fold is asked as a
        // free `fn` only, never as a method, so a value of the struct may have its name: the
        // rule's member the struct keeps, `self.trend()`, is `trend(…)` kept)
        let folded = matches!(self.tpls.answered.get(&tpl), Some(graph_compiler::Answers::Folded { .. }));
        let taken = |n: &str| {
            (!folded && self.names.slot_names.values().any(|s| *s == n))
                || self.port_fields.iter().any(|s| *s == n)
                || self.names.tpl_idents.borrow().values().any(|s| *s == n)
                || self.refuse.refusals.iter().any(|r| r.0 == n)
        };
        let mut n = name.clone();
        let mut k = 2;
        while taken(&n) {
            n = format!("{name}{k}");
            k += 1;
        }
        let id = format_ident!("{}", n);
        self.names.tpl_idents.borrow_mut().insert(tpl, id.clone());
        id
    }

    /// Whether a template, or one it instantiates, instantiates a template that demands its
    /// own kind (`Term::Call`): only then is an instance remembered and its depth watched.
    fn tpl_recurses(&self, tpl: usize) -> bool {
        let mut seen_t = BTreeSet::new();
        let mut tpls = vec![tpl];
        while let Some(x) = tpls.pop() {
            if !seen_t.insert(x) {
                continue;
            }
            let mut stack: Vec<TermId> = self.cx.templates[x].body.into_iter().collect();
            let mut seen = BTreeSet::new();
            while let Some(t) = stack.pop() {
                if !seen.insert(t) {
                    continue;
                }
                match &self.cx.terms[t as usize] {
                    Term::Call(..) => return true,
                    Term::Each(_, y, _) => tpls.push(*y),
                    _ => {}
                }
                stack.extend(self.cx.terms[t as usize].children());
            }
        }
        false
    }

    /// Whether a door test's template is `p != 0` of its one parameter.
    fn tests_nonzero(&self, tpl: usize) -> bool {
        let Some(b) = self.cx.templates[tpl].body else {
            return false;
        };
        let t = |x: TermId| &self.cx.terms[x as usize];
        let zero = |x: TermId| matches!(t(x), Term::Const(Value::Num(n)) if *n == std::rc::Rc::new(Rat::from_integer(0.into())));
        let param = |x: TermId| matches!(t(x), Term::Param(_, 0));
        match t(b) {
            Term::Prim(Op::Not, a) if a.len() == 1 => match t(a[0]) {
                Term::Prim(Op::Eq, e) if e.len() == 2 => {
                    (param(e[0]) && zero(e[1])) || (zero(e[0]) && param(e[1]))
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// A door test's template, written; and whether it is a plain `fn` (it instantiates no
    /// template, so it needs no memo).
    fn door_template(&mut self, tpl: usize) -> G<(Ident, bool)> {
        self.door_template_reading(tpl, false)
    }

    /// `door_template`, for a test given the inputs it reads as they are (`borrow`): a plain
    /// one then reads each that is not `Copy` borrowed.
    fn door_template_reading(&mut self, tpl: usize, borrow: bool) -> G<(Ident, bool)> {
        let plain = match self.cx.templates[tpl].body {
            Some(b) => !self.uses_templates(&[b]),
            None => false,
        };
        if plain && borrow && !self.tpls.tpl_done.contains(&tpl) {
            let params = self.cx.templates[tpl].params.clone();
            if params
                .iter()
                .any(|d| self.cx.repr_of(d, self.span).is_ok_and(|r| !self.is_copy(&r)))
            {
                self.tpls.ref_tpls.insert(tpl);
            }
        }
        if plain {
            self.tpls.plain_tpls.insert(tpl);
            // a `BigRational` is tested where it is, borrowed
            let params = self.cx.templates[tpl].params.clone();
            if !params.is_empty()
                && params
                    .iter()
                    .all(|d| self.cx.repr_of(d, self.span).is_ok_and(|r| r == Repr::BigRatio))
            {
                self.tpls.ref_tpls.insert(tpl);
            }
        }
        self.template(tpl)?;
        Ok((self.tpl_ident(tpl), plain))
    }

    /// A list of texts made by a loop and read only by the join of it: written into the
    /// joined text as it is made, never kept as a list.
    fn joined_only(&self, x: TermId, readers: &BTreeMap<TermId, Vec<TermId>>) -> bool {
        use graph_compiler::value::TextOp;
        let one = |r: &TermId| -> bool {
            match &self.cx.terms[*r as usize] {
                Term::Prim(Op::Text(TextOp::Join), a) => a.len() == 2 && a[0] == x && a[1] != x,
                // the join itself, the one hole of a `format`
                Term::Prim(Op::Format, a) => {
                    a.len() == 2
                        && a[1] == x
                        && matches!(&self.cx.terms[a[0] as usize],
                            Term::Const(Value::Str(t)) if one_hole(t).is_some())
                        && matches!(&self.cx.terms[x as usize],
                            Term::Prim(Op::Text(TextOp::Join), j) if j.len() == 2
                                && matches!(self.cx.terms[j[0] as usize], Term::Each(EachKind::Map, _, _)))
                }
                _ => false,
            }
        };
        let is_loop = matches!(self.cx.terms[x as usize], Term::Each(EachKind::Map, _, _))
            || matches!(
                &self.cx.terms[x as usize],
                Term::Prim(Op::Text(TextOp::Join), _)
            );
        is_loop && matches!(readers.get(&x).map(|v| v.as_slice()), Some([r]) if one(r))
    }

    /// Whether every loop over template `tpl` gives its capture `j` as a list a store keeps
    /// (read as a slice) of members of the Rust type `el`, and nothing else gives it.
    fn given_kept_lists(&mut self, tpl: usize, j: usize, el: &Repr) -> bool {
        let mut any = false;
        for i in 0..self.cx.terms.len() {
            if !self.maps.live.get(i).copied().unwrap_or(true) {
                continue;
            }
            match self.cx.terms[i].clone() {
                Term::Each(_, y, args) if y == tpl => {
                    let Some(a) = args.get(1 + j) else { return false };
                    let Ok(ar) = self.repr(*a) else { return false };
                    let kept = self.default_list_repr(&ar) || self.pool_capacity(&ar).is_some();
                    if !kept || self.list_elem_repr(&ar).as_ref() != Some(el) {
                        return false;
                    }
                    any = true;
                }
                Term::Call(y, _) if y == tpl => return false,
                _ => {}
            }
        }
        any
    }

    /// `t`, `Cast(x)` to a list kept by graph-std's `VecList`, where `x` is a list a loop
    /// makes that nothing else reads: the loop, and the Rust form of the store's members.
    #[allow(clippy::type_complexity)]
    fn made_for_store(&mut self, t: TermId, x: TermId, r: &Repr, cx: &Ctx) -> Option<(EachKind, usize, Vec<TermId>, Repr)> {
        let Term::Each(kind @ (EachKind::Map | EachKind::Filter | EachKind::FlatMap), tpl, args) =
            self.cx.terms[x as usize].clone()
        else {
            return None;
        };
        if !matches!(self.repr(x).ok()?, Repr::Vector(_)) || !self.default_list_repr(r) {
            return None;
        }
        let el = self.list_elem_repr(r)?;
        let read_elsewhere = cx.plan.order.iter().any(|y| *y != t && cx.plan.reads_slots.get(y).is_some_and(|s| s.contains(&x)));
        (!read_elsewhere).then_some((kind, tpl, args, el))
    }

    /// A list a loop makes that the plan walks with its one reader (`plan`'s `walked_with`:
    /// no slot of its own), as an iterator: the `let`s it needs first, the iterator, and
    /// whether it gives its members by value (a map's) or by reference (a filter's). `None`
    /// when it is not such a list, or is not walked that way here.
    fn walk_iter(&mut self, t: TermId, cx: &Ctx) -> G<Option<(Vec<TokenStream>, TokenStream, bool)>> {
        if cx.plan.slots.contains(&t) || cx.leaves.contains(&t) {
            return Ok(None);
        }
        // a list reversed is walked from its end: `xs.iter().rev()`, no list made
        if let Term::Prim(Op::List(graph_compiler::value::ListOp::Reversed), a) = &self.cx.terms[t as usize] {
            let xs = a[0];
            let xr = self.repr(xs)?;
            if !matches!(xr, Repr::Vector(_)) && self.list_elem_repr(&xr).is_none() {
                return Ok(None);
            }
            let v = self.expr_ref(xs, cx)?;
            if let Some(min) = self.par_walk.clone() {
                return Ok(Some((Vec::new(), quote!((#v).par_iter() #min .rev()), false)));
            }
            return Ok(Some((Vec::new(), quote!((#v).iter().rev()), false)));
        }
        let Term::Each(kind @ (EachKind::Map | EachKind::Filter), tpl, args) = self.cx.terms[t as usize].clone() else {
            return Ok(None);
        };
        if self.tpl_recurses(tpl) {
            return Ok(None);
        }
        // the list it walks: another such walk, or a list read where it is
        let inner = self.walk_iter(args[0], cx)?;
        // (a filter's test is given each member by reference whatever the walk gives)
        let by_value = inner.as_ref().map(|i| i.2 && kind != EachKind::Filter);
        let (coll_owned, coll, caps, call, elem_r, body_r) = self.each_parts_over(tpl, &args, cx, by_value)?;
        if inner.is_none() && !coll_owned.is_empty() {
            return Ok(None);
        }
        let par = self.par_walk.clone();
        let (mut lets, src, owned) = match (inner, &par) {
            (Some(i), _) => i,
            (None, Some(min)) => (Vec::new(), quote!((#coll).par_iter() #min), false),
            (None, None) => (Vec::new(), quote!((#coll).iter()), false),
        };
        // the values the body reads: read where they are, or bound once under a name of
        // this walk's own (always, for a walk at once: what each thread reads is bound first)
        let mut call = call;
        for (j, c) in caps.iter().enumerate() {
            match let_of_place(c).filter(|_| par.is_none()) {
                Some((n, e)) => call = with_ident(call, &n, &quote!((#e))),
                None => {
                    let n = format!("__cap{j}");
                    let fresh = format_ident!("__cap{}w{}", tpl, j);
                    call = with_ident(call, &n, &quote!(#fresh));
                    lets.push(with_ident(c.clone(), &n, &quote!(#fresh)));
                }
            }
        }
        let r = self.repr(t)?;
        Ok(Some(match kind {
            EachKind::Map => {
                let Repr::Vector(out_el) = &r else { return bug("a map that makes no list") };
                let conv = self.coerce(call, &body_r, out_el)?;
                (lets, quote!(#src.map(|__x| #conv)), true)
            }
            _ => {
                let pat = if owned { quote!(__x) } else { quote!(&__x) };
                let _ = elem_r;
                (lets, quote!(#src.filter(|#pat| #call)), owned)
            }
        }))
    }

    /// Whether the walk over template `tpl` of the list `args[0]` runs its members' work at
    /// once: the postlude's choice for its kind (`postlude.parallel`, the struct's
    /// `build.parallel`). Its kind is a fact of the generator's: a few operations for each
    /// member (the body's own work takes a few, `lazy::constant_time`, or the list is one its
    /// set keeps short), or more.
    fn walk_at_once(&mut self, tpl: usize, args: &[TermId], cx: &Ctx) -> bool {
        self.walk_at_once_as(tpl, args, cx, false)
    }

    /// `walk_at_once`, for a walk whose members are summed: of floats (`float`), whose sum
    /// depends on the order of the additions, the kind `floats` in place of `more`.
    fn walk_at_once_as(&mut self, tpl: usize, args: &[TermId], cx: &Ctx, float: bool) -> bool {
        use graph_compiler::Run;
        if self.running.sequential() || self.tpl_recurses(tpl) {
            return false;
        }
        let longest = lazy::list_len_max(self, args[0]);
        let few = longest.is_some_and(|n| n <= lazy::SHORT_WALK)
            || match self.cx.templates[tpl].body {
                Some(b) => lazy::constant_time(self, b, cx.plan),
                None => true,
            };
        // (a list its set keeps under `at_least` never gives a thread its share)
        let short = longest.is_some_and(|n| n < self.running.at_least as u64);
        let run = if few {
            self.running.few
        } else if short {
            self.running.short
        } else if float {
            self.running.floats
        } else {
            self.running.more
        };
        run == Run::Parallel
    }

    /// `.with_min_len(n)` of a walk at once: each thread is given `at_least` members or more,
    /// so a list that arrives shorter is walked on the thread that asks (rayon splits it no
    /// further, and no other thread is woken).
    fn min_len(&self) -> TokenStream {
        match self.running.at_least {
            0 | 1 => quote!(),
            n => {
                let n = Literal::usize_unsuffixed(n);
                quote!(.with_min_len(#n))
            }
        }
    }

    /// Whether a chain of walks `walk_iter` writes as one iterator (`t` and the walks it is
    /// made of) has a walk that runs at once (`walk_at_once_as`; `float`: its members are
    /// floats summed): then the whole chain does, on rayon's threads.
    fn chain_at_once(&mut self, t: TermId, cx: &Ctx, float: bool) -> bool {
        let mut t = t;
        loop {
            if cx.plan.slots.contains(&t) || cx.leaves.contains(&t) {
                return false;
            }
            match self.cx.terms[t as usize].clone() {
                Term::Prim(Op::List(graph_compiler::value::ListOp::Reversed), _) => return false,
                Term::Each(EachKind::Map | EachKind::Filter, tpl, args) if !self.tpl_recurses(tpl) => {
                    if self.walk_at_once_as(tpl, &args, cx, float) {
                        return true;
                    }
                    t = args[0];
                }
                _ => return false,
            }
        }
    }

    /// A loop over a list (`Term::Each`) at the Rust type `r`; with `into_vec`, a list made
    /// by it is made as a `Vec` of members of that Rust type instead (for a list kept by a
    /// store, made from it).
    fn each_expr(
        &mut self,
        kind: EachKind,
        tpl: usize,
        args: &[TermId],
        r: &Repr,
        into_vec: Option<&Repr>,
        cx: &Ctx,
    ) -> G<TokenStream> {
        let rt = rt();
        let r = r.clone();
        let vt = self.ty(&r);
        // the list given by a walk of its own (a filter, a map the plan walks with this
        // one): one iterator, no list made between
        if matches!(kind, EachKind::Map | EachKind::Filter | EachKind::All) && !self.tpl_recurses(tpl) {
            let into_vec_given = into_vec;
            // (`build.parallel`) the whole chain at once when one of its walks is
            let par = (self.walk_at_once(tpl, args, cx) || self.chain_at_once(args[0], cx, false)).then(|| self.min_len());
            let outer = std::mem::replace(&mut self.par_walk, par.clone());
            let inner = self.walk_iter(args[0], cx);
            self.par_walk = outer;
            if let Some((mut lets, src, owned)) = inner? {
                let by_value = owned && kind != EachKind::Filter;
                let (_, _, caps, call, elem_r, body_r) = self.each_parts_over(tpl, args, cx, Some(by_value))?;
                let mut call = call;
                for (j, c) in caps.iter().enumerate() {
                    match let_of_place(c).filter(|_| par.is_none()) {
                        Some((n, e)) => call = with_ident(call, &n, &quote!((#e))),
                        None => {
                            let n = format!("__cap{j}");
                            let fresh = format_ident!("__cap{}w{}", tpl, j);
                            call = with_ident(call, &n, &quote!(#fresh));
                            lets.push(with_ident(c.clone(), &n, &quote!(#fresh)));
                        }
                    }
                }
                let pat = if owned { quote!(__x) } else { quote!(&__x) };
                // (rayon collects into a `Vec`; a run-time `Vector` is made from it)
                let into_vec = if par.is_some() && into_vec.is_none() {
                    match &r {
                        Repr::Vector(out_el) => Some((**out_el).clone()),
                        _ => None,
                    }
                } else {
                    into_vec.cloned()
                };
                let into_vec = into_vec.as_ref();
                let walk = match kind {
                    EachKind::All => quote!(#src.all(|__x| #call)),
                    EachKind::Map => {
                        let Repr::Vector(out_el) = &r else { return bug("a map that makes no list") };
                        let (out_el, coll_ty) = match into_vec {
                            Some(e) => (e.clone(), quote!(::std::vec::Vec<_>)),
                            None => ((**out_el).clone(), quote!(#vt)),
                        };
                        let conv = self.coerce(call, &body_r, &out_el)?;
                        quote!(#src.map(|__x| #conv).collect::<#coll_ty>())
                    }
                    _ => {
                        let Repr::Vector(out_el) = &r else { return bug("a filter that makes no list") };
                        let (out_el, coll_ty) = match into_vec {
                            Some(e) => (e.clone(), quote!(::std::vec::Vec<_>)),
                            None => ((**out_el).clone(), quote!(#vt)),
                        };
                        // (a member kept as it is: given on, copied or cloned)
                        let keep = if out_el != elem_r {
                            let item = if owned { quote!(__x) } else if self.is_copy(&elem_r) { quote!(*__x) } else { quote!(__x.clone()) };
                            let conv = self.coerce(item, &elem_r, &out_el)?;
                            quote!(.map(|__x| #conv))
                        } else if owned {
                            quote!()
                        } else if self.is_copy(&elem_r) {
                            quote!(.copied())
                        } else {
                            quote!(.cloned())
                        };
                        quote!(#src.filter(|#pat| #call) #keep .collect::<#coll_ty>())
                    }
                };
                if par.is_some() {
                    let walk = if kind != EachKind::All && into_vec_given.is_none() {
                        quote!(#rt::Vector::from(#walk))
                    } else {
                        walk
                    };
                    return Ok(quote!({
                        use ::graph_std::rayon::prelude::*;
                        #(#lets)*
                        #walk
                    }));
                }
                return Ok(if lets.is_empty() { quote!((#walk)) } else { quote!({ #(#lets)* #walk }) });
            }
        }
        let (coll_owned, coll, caps, call, elem_r, body_r) =
            self.each_parts(tpl, &args, cx)?;
        let plain = self.tpls.plain_tpls.contains(&tpl);
        // a list made here is bound in a `match`, so that it lives as long as the
        // loop; one walked where it is kept is read there
        let in_place = coll_owned.is_empty();
        let wrap = |inner: TokenStream| {
            if in_place {
                let mut inner = with_ident(inner, "__coll", &quote!((#coll)));
                // (a value read where it is kept is read there, not bound first)
                let mut lets = Vec::new();
                for c in &caps {
                    match let_of_place(c) {
                        Some((n, e)) => inner = with_ident(inner, &n, &quote!((#e))),
                        None => lets.push(c.clone()),
                    }
                }
                // (one expression: no block)
                let statements = inner.clone().into_iter().any(|t| matches!(t, proc_macro2::TokenTree::Punct(p) if p.as_char() == ';'));
                if lets.is_empty() && !statements {
                    return quote!((#inner));
                }
                return quote!({
                    #(#lets)*
                    #inner
                });
            }
            quote!({
                #coll_owned
                match #coll {
                    __coll => {
                        #(#caps)*
                        #inner
                    }
                }
            })
        };
        // a list made: a run-time `Vector`, or (`into_vec`) a `Vec` for a store to keep;
        // made by an iterator when the body is a plain `fn` (nothing to pass on with `?`)
        let made = |el: &Repr| -> G<(Repr, TokenStream, TokenStream, TokenStream)> {
            let Repr::Vector(out_el) = el else {
                return bug("a loop that makes a list, to a non-vector");
            };
            Ok(match into_vec {
                Some(e) => (e.clone(), quote!(::std::vec::Vec<_>), quote!(::std::vec::Vec::new()), quote!(__out.push)),
                None => ((**out_el).clone(), quote!(#vt), quote!(#rt::Vector::new()), quote!(__out = __out.push)),
            })
        };
        match kind {
            EachKind::Map => {
                let (out_el, coll_ty, empty, push) = made(&r)?;
                if plain && self.walk_at_once(tpl, args, cx) {
                    // (`build.parallel`) the members' work at once, on rayon's threads: what
                    // the body reads is bound before the walk, so that the closure holds only
                    // values every thread may read
                    let conv = self.coerce(call.clone(), &body_r, &out_el)?;
                    let min = self.min_len();
                    let walk = quote!(__coll.par_iter() #min .map(|__x| #conv).collect::<::std::vec::Vec<_>>());
                    let walk = match into_vec {
                        Some(_) => walk,
                        None => quote!(#rt::Vector::from(#walk)),
                    };
                    let walk = with_ident(walk, "__coll", &quote!((#coll)));
                    return Ok(quote!({
                        #coll_owned
                        use ::graph_std::rayon::prelude::*;
                        #(#caps)*
                        #walk
                    }));
                }
                if plain {
                    let conv = self.coerce(call.clone(), &body_r, &out_el)?;
                    return Ok(wrap(quote!(__coll.iter().map(|__x| #conv).collect::<#coll_ty>())));
                }
                let conv = self.coerce(quote!(__y), &body_r, &out_el)?;
                Ok(wrap(quote! {
                    let mut __out: #coll_ty = #empty;
                    for __x in __coll.iter() {
                        let __y = #call;
                        #push(#conv);
                    }
                    __out
                }))
            }
            EachKind::FlatMap => {
                let (out_el, coll_ty, empty, push) = made(&r)?;
                let Repr::Vector(body_el) = &body_r else {
                    return bug("flat map of a non-vector");
                };
                let conv = self.coerce(quote!(__z.clone()), body_el, &out_el)?;
                Ok(wrap(quote! {
                    let mut __out: #coll_ty = #empty;
                    for __x in __coll.iter() {
                        for __z in #call.iter() {
                            #push(#conv);
                        }
                    }
                    __out
                }))
            }
            EachKind::Filter => {
                let (out_el, coll_ty, empty, push) = made(&r)?;
                let conv = self.coerce(quote!(__x.clone()), &elem_r, &out_el)?;
                if plain && self.walk_at_once(tpl, args, cx) {
                    // (`build.parallel`) each member tested at once, those kept in their order
                    let min = self.min_len();
                    let walk = quote!(__coll.par_iter() #min .filter(|&__x| #call).map(|__x| #conv).collect::<::std::vec::Vec<_>>());
                    let walk = match into_vec {
                        Some(_) => walk,
                        None => quote!(#rt::Vector::from(#walk)),
                    };
                    let walk = with_ident(walk, "__coll", &quote!((#coll)));
                    return Ok(quote!({
                        #coll_owned
                        use ::graph_std::rayon::prelude::*;
                        #(#caps)*
                        #walk
                    }));
                }
                if plain {
                    return Ok(wrap(quote!(__coll.iter().filter(|&__x| #call).map(|__x| #conv).collect::<#coll_ty>())));
                }
                Ok(wrap(quote! {
                    let mut __out: #coll_ty = #empty;
                    for __x in __coll.iter() {
                        if #call {
                            #push(#conv);
                        }
                    }
                    __out
                }))
            }
            // members of one class: only the length matters, and the answer for a
            // length repeats from some point on, so it is read from the length
            EachKind::Dfa(i) if self.cx.dfas[i].classes == 1 => {
                let d = self.cx.dfas[i].clone();
                let mut seen: Vec<u32> = Vec::new();
                let mut st = d.start;
                while !seen.contains(&st) {
                    seen.push(st);
                    st = d.table[st as usize];
                }
                let t = seen.iter().position(|x| *x == st).unwrap();
                let head: Vec<bool> = seen[..t].iter().map(|q| d.accept[*q as usize]).collect();
                let cycle: Vec<bool> = seen[t..].iter().map(|q| d.accept[*q as usize]).collect();
                let (tl, pl) = (Literal::usize_unsuffixed(t), Literal::usize_unsuffixed(cycle.len()));
                let (hn, cn) = (head.len(), cycle.len());
                if t == 0 {
                    return Ok(wrap(quote! {
                        const CYCLE: [bool; #cn] = [#(#cycle),*];
                        CYCLE[__coll.len() % #pl]
                    }));
                }
                Ok(wrap(quote! {
                    const HEAD: [bool; #hn] = [#(#head),*];
                    const CYCLE: [bool; #cn] = [#(#cycle),*];
                    let __n = __coll.len();
                    if __n < #tl { HEAD[__n] } else { CYCLE[(__n - #tl) % #pl] }
                }))
            }
            // (codegen loop 6) an automaton that accepts once a member of some classes has
            // come (`[.._, 0, .._]`), or as long as none of the others has, is a walk that
            // stops there: `any`, `all`
            EachKind::Dfa(i) if dfa_any(&self.cx.dfas[i]).is_some() => {
                let (classes, any) = dfa_any(&self.cx.dfas[i]).unwrap();
                let cs: Vec<Literal> = classes.iter().map(|c| Literal::u32_unsuffixed(*c)).collect();
                let test = match cs.as_slice() {
                    [c] => quote!((#call) == #c),
                    _ => quote!(matches!(#call, #(#cs)|*)),
                };
                Ok(wrap(if any {
                    quote!(__coll.iter().any(|__x| #test))
                } else {
                    quote!(__coll.iter().all(|__x| #test))
                }))
            }
            EachKind::Dfa(i) => {
                let d = self.cx.dfas[i].clone();
                let n = d.table.len();
                let s = d.accept.len();
                let c = Literal::usize_unsuffixed(d.classes as usize);
                let table = d.table.iter().map(|x| Literal::u32_unsuffixed(*x));
                let accept = d.accept.iter();
                let start = Literal::u32_unsuffixed(d.start);
                Ok(wrap(quote! {
                    const NEXT: [u32; #n] = [#(#table),*];
                    const ENDS: [bool; #s] = [#(#accept),*];
                    let mut __st: u32 = #start;
                    for __x in __coll.iter() {
                        __st = NEXT[__st as usize * #c + (#call) as usize];
                    }
                    ENDS[__st as usize]
                }))
            }
            EachKind::All if plain && self.walk_at_once(tpl, args, cx) => {
                // (`build.parallel`) each member tested at once; the first `false` stops the rest
                let min = self.min_len();
                let walk = with_ident(quote!(__coll.par_iter() #min .all(|__x| #call)), "__coll", &quote!((#coll)));
                Ok(quote!({
                    #coll_owned
                    use ::graph_std::rayon::prelude::*;
                    #(#caps)*
                    #walk
                }))
            }
            EachKind::All if plain => Ok(wrap(quote!(__coll.iter().all(|__x| #call)))),
            EachKind::All => Ok(wrap(quote! {
                let mut __ok = true;
                for __x in __coll.iter() {
                    if !#call {
                        __ok = false;
                        break;
                    }
                }
                __ok
            })),
        }
    }

    /// A loop over a list (`Term::Each`): what binds the list (and a list made for it),
    /// the list, the captured values, the call of the body for `__x`, and the Rust forms of
    /// a member and of the body's result.
    #[allow(clippy::type_complexity)]
    fn each_parts(
        &mut self,
        tpl: usize,
        args: &[TermId],
        cx: &Ctx,
    ) -> G<(
        TokenStream,
        TokenStream,
        Vec<TokenStream>,
        TokenStream,
        Repr,
        Repr,
    )> {
        self.each_parts_over(tpl, args, cx, None)
    }

    /// `each_parts`, the list given by another walk (`walked`: whether that walk gives its
    /// members by value rather than by reference): no list is read for it.
    #[allow(clippy::type_complexity)]
    fn each_parts_over(
        &mut self,
        tpl: usize,
        args: &[TermId],
        cx: &Ctx,
        walked: Option<bool>,
    ) -> G<(
        TokenStream,
        TokenStream,
        Vec<TokenStream>,
        TokenStream,
        Repr,
        Repr,
    )> {
        // a loop; its body a `fn` of its own, remembered only where it recurses
        let plain = !self.tpl_recurses(tpl);
        if plain {
            self.tpls.plain_tpls.insert(tpl);
            self.tpls.ref_tpls.insert(tpl);
        }
        self.template(tpl)?;
        let f = self.tpl_ident(tpl);
        // a body the generator cannot name for what it makes (`each2`), of one expression,
        // is written in the loop (`tidy`, `IN_PLACE`)
        if plain && !self.tpls.tpl_given.contains_key(&tpl) {
            self.in_place_fns.insert(f.to_string());
        }
        let params = self.cx.templates[tpl].params.clone();
        let elem_r = diag(self.cx.repr_of(params.last().unwrap(), self.span))?;
        let coll_r = Repr::Vector(Box::new(elem_r.clone()));
        // the list walked in place when it already has the list's Rust type
        let ar = self.repr(args[0])?;
        let in_store = self.list_elem_repr(&ar).as_ref() == Some(&elem_r)
            && matches!(&ar, Repr::Extern(id) if {
                let p = self.cx.extern_tys[*id].tokens.to_string();
                p.contains("VecList") || p.contains("PoolVec")
            });
        let (coll_owned, coll) = if walked.is_some() {
            (quote!(), quote!())
        } else if ar == coll_r {
            (quote!(), self.expr_ref(args[0], cx)?)
        } else if in_store {
            // a list kept by a store: walked where it is kept
            let xe = self.expr_ref(args[0], cx)?;
            (quote!(), quote!((#xe).as_slice()))
        } else {
            let e = self.expr_as(args[0], &coll_r, cx)?;
            (quote!(let __list = #e;), quote!(&__list))
        };
        let mut caps = Vec::new();
        let mut cap_names = Vec::new();
        let inner = self.cx.templates[tpl].captured.clone();
        for (j, a) in args[1..].iter().enumerate() {
            let n = format_ident!("__cap{}", j);
            let ar = self.repr(*a)?;
            // a value the body reads at another Rust type (a list kept by a store, read as a
            // run-time vector): made at that type once, given by reference
            let cr = match inner.get(j) {
                Some(c) => self.repr(*c)?,
                None => ar.clone(),
            };
            if self.refuse.false_terms.contains(a) {
                // a flag folded into the map it guards: not given
            } else if self.tpls.slice_caps.contains(&(tpl, j)) {
                // a list a store keeps, lent as its slice
                let e = self.expr_ref(*a, cx)?;
                caps.push(quote!(let #n = (#e).as_slice();));
                cap_names.push(quote!(#n));
            } else if plain && !self.is_copy(&ar) && cr != ar {
                let v = format_ident!("__cap{}_v", j);
                let e = self.expr_as(*a, &cr, cx)?;
                caps.push(quote!(let #v = #e; let #n = &#v;));
                cap_names.push(quote!(#n));
            } else if plain && !self.is_copy(&ar) {
                let e = self.expr_ref(*a, cx)?;
                caps.push(quote!(let #n = #e;));
                cap_names.push(quote!(#n));
            } else {
                let e = self.expr(*a, cx, false)?;
                caps.push(quote!(let #n = #e;));
                cap_names.push(if self.is_copy(&ar) {
                    quote!(#n)
                } else {
                    quote!(#n.clone())
                });
            }
        }
        let x = if walked == Some(true) {
            // (a member given by value: lent to the body, or copied)
            if self.is_copy(&elem_r) || !plain {
                quote!(__x)
            } else {
                quote!(&__x)
            }
        } else if plain && !self.is_copy(&elem_r) {
            quote!(__x)
        } else if self.is_copy(&elem_r) {
            quote!(*__x)
        } else {
            quote!(__x.clone())
        };
        let call = if plain {
            quote!(#f(#x, #(#cap_names),*))
        } else {
            let st = self.store(cx);
            quote!(#f(#st, #x, #(#cap_names),*)?)
        };
        let body_r = diag(
            self.cx
                .repr_of(&self.cx.templates[tpl].result.clone(), self.span),
        )?;
        Ok((coll_owned, coll, caps, call, elem_r, body_r))
    }

    /// A chain of `replace`s of single known characters by known texts (`.replace("&", "&amp;")
    /// .replace("<", "&lt;")`), where one pass gives the same text: the text replaced, and
    /// each character with its text, in order. No later character may occur in an earlier
    /// replacement (the chain would replace it again; one pass would not).
    fn replace_chain(&self, t: TermId) -> Option<(TermId, Vec<(char, String)>)> {
        use graph_compiler::value::TextOp;
        let mut pairs = Vec::new();
        let mut x = t;
        while let Term::Prim(Op::Text(TextOp::Replace), a) = &self.cx.terms[x as usize] {
            let (Term::Const(Value::Str(this)), Term::Const(Value::Str(with))) =
                (&self.cx.terms[a[1] as usize], &self.cx.terms[a[2] as usize])
            else {
                break;
            };
            let mut cs = this.chars();
            let (Some(c), None) = (cs.next(), cs.next()) else {
                break;
            };
            pairs.push((c, with.to_string()));
            x = a[0];
        }
        if pairs.is_empty() {
            return None;
        }
        pairs.reverse();
        for (i, (_, w)) in pairs.iter().enumerate() {
            if pairs[i + 1..].iter().any(|(c, _)| w.contains(*c)) {
                return None;
            }
            if pairs[..i].iter().any(|(c, _)| *c == pairs[i].0) {
                return None;
            }
        }
        Some((x, pairs))
    }

    /// The characters a chain of `replace`s replaces and their texts, as a constant of the
    /// module named for what the program makes with them (`HTML_REPLACEMENTS`), written once.
    fn replacements(&mut self, t: TermId, pairs: &[(char, String)]) -> Ident {
        let key: String = pairs.iter().map(|(c, w)| format!("{c}{w}\u{0}")).collect();
        if let Some((_, i)) = self.maps.tables.iter().find(|(k, _)| *k == key) {
            return i.clone();
        }
        // the program's name for this chain: here, or where it makes the same one
        let snake = |n: &str| {
            n.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        let named = self
            .cx
            .term_names
            .get(&t)
            .filter(|n| snake(n))
            .cloned()
            .or_else(|| {
                let mut ks: Vec<(TermId, String)> = self
                    .cx
                    .term_names
                    .iter()
                    .filter(|(k, n)| {
                        snake(n)
                            && self
                                .replace_chain(**k)
                                .is_some_and(|(_, ps)| ps.as_slice() == pairs)
                    })
                    .map(|(k, n)| (*k, n.clone()))
                    .collect();
                ks.sort();
                ks.into_iter().next().map(|(_, n)| n)
            });
        let base = match named.as_deref() {
            Some(n) => {
                format!("{}_REPLACEMENTS", n.to_uppercase())
            }
            _ => "REPLACEMENTS".to_string(),
        };
        let mut name = base.clone();
        let mut k = 2;
        while self.maps.tables.iter().any(|(_, i)| *i == name) {
            name = format!("{base}_{k}");
            k += 1;
        }
        let id = format_ident!("{}", name);
        let ps = pairs.iter().map(|(c, w)| quote!((#c, #w)));
        let doc = " Each character `replace` replaces here, and the text it puts in its place.";
        self.out.helpers.push(quote! {
            #[doc = #doc]
            const #id: &[(char, &str)] = &[#(#ps),*];
        });
        self.maps.tables.push((key, id.clone()));
        id
    }

    /// `replace_chain` as a `CharMap`, which writes itself (a `Display`): no text is made
    /// for each step.
    fn char_map(&mut self, t: TermId, cx: &Ctx) -> G<Option<TokenStream>> {
        let Some((base, pairs)) = self.replace_chain(t) else {
            return Ok(None);
        };
        let b = if self.repr(base)? == Repr::Str {
            self.text_ref(base, cx)?
        } else {
            let e = self.expr(base, cx, false)?;
            quote!(&#e)
        };
        let table = self.replacements(t, &pairs);
        Ok(Some(quote!(::graph_std::text::CharMap(#b, #table))))
    }

    /// `m.get(k)`, looked up once in the `fn` being written (an `Option` of a reference, which
    /// is `Copy`): its local.
    fn got(&mut self, m: TermId, k: TermId, cx: &Ctx) -> G<TokenStream> {
        if let Some(i) = self.maps.gets.get(&(m, k)) {
            return Ok(quote!(#i));
        }
        let (me, ke) = (self.expr_ref(m, cx)?, self.lookup_key(m, k, cx)?);
        let i = format_ident!("__found{}", self.maps.gets.len());
        self.out.clause_lets.push(quote!(let #i = #me.get(#ke);));
        self.maps.gets.insert((m, k), i.clone());
        Ok(quote!(#i))
    }

    /// The key looked up in a map, by reference.
    fn lookup_key(&mut self, m: TermId, k: TermId, cx: &Ctx) -> G<TokenStream> {
        let (Repr::Map(kr, _) | Repr::HashMap(kr, _)) = self.repr(m)? else {
            return self.expr_ref(k, cx);
        };
        if self.repr(k)? == *kr {
            // a text of a struct's own, borrowed where the struct keeps it (`&*c.author`)
            if *kr == Repr::Str {
                if let Term::Field(x, f) = self.cx.terms[k as usize].clone() {
                    if self.struct_store(x).is_some() {
                        return self.store_text_ref(x, &f, cx);
                    }
                }
            }
            self.expr_ref(k, cx)
        } else {
            let e = self.expr_as(k, &kr, cx)?;
            Ok(quote!(&#e))
        }
    }

    /// `m has no k` (the flag folded into `m`, if any): `(m, k)`.
    fn lookup_miss(&self, mut c: TermId) -> Option<(TermId, TermId)> {
        if let Term::Select(f, t, x) = self.cx.terms[c as usize] {
            if self.refuse.false_terms.contains(&f) && self.cx.term_const_bool(t) == Some(true) {
                c = x;
            }
        }
        let Term::Select(h, f, t) = self.cx.terms[c as usize] else {
            return None;
        };
        if self.cx.term_const_bool(f) != Some(false) || self.cx.term_const_bool(t) != Some(true) {
            return None;
        }
        match &self.cx.terms[h as usize] {
            Term::Prim(Op::Has, a) if a.len() == 2 => Some((a[0], a[1])),
            _ => None,
        }
    }

    /// A text read where it is (`&str`-like): `if m has no k { d } else { m[k] }` is one
    /// lookup, `m.get(k).unwrap_or(d)`.
    fn text_ref(&mut self, t: TermId, cx: &Ctx) -> G<TokenStream> {
        if !cx.plan.slots.contains(&t) || cx.tpl.is_some() {
            if let Term::Select(c, d, v) = self.cx.terms[t as usize] {
                if let Some((m, k)) = self.lookup_miss(c) {
                    if matches!(&self.cx.terms[v as usize], Term::Prim(Op::MapAt, a) if a[0] == m && a[1] == k)
                        && self.repr(d)? == Repr::Str
                        && self.repr(v)? == Repr::Str
                    {
                        let (me, ke, de) = (
                            self.expr_ref(m, cx)?,
                            self.expr_ref(k, cx)?,
                            self.text_ref(d, cx)?,
                        );
                        return Ok(quote!(#me.get(#ke).unwrap_or(#de)));
                    }
                }
            }
        }
        self.expr_ref(t, cx)
    }

    /// A text written out by `format` with its characters replaced as it is written: one
    /// replaced text, or a choice of such (a text not replaced is one with no replacements),
    /// so that nothing is made for it.
    fn display_arg(&mut self, t: TermId, plain: bool, cx: &Ctx) -> G<Option<TokenStream>> {
        if cx.plan.slots.contains(&t) && cx.tpl.is_none() && plain {
            let e = self.expr_ref(t, cx)?;
            return Ok(Some(quote!(::graph_std::text::CharMap(#e, &[]))));
        }
        if let Some(m) = self.char_map(t, cx)? {
            return Ok(Some(m));
        }
        if let Term::Select(c, a, b) = self.cx.terms[t as usize].clone() {
            if self.alt_test(c).is_none()
                && (self.replace_chain(a).is_some() || self.replace_chain(b).is_some())
                && self.repr(a)? == Repr::Str
                && self.repr(b)? == Repr::Str
                && (!cx.plan.slots.contains(&a) || cx.tpl.is_some())
                && (!cx.plan.slots.contains(&b) || cx.tpl.is_some())
            {
                // the same replacements on both sides: one text, then replaced
                if let (Some((ba, pa)), Some((bb, pb))) =
                    (self.replace_chain(a), self.replace_chain(b))
                {
                    if pa == pb {
                        if let Some((m, k)) = self.lookup_miss(c) {
                            if matches!(&self.cx.terms[bb as usize], Term::Prim(Op::MapAt, x) if x[0] == m && x[1] == k)
                                && self.repr(ba)? == Repr::Str
                            {
                                let de = self.text_ref(ba, cx)?;
                                let g = if cx.locals || cx.tpl.is_some() {
                                    self.got(m, k, cx)?
                                } else {
                                    let (me, ke) = (self.expr_ref(m, cx)?, self.expr_ref(k, cx)?);
                                    quote!(#me.get(#ke))
                                };
                                let table = self.replacements(a, &pa);
                                return Ok(Some(
                                    quote!(::graph_std::text::CharMap(#g.unwrap_or(#de), #table)),
                                ));
                            }
                        }
                    }
                }
                let ce = self.expr_as(c, &Repr::Bool, cx)?;
                let (Some(ae), Some(be)) = (
                    self.display_arg(a, true, cx)?,
                    self.display_arg(b, true, cx)?,
                ) else {
                    return Ok(None);
                };
                return Ok(Some(quote!((if #ce { #ae } else { #be }))));
            }
        }
        if plain && self.repr(t)? == Repr::Str {
            let e = self.expr_ref(t, cx)?;
            return Ok(Some(quote!(::graph_std::text::CharMap(#e, &[]))));
        }
        Ok(None)
    }

    /// Whether code may be in a `const fn`: it names nothing `const` code may not call (a
    /// store, a text, an allocation, a method of floats that is not `const`).
    fn const_body(body: &TokenStream) -> bool {
        const DENY: &[&str] = &[
            "graph_std",
            "graph_runtime",
            "Store",
            "format",
            "String",
            "clone",
            "into",
            "iter",
            "floor",
            "ceil",
            "round",
            "trunc",
            "sqrt",
            "pow",
            "contains",
            "get",
            "expect",
            "unwrap",
            "Vec",
            "replace",
            "to_string",
            "min",
            "max",
        ];
        fn walk(ts: TokenStream, out: &mut BTreeSet<String>) {
            for t in ts {
                match t {
                    proc_macro2::TokenTree::Ident(i) => {
                        out.insert(i.to_string());
                    }
                    proc_macro2::TokenTree::Group(g) => walk(g.stream(), out),
                    _ => {}
                }
            }
        }
        let mut ids = BTreeSet::new();
        walk(nonzero_gets(body.clone()), &mut ids);
        !ids.iter().any(|i| DENY.iter().any(|d| i.contains(d)))
    }

    /// A text that is one of some known texts, as a `&'static str`: a constant, or a choice of
    /// them.
    fn static_text(&mut self, t: TermId, cx: &Ctx) -> G<Option<TokenStream>> {
        match self.cx.terms[t as usize].clone() {
            Term::Const(Value::Str(k)) => {
                let k: &str = &k;
                Ok(Some(quote!(#k)))
            }
            Term::Select(c, a, b) if self.alt_test(c).is_none() => {
                if !(self.is_static_text(a) && self.is_static_text(b)) {
                    return Ok(None);
                }
                let ce = self.expr_as(c, &Repr::Bool, cx)?;
                let (ae, be) = (self.static_text(a, cx)?, self.static_text(b, cx)?);
                Ok(Some(quote!((if #ce { #ae } else { #be }))))
            }
            // (round 5) a `match` on which alternative a value is, each arm one of some known
            // texts: written as any `match` is, each text its literal
            Term::Select(_, a, b) => {
                if !(self.is_static_text(a) && self.is_static_text(b)) {
                    return Ok(None);
                }
                let was = std::mem::replace(&mut self.static_texts, true);
                let e = self.expr(t, cx, true);
                self.static_texts = was;
                Ok(Some(e?))
            }
            _ => Ok(None),
        }
    }

    fn is_static_text(&self, t: TermId) -> bool {
        match &self.cx.terms[t as usize] {
            Term::Const(Value::Str(_)) => true,
            Term::Select(_, a, b) => self.is_static_text(*a) && self.is_static_text(*b),
            _ => false,
        }
    }

    /// Whether a value worked out inside `host` can be kept there as a `&'static str`: it is
    /// one of some known texts, and each place it is read writes it out (`format`) or keeps it
    /// in a plain store's text field (a `Cow`).
    fn static_text_local(
        &self,
        x: TermId,
        host: TermId,
        need: &BTreeSet<TermId>,
        readers: &BTreeMap<TermId, Vec<TermId>>,
        p: &Plan,
    ) -> bool {
        if !matches!(self.cx.terms[x as usize], Term::Select(..)) || !self.is_static_text(x) {
            return false;
        }
        fn uses_ok(g: &Gen, t: TermId, x: TermId, p: &Plan, top: bool) -> bool {
            if !top && p.slots.contains(&t) {
                return true;
            }
            let term = &g.cx.terms[t as usize];
            let kids = term.children();
            if kids.contains(&x) {
                let ok = match term {
                    Term::Prim(Op::Format, _) => true,
                    Term::MkRecord(_) => g.plain_store(t) && g.struct_store(t).is_some(),
                    _ => false,
                };
                if !ok {
                    return false;
                }
            }
            kids.into_iter()
                .filter(|c| *c != x)
                .all(|c| uses_ok(g, c, x, p, false))
        }
        readers
            .get(&x)
            .into_iter()
            .flatten()
            .filter(|r| **r == host || need.contains(r))
            .all(|r| uses_ok(self, *r, x, p, true))
    }

    /// `c` tests that `x` is a `T` and `a` is `x` read as a `T`, where `x` is `p + q`, `p - q`
    /// or `p * q` of two values that are `T`s: (the operation, `p`, `q`, `T`).
    fn checked_op(
        &mut self,
        c: TermId,
        a: TermId,
    ) -> Option<(&'static str, TermId, TermId, IntTy, TermId)> {
        // `lo <= x and x <= hi`
        let num = |g: &Self, t: TermId| -> Option<i128> {
            use num_traits::ToPrimitive;
            match &g.cx.terms[t as usize] {
                Term::Const(Value::Num(n)) if is_whole(n) => n.to_integer().to_i128(),
                _ => None,
            }
        };
        let le = |g: &Self, t: TermId| -> Option<(TermId, TermId)> {
            match &g.cx.terms[t as usize] {
                Term::Prim(Op::Le, v) if v.len() == 2 => Some((v[0], v[1])),
                _ => None,
            }
        };
        // (or `x <= hi` alone, for a sum or product of two unsigned numbers, which is never
        // below 0)
        let tests = match self.cx.terms[c as usize].clone() {
            Term::Select(c1, c2, f) if self.cx.term_const_bool(f) == Some(false) => vec![c1, c2],
            Term::Prim(Op::Le, _) => vec![c],
            _ => return None,
        };
        let (mut x, mut lo, mut hi) = (None, None, None);
        if tests.len() == 1 {
            lo = Some(0);
        }
        for t in tests.iter().copied() {
            let (l, r) = le(self, t)?;
            if let Some(n) = num(self, l) {
                lo = Some(n);
                x = Some(r);
            } else if let Some(n) = num(self, r) {
                hi = Some(n);
                if x.is_some_and(|y| y != l) {
                    return None;
                }
                x = Some(l);
            } else {
                return None;
            }
        }
        let (x, lo, hi) = (x?, lo?, hi?);
        // the bounds of `T`
        let ty = [IntTy::I8, IntTy::I16, IntTy::I32, IntTy::I64, IntTy::I128, IntTy::U8, IntTy::U16, IntTy::U32, IntTy::U64]
            .into_iter()
            .find(|t| int_bounds(*t) == (lo, hi))?;
        let (op, p, q) = match &self.cx.terms[x as usize] {
            Term::Prim(Op::Add, v) if v.len() == 2 => ("add", v[0], v[1]),
            Term::Prim(Op::Sub, v) if v.len() == 2 && tests.len() == 2 => ("sub", v[0], v[1]),
            Term::Prim(Op::Mul, v) if v.len() == 2 => ("mul", v[0], v[1]),
            _ => return None,
        };
        // (an operand kept wider, whose set lies within `T`'s bounds, is cast to `T`)
        let fits = |g: &mut Self, t: TermId| match g.repr(t) {
            Ok(Repr::Int(u)) => {
                let (l, h) = int_bounds(u);
                (lo <= l && h <= hi) || {
                    use num_traits::ToPrimitive;
                    let d = g.cx.term_desc[t as usize].clone();
                    matches!(g.cx.desc_iv(&d, g.span), Ok((iv, true))
                        if iv.lo.as_ref().and_then(|x| x.to_integer().to_i128()).is_some_and(|x| lo <= x)
                            && iv.hi.as_ref().and_then(|x| x.to_integer().to_i128()).is_some_and(|x| x <= hi))
                }
            }
            _ => false,
        };
        if !fits(self, p) || !fits(self, q) {
            return None;
        }
        // where `a` reads `x` as a `T` (and reads `x` no other way)
        fn find(
            g: &mut Gen,
            t: TermId,
            x: TermId,
            ty: IntTy,
            depth: usize,
        ) -> Result<Option<TermId>, ()> {
            if t == x {
                return Err(());
            }
            if depth > 12 {
                return Ok(None);
            }
            if let Term::Cast(y) = g.cx.terms[t as usize] {
                // (read as a `T`, or as a wider whole number that holds every `T`)
                let (lo, hi) = int_bounds(ty);
                let holds = |r: Repr| matches!(r, Repr::Int(u) if int_bounds(u).0 <= lo && hi <= int_bounds(u).1);
                if y == x && g.repr(t).is_ok_and(holds) {
                    return Ok(Some(t));
                }
            }
            let mut found = None;
            for k in g.cx.terms[t as usize].children() {
                if let Some(f) = find(g, k, x, ty, depth + 1)? {
                    if found.is_some_and(|o| o != f) {
                        return Err(());
                    }
                    found = Some(f);
                }
            }
            Ok(found)
        }
        let cast = find(self, a, x, ty, 0).ok()??;
        Some((op, p, q, ty, cast))
    }

    /// For a map `m` (kept by a setter, the old one in `self`, the new one a local of that
    /// name) that the values `gm` read only by looking keys up, where each key is worked out
    /// from inputs other than `port` (or from the member of a list input a loop walks): the
    /// test that one of those keys finds another value now. `None` when `gm` read `m`
    /// otherwise.
    fn key_test(
        &mut self,
        gm: &[TermId],
        m: TermId,
        port: usize,
        p: &Plan,
        host_of: &BTreeMap<TermId, TermId>,
        cx: &Ctx,
    ) -> G<Option<TokenStream>> {
        let Ok(Repr::Map(_, vr) | Repr::HashMap(_, vr)) = self.repr(m) else {
            return Ok(None);
        };
        if matches!(*vr, Repr::F64 | Repr::F32) {
            return Ok(None);
        }
        // (the loop around a key: its template and the list it walks)
        type Keys = Vec<(Option<(usize, TermId)>, TermId)>;
        fn walk(
            g: &Gen,
            t: TermId,
            m: TermId,
            ctx: Option<(usize, TermId)>,
            p: &Plan,
            host_of: &BTreeMap<TermId, TermId>,
            top: bool,
            seen: &mut BTreeSet<(TermId, Option<usize>)>,
            keys: &mut Keys,
        ) -> bool {
            if t == m {
                return false;
            }
            if !top && p.slots.contains(&t) && !host_of.contains_key(&t) {
                return true;
            }
            if !seen.insert((t, ctx.map(|c| c.0))) {
                return true;
            }
            match g.cx.terms[t as usize].clone() {
                Term::Prim(Op::Has | Op::MapAt, a) if a.len() == 2 && a[0] == m => {
                    keys.push((ctx, a[1]));
                    walk(g, a[1], m, ctx, p, host_of, false, seen, keys)
                }
                Term::Each(_, tpl, args) => {
                    // `m` given to the loop's body is followed there
                    if !args
                        .iter()
                        .filter(|a| **a != m)
                        .all(|a| walk(g, *a, m, ctx, p, host_of, false, seen, keys))
                    {
                        return false;
                    }
                    let Some(body) = g.cx.templates[tpl].body else {
                        return true;
                    };
                    // inside, `m` is the captured value it is given as
                    let cap = &g.cx.templates[tpl].captured;
                    let inner_m = args
                        .iter()
                        .skip(1)
                        .position(|a| *a == m)
                        .and_then(|j| cap.get(j).copied())
                        .unwrap_or(m);
                    let mut inner = Vec::new();
                    if !walk(
                        g,
                        body,
                        inner_m,
                        Some((tpl, args[0])),
                        p,
                        host_of,
                        false,
                        seen,
                        &mut inner,
                    ) {
                        return false;
                    }
                    // a loop inside a loop: not followed
                    if ctx.is_some() && !inner.is_empty() {
                        return false;
                    }
                    keys.extend(inner);
                    true
                }
                Term::Call(tpl, args) => {
                    let mut inner = Vec::new();
                    let ok = args
                        .iter()
                        .all(|a| walk(g, *a, m, ctx, p, host_of, false, seen, keys))
                        && g.cx.templates[tpl].body.is_none_or(|b| {
                            walk(g, b, m, None, p, host_of, false, seen, &mut inner)
                        });
                    ok && inner.is_empty()
                }
                other => other
                    .children()
                    .into_iter()
                    .all(|c| walk(g, c, m, ctx, p, host_of, false, seen, keys)),
            }
        }
        let mut keys: Keys = Vec::new();
        let mut seen = BTreeSet::new();
        for t in gm {
            if !walk(self, *t, m, None, p, host_of, true, &mut seen, &mut keys) {
                return Ok(None);
            }
        }
        // a key is worked out from inputs other than the one being set, or the member walked
        let key_ok = |g: &Gen, k: TermId, tpl: Option<usize>| -> bool {
            let mut stack = vec![k];
            while let Some(x) = stack.pop() {
                match &g.cx.terms[x as usize] {
                    Term::Port(j) if *j == port => return false,
                    Term::Param(tp, _) if Some(*tp) != tpl => return false,
                    Term::Each(..) | Term::Call(..) | Term::Extern(..) => return false,
                    _ if p.slots.contains(&x) => return false,
                    t => stack.extend(t.children()),
                }
            }
            true
        };
        let n = self.names.slot_names[&m].clone();
        let mut tests = Vec::new();
        let mut seen_tests = BTreeSet::new();
        for (ctx, k) in keys {
            if !key_ok(self, k, ctx.map(|c| c.0)) {
                return Ok(None);
            }
            let test = match ctx {
                None => {
                    let ke = self.expr_ref(k, cx)?;
                    quote!(self.#n.get(#ke) != #n.get(#ke))
                }
                Some((tpl, coll)) => {
                    // the list a loop walks: an input other than this one, kept by a store
                    let ok_coll =
                        matches!(self.cx.terms[coll as usize], Term::Port(j) if j != port);
                    if !ok_coll || !self.tpls.ref_tpls.contains(&tpl) {
                        return Ok(None);
                    }
                    let ce = self.expr_ref(coll, cx)?;
                    let cr = self.repr(coll)?;
                    let walk = if self.list_elem_repr(&cr).is_some() {
                        quote!((#ce).as_slice().iter())
                    } else {
                        quote!((#ce).iter())
                    };
                    let params = self.cx.templates[tpl].params.clone();
                    let pi = params.len() - 1;
                    let er = diag(self.cx.repr_of(&params[pi], self.span))?;
                    let pn = format_ident!("p{}", pi);
                    let tcx = Ctx {
                        plan: cx.plan,
                        tpl: Some(tpl),
                        leaves: &[],
                        ports: cx.ports,
                        locals: false,
                    };
                    let ke = self.expr_ref(k, &tcx)?;
                    let bind = if self.is_copy(&er) {
                        quote!(&#pn)
                    } else {
                        quote!(#pn)
                    };
                    quote!(#walk.any(|#bind| self.#n.get(#ke) != #n.get(#ke)))
                }
            };
            if seen_tests.insert(test.to_string()) {
                tests.push(test);
            }
        }
        if tests.is_empty() {
            return Ok(Some(quote!(false)));
        }
        Ok(Some(quote!((#(#tests)||*))))
    }

    /// A list of pairs walked where it is kept: the list itself, or the list a loop that
    /// copies it member by member walks, whether it is moved out, and whether the walk knows
    /// its length (`ExactSizeIterator`). `None` when it is made otherwise.
    fn pairs_walk(&mut self, t: TermId, may_own: bool, cx: &Ctx) -> G<Option<(TokenStream, bool, bool)>> {
        let mut src = t;
        if let Term::Each(EachKind::Map, tpl, args) = self.cx.terms[t as usize].clone() {
            if args.len() == 1 && self.tpl_is_identity(tpl) {
                src = args[0];
            }
        }
        let sr = self.repr(src)?;
        // an input the `fn` owns: its members moved out
        if let Term::Port(i) = self.cx.terms[src as usize] {
            if may_own && cx.locals && cx.tpl.is_none() && self.default_list_repr(&sr) {
                self.locals.walked_ports.insert(i);
                if self.locals.moved_ports.contains(&i) {
                    let xe = self.port_place(i, cx);
                    return Ok(Some((quote!(#xe.into_vec().into_iter()), true, true)));
                }
            }
        }
        let xe = self.expr_ref(src, cx)?;
        Ok(match &sr {
            Repr::Vector(_) => Some((quote!((#xe).iter()), false, false)),
            Repr::Extern(_) if self.default_list_repr(&sr) => {
                Some((quote!((#xe).as_slice().iter()), false, true))
            }
            _ => None,
        })
    }

    /// Whether a value is a text with characters replaced (or a choice of two such texts)
    /// that is only written into `format`s: replaced as it is written, never made.
    pub(crate) fn displayed_only(&mut self, t: TermId, readers: &BTreeMap<TermId, Vec<TermId>>) -> bool {
        let shape = self.replace_chain(t).is_some()
            || matches!(self.cx.terms[t as usize], Term::Select(c, a, b)
                if self.alt_test(c).is_none()
                    && self.replace_chain(a).is_some()
                    && self.replace_chain(b).is_some());
        shape
            && self.repr(t).is_ok_and(|r| r == Repr::Str)
            && readers.get(&t).is_some_and(|rs| {
                !rs.is_empty()
                    && rs.iter().all(|r| {
                        matches!(&self.cx.terms[*r as usize], Term::Prim(Op::Format, a) if a[0] != t)
                    })
            })
    }

    /// Whether a text never has `c` in it: a known text without it, a choice of such texts,
    /// a text with `c` replaced by texts without it (and nothing after putting it back), or
    /// a `format` of such texts.
    fn excludes(&self, t: TermId, c: char, depth: usize) -> bool {
        if depth > 32 {
            return false;
        }
        if let Some((_, pairs)) = self.replace_chain(t) {
            if let Some(i) = pairs.iter().position(|(x, _)| *x == c) {
                return pairs[i..].iter().all(|(_, w)| !w.contains(c));
            }
        }
        match &self.cx.terms[t as usize] {
            Term::Const(Value::Str(s)) => !s.contains(c),
            Term::Select(_, a, b) => {
                self.excludes(*a, c, depth + 1) && self.excludes(*b, c, depth + 1)
            }
            Term::Cast(x) => self.excludes(*x, c, depth + 1),
            Term::Prim(Op::Format, a) => {
                matches!(&self.cx.terms[a[0] as usize], Term::Const(Value::Str(s)) if !s.contains(c))
                    && a[1..].iter().all(|h| self.excludes(*h, c, depth + 1))
            }
            _ => false,
        }
    }

    /// Whether a `format` of texts is told apart by its parts: from the whole, each part can
    /// be read back, so it changes exactly when a part does. The last part is what is left
    /// before the known text after it; each other part is itself a `format` whose holes
    /// never hold some character its own text has, the last of which comes after its last
    /// hole: the part ends a known length after its last such character.
    fn keeps_parts_apart(&mut self, t: TermId) -> bool {
        let Term::Prim(Op::Format, a) = self.cx.terms[t as usize].clone() else {
            return false;
        };
        let Term::Const(Value::Str(text)) = self.cx.terms[a[0] as usize].clone() else {
            return false;
        };
        let (text, holes) = self.refold_format(&text, &a[1..], &a);
        let (_, specs) = format_split(&text);
        if holes.is_empty() || specs.iter().any(|s| s != "{}") {
            return false;
        }
        holes[..holes.len() - 1].iter().all(|h| {
            if self.repr(*h).ok() != Some(Repr::Str) {
                return false;
            }
            let Term::Prim(Op::Format, b) = &self.cx.terms[*h as usize] else {
                return false;
            };
            let Term::Const(Value::Str(t2)) = &self.cx.terms[b[0] as usize] else {
                return false;
            };
            let (pieces, specs) = format_split(t2);
            if specs.iter().any(|s| s != "{}") {
                return false;
            }
            let last = pieces.last().cloned().unwrap_or_default();
            last.chars()
                .any(|c| c != '{' && c != '}' && b[1..].iter().all(|x| self.excludes(*x, c, 0)))
        })
    }

    /// Whether a loop's body gives back the member it is given (`[a, b]` for `[a, b]`).
    fn tpl_is_identity(&self, tpl: usize) -> bool {
        let t = &self.cx.templates[tpl];
        let Some(body) = t.body else { return false };
        let last = t.params.len() - 1;
        let is_param = |x: TermId| matches!(self.cx.terms[x as usize], Term::Param(p, i) if p == tpl && i == last);
        if is_param(body) {
            return true;
        }
        let Term::MkRecord(es) = &self.cx.terms[body as usize] else {
            return false;
        };
        let Desc::VecT(items, _) = &*t.params[last] else {
            return false;
        };
        es.len() == items.len()
            && es.iter().enumerate().all(|(i, (k, e))| {
                k.as_num()
                    .is_some_and(|n| n == &Rat::from_integer(i.into()))
                    && matches!(&self.cx.terms[*e as usize],
                        Term::Field(x, f) if is_param(*x)
                            && f.as_num().is_some_and(|n| n == &Rat::from_integer(i.into())))
            })
    }

    /// Whether no float is among these values (then `Eq` and `Hash` may be derived).
    pub(crate) fn no_float(&mut self, r: &Repr, depth: usize) -> bool {
        if depth > 8 {
            return false;
        }
        match r {
            Repr::F64 | Repr::F32 => false,
            Repr::Int(_) | Repr::Ratio(_) | Repr::BigRatio | Repr::Bool | Repr::Str | Repr::Unit(_) => true,
            Repr::Tuple(rs) => rs.iter().all(|x| self.no_float(x, depth + 1)),
            Repr::Vector(e) | Repr::Array(e, _) => self.no_float(e, depth + 1),
            Repr::Map(..) | Repr::HashMap(..) => false,
            Repr::Extern(id) => {
                let Some(info) = self.stores.get(id).cloned() else {
                    return false;
                };
                match &info.kind {
                    book::InfoKind::List(d) => self.cx.repr_of(d, self.span).is_ok_and(|e| {
                        let p = self.cx.extern_tys[*id].tokens.to_string();
                        p.contains("VecList") && self.no_float(&e, depth + 1)
                    }),
                    book::InfoKind::Struct(fs) if info.plain => fs.iter().all(|(n, st)| match st {
                        Some(i) => self.no_float(&Repr::Extern(*i), depth + 1),
                        None => info.field_descs.get(n).is_some_and(|d| {
                            self.cx
                                .repr_of(d, self.span)
                                .is_ok_and(|fr| self.no_float(&fr, depth + 1))
                        }),
                    }),
                    book::InfoKind::Enum(alts) if info.plain => alts
                        .iter()
                        .all(|(_, i)| self.no_float(&Repr::Extern(*i), depth + 1)),
                    book::InfoKind::Choice(vs, _) => vs.iter().all(|(_, d)| {
                        self.cx
                            .repr_of(d, self.span)
                            .is_ok_and(|r| self.no_float(&r, depth + 1))
                    }),
                    _ => false,
                }
            }
        }
    }

    /// Whether the Rust type of these values has a `Default` (numbers, Bools, texts, the
    /// library's lists and maps, and a plain struct of such): then a struct of them derives it.
    pub(crate) fn has_default(&mut self, r: &Repr, depth: usize) -> bool {
        if depth > 8 {
            return false;
        }
        match r {
            Repr::Int(_) | Repr::Ratio(_) | Repr::BigRatio | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Str => true,
            Repr::Vector(_) | Repr::Map(..) | Repr::HashMap(..) => true,
            Repr::Tuple(rs) => rs.len() <= 12 && rs.iter().all(|x| self.has_default(x, depth + 1)),
            Repr::Array(e, n) => *n <= 32 && self.has_default(e, depth + 1),
            Repr::Extern(id) => {
                let Some(info) = self.stores.get(id).cloned() else {
                    return false;
                };
                match &info.kind {
                    book::InfoKind::List(_) => {
                        let p = self.cx.extern_tys[*id].tokens.to_string().replace(' ', "");
                        p.starts_with("graph_std::") || p.starts_with("::graph_std::")
                    }
                    book::InfoKind::Option(_) => true,
                    book::InfoKind::Struct(_) if info.plain => info
                        .field_descs
                        .values()
                        .cloned()
                        .collect::<Vec<_>>()
                        .iter()
                        .all(|d| {
                            let Ok(fr) = self.cx.repr_of(d, self.span) else { return false };
                            // (round 5) and the default is in the field's set: `qty: Int32: >=
                            // 1` has no 0, so a struct of it has no `Default`
                            let zero_in = match fr {
                                Repr::Int(_) | Repr::Ratio(_) | Repr::BigRatio => {
                                    self.cx.desc_iv(d, self.span).map_or(true, |(iv, _)| {
                                        let z = graph_compiler::value::rat(0);
                                        iv.lo.as_ref().is_none_or(|l| *l <= z) && iv.hi.as_ref().is_none_or(|h| *h >= z)
                                    })
                                }
                                _ => true,
                            };
                            zero_in && self.has_default(&fr, depth + 1)
                        }),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// The maps made from pairs that are only ever looked up in, by key (in the struct, or
    /// in a loop's body that is given them and does not recurse): kept as Rust's `HashMap`,
    /// built once, never walked in order. `roots` are what the program gives Rust (never one
    /// of them: Rust sees the set's own form).
    fn choose_hash_maps(&mut self, roots: &BTreeSet<TermId>, given: &[GraphExport]) {
        let n = self.cx.terms.len();
        // the terms anything reads: the outputs and the templates' bodies, and what they
        // read (a value the program names but nothing reads, `menu.at` read only through
        // `match`, is not a use of the map)
        let mut live = vec![false; n];
        let mut stack: Vec<TermId> = roots.iter().copied().collect();
        stack.extend(self.cx.templates.iter().filter_map(|t| t.body));
        while let Some(t) = stack.pop() {
            if std::mem::replace(&mut live[t as usize], true) {
                continue;
            }
            stack.extend(self.cx.terms[t as usize].children());
        }
        let mut parents: Vec<Vec<TermId>> = vec![Vec::new(); n];
        for i in 0..n {
            if !live[i] {
                continue;
            }
            for c in self.cx.terms[i].children() {
                parents[c as usize].push(i as TermId);
            }
        }
        // a value of a map, and the values inside loops it is given as
        fn only_looked_up(
            g: &Gen,
            t: TermId,
            parents: &[Vec<TermId>],
            roots: &BTreeSet<TermId>,
            out: &mut Vec<TermId>,
        ) -> bool {
            if roots.contains(&t) || out.contains(&t) {
                return !roots.contains(&t);
            }
            out.push(t);
            parents[t as usize]
                .iter()
                .all(|p| match &g.cx.terms[*p as usize] {
                    Term::Prim(Op::Has | Op::MapAt, a) => a.len() == 2 && a[0] == t && a[1] != t,
                    Term::Each(_, tpl, args) if args[0] != t && !g.tpl_recurses(*tpl) => {
                        let cap = &g.cx.templates[*tpl].captured;
                        args.iter()
                            .skip(1)
                            .enumerate()
                            .filter(|(_, a)| **a == t)
                            .all(|(j, _)| {
                                cap.get(j)
                                    .is_some_and(|c| only_looked_up(g, *c, parents, roots, out))
                            })
                    }
                    _ => false,
                })
        }
        for i in 0..n {
            let t = i as TermId;
            if !matches!(
                self.cx.terms[i],
                Term::Prim(Op::List(graph_compiler::value::ListOp::ToMap), _)
            ) {
                continue;
            }
            let mut found = Vec::new();
            if only_looked_up(self, t, &parents, roots, &mut found) {
                self.maps.hash_maps.extend(found);
            }
        }
        // (codegen loop 6, README "Conventions" 5) a map Rust gives that the program only
        // looks up in, wherever it is read (the struct, a loop it is given to, a test of the
        // struct's conditions or of its set): Rust's `HashMap`, for every value of its set
        let mut hash: BTreeMap<Rc<graph_compiler::value::Desc>, bool> = BTreeMap::new();
        for ge in given {
            for (i, port) in ge.ports.iter().enumerate() {
                if !matches!(self.cx.repr_of(&port.ty, ge.span), Ok(Repr::Map(..))) {
                    continue;
                }
                // the tests that are given this input, and as which parameter
                let given_as: Vec<(usize, usize)> = ge
                    .checks
                    .iter()
                    .flat_map(|(tpl, ps, _)| ps.iter().enumerate().filter(|(_, p)| **p == i).map(|(j, _)| (*tpl, j)).collect::<Vec<_>>())
                    .chain(ge.doors.iter().filter(|d| d.0 == i).map(|d| (d.1, 0)))
                    .collect();
                let reads: Vec<TermId> = (0..n)
                    .filter(|k| match &self.cx.terms[*k] {
                        Term::Port(j) => *j == i && *self.cx.term_desc[*k] == *port.ty,
                        Term::Param(tpl, j) => given_as.contains(&(*tpl, *j)),
                        _ => false,
                    })
                    .map(|k| k as TermId)
                    .collect();
                let looked_up = reads.iter().all(|t| {
                    let mut found = Vec::new();
                    only_looked_up(self, *t, &parents, roots, &mut found)
                });
                let all = hash.entry(port.ty.clone()).or_insert(true);
                *all &= looked_up;
            }
        }
        // (and no value of the set made by the program is walked)
        for (d, all) in hash {
            let made_walked = (0..n).any(|k| {
                live[k]
                    && *self.cx.term_desc[k] == *d
                    && matches!(self.cx.terms[k], Term::Prim(Op::List(graph_compiler::value::ListOp::ToMap), _))
                    && !self.maps.hash_maps.contains(&(k as TermId))
            });
            if all && !made_walked {
                self.cx.hash_map_descs.insert(d);
            }
        }
        self.fold_unique_flags(&parents, roots);
        self.choose_option_maps(&live, roots);
        self.maps.live = live;
    }

    /// A map (`HashMap`, not cleared) read only on the side of a choice where its pairs give
    /// no name two values (`match ({ self[k for [k, v] in xs]: v }) { NotUnique => a, m => … m … }`):
    /// the map and that test are one value, made in one pass, `None` when a name comes with
    /// two values (`option_maps`).
    fn choose_option_maps(&mut self, live: &[bool], roots: &BTreeSet<TermId>) {
        use graph_compiler::value::ListOp as L;
        let n = self.cx.terms.len();
        for i in 0..n {
            let Term::Prim(Op::List(L::ToMap), a) = self.cx.terms[i].clone() else {
                continue;
            };
            let m = i as TermId;
            if !live[i] || !self.maps.hash_maps.contains(&m) || self.maps.cleared_maps.contains(&m) {
                continue;
            }
            let Some(u) = (0..n).find(|u| {
                live[*u] && matches!(&self.cx.terms[*u], Term::Prim(Op::List(L::UniqueKeys), b) if *b == a)
            }) else {
                continue;
            };
            let u = u as TermId;
            // every way to the map from what is read passes through the side of a choice on
            // `u` where `u` holds
            self.maps.option_maps.insert(m, u);
            self.maps.option_live.insert(m);
            let mut seen = vec![false; n];
            let mut stack: Vec<TermId> = roots.iter().copied().collect();
            stack.extend(self.cx.templates.iter().filter_map(|t| t.body));
            let mut reached = false;
            while let Some(t) = stack.pop() {
                if t == m {
                    reached = true;
                    break;
                }
                if std::mem::replace(&mut seen[t as usize], true) {
                    continue;
                }
                if let Term::Select(c, x, y) = self.cx.terms[t as usize] {
                    if let Some((gm, unique_is_a)) = self.option_guard(c) {
                        if gm == m {
                            stack.push(c);
                            stack.push(if unique_is_a { y } else { x });
                            continue;
                        }
                    }
                }
                stack.extend(self.cx.terms[t as usize].children());
            }
            self.maps.option_live.remove(&m);
            if reached {
                self.maps.option_maps.remove(&m);
            }
        }
    }

    /// `match ({ self[k for [k, v] in xs]: v }) { NotUnique => {}, m => m }` is written as a flag
    /// (`not unique`) and a map, each lookup asking `flag or not m has k`. When every use of
    /// the flag is such a test, the map is made empty when a name comes with two values, and
    /// the flag is not worked out: one value, one lookup.
    fn fold_unique_flags(&mut self, parents: &[Vec<TermId>], roots: &BTreeSet<TermId>) {
        use graph_compiler::value::ListOp as L;
        let n = self.cx.terms.len();
        let is_not = |g: &Gen, t: TermId, x: TermId| {
            matches!(g.cx.terms[t as usize], Term::Select(c, f, tr)
                if c == x && g.cx.term_const_bool(f) == Some(false)
                    && g.cx.term_const_bool(tr) == Some(true))
        };
        // every use of `f` is `f or not (m has k)`, here or in a loop given both
        fn uses_ok(
            g: &Gen,
            f: TermId,
            m: TermId,
            parents: &[Vec<TermId>],
            roots: &BTreeSet<TermId>,
            is_not: &dyn Fn(&Gen, TermId, TermId) -> bool,
            out: &mut Vec<TermId>,
        ) -> bool {
            if roots.contains(&f) {
                return false;
            }
            if out.contains(&f) {
                return true;
            }
            out.push(f);
            parents[f as usize].iter().all(|p| match g.cx.terms[*p as usize].clone() {
                Term::Select(c, t, x) if c == f && g.cx.term_const_bool(t) == Some(true) => {
                    matches!(g.cx.terms[x as usize], Term::Select(h, _, _)
                        if is_not(g, x, h)
                            && matches!(&g.cx.terms[h as usize], Term::Prim(Op::Has, a) if a[0] == m))
                }
                Term::Each(_, tpl, args) if args[0] != f => {
                    let cap = &g.cx.templates[tpl].captured;
                    let (Some(jf), Some(jm)) = (
                        args.iter().skip(1).position(|a| *a == f),
                        args.iter().skip(1).position(|a| *a == m),
                    ) else {
                        return false;
                    };
                    match (cap.get(jf), cap.get(jm)) {
                        (Some(cf), Some(cm)) => {
                            uses_ok(g, *cf, *cm, parents, roots, is_not, out)
                        }
                        _ => false,
                    }
                }
                _ => false,
            })
        }
        for i in 0..n {
            let Term::Prim(Op::List(L::ToMap), a) = self.cx.terms[i].clone() else {
                continue;
            };
            let m = i as TermId;
            if !self.maps.hash_maps.contains(&m) {
                continue;
            }
            // the flag of the same pairs
            for u in 0..n {
                if !matches!(&self.cx.terms[u], Term::Prim(Op::List(L::UniqueKeys), b) if *b == a) {
                    continue;
                }
                for f in parents[u].clone() {
                    if !is_not(self, f, u as TermId) {
                        continue;
                    }
                    let mut fs = Vec::new();
                    if uses_ok(self, f, m, parents, roots, &is_not, &mut fs) {
                        self.refuse.false_terms.extend(fs);
                        self.maps.cleared_maps.insert(m);
                    }
                }
            }
        }
    }

    /// The values a value reads (as `plan` says), but a `format` that writes an output that
    /// is a `format` reads that output, not its parts.
    fn slot_reads(&self, t: TermId, p: &Plan) -> Vec<TermId> {
        let Term::Prim(Op::Format, a) = &self.cx.terms[t as usize] else {
            return p.reads_slots[&t].iter().copied().collect();
        };
        let Term::Const(Value::Str(text)) = &self.cx.terms[a[0] as usize] else {
            return p.reads_slots[&t].iter().copied().collect();
        };
        let (_, holes) = self.refold_format(text, &a[1..], a);
        if holes == a[1..] {
            return p.reads_slots[&t].iter().copied().collect();
        }
        let mut out = BTreeSet::new();
        let mut stack = holes;
        let mut seen = BTreeSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            if p.slots.contains(&x) {
                out.insert(x);
                continue;
            }
            stack.extend(self.cx.terms[x as usize].children());
        }
        out.into_iter().collect()
    }

    /// A join of the texts a loop makes, written into one text as each is made, between a
    /// text before and one after (a `format` around the join).
    fn fused_join(&mut self, a: &[TermId], cx: &Ctx, pre: &str, post: &str) -> G<TokenStream> {
        let (start, first) = match (&self.texts.text_capacity, pre.is_empty()) {
            (Some(c), true) => (quote!(::std::string::String::with_capacity(#c)), quote!()),
            (Some(c), false) => (
                quote!(::std::string::String::with_capacity(#c)),
                quote!(__text.push_str(#pre);),
            ),
            (None, true) => (quote!(::std::string::String::new()), quote!()),
            (None, false) => (quote!(::std::string::String::from(#pre)), quote!()),
        };
        let end = if post.is_empty() {
            quote!()
        } else {
            quote!(__text.push_str(#post);)
        };
        let Term::Each(_, tpl, eargs) = self.cx.terms[a[0] as usize].clone() else {
            unreachable!()
        };
        let (coll_owned, coll, caps, call, _, body_r) = self.each_parts(tpl, &eargs, cx)?;
        if body_r != Repr::Str {
            return bug("a join of texts that are not texts");
        }
        let sep = match &self.cx.terms[a[1] as usize] {
            Term::Const(Value::Str(k)) if k.is_empty() => None,
            Term::Const(Value::Str(k)) => {
                let k: &str = k;
                Some(quote!(#k))
            }
            _ => Some(self.expr_ref(a[1], cx)?),
        };
        // a body written by `format` writes onto the text itself
        let write = match self
            .tpls
            .into_tpls
            .contains(&tpl)
            .then(|| into_call(&call))
            .flatten()
        {
            Some(c) => quote!(#c;),
            None => quote!(__text.push_str(&#call);),
        };
        let each = match sep {
            None => quote!(for __x in __coll.iter() {
                #write
            }),
            Some(sep) => quote!(for (__i, __x) in __coll.iter().enumerate() {
                if __i > 0 {
                    __text.push_str(#sep);
                }
                #write
            }),
        };
        Ok(quote!({
            #coll_owned
            let __coll = #coll;
            #(#caps)*
            let mut __text = #start;
            #first
            #each
            #end
            __text
        }))
    }

    /// A `format` that holds, word for word, the text and holes of an output that is a
    /// `format` itself (the compiler joins a hole written by `format` into the one around
    /// it): that output in one hole instead.
    fn refold_format(&self, text: &str, holes: &[TermId], me: &[TermId]) -> (String, Vec<TermId>) {
        let (mut ps, mut ss) = format_split(text);
        let mut hs: Vec<TermId> = holes.to_vec();
        let mut outs: Vec<TermId> = self.texts.out_formats.iter().copied().collect();
        // the longest first
        outs.sort_by_key(|o| std::cmp::Reverse(self.cx.terms[*o as usize].children().len()));
        for o in outs {
            let Term::Prim(Op::Format, b) = &self.cx.terms[o as usize] else {
                continue;
            };
            if b.as_slice() == me {
                continue;
            }
            let Term::Const(Value::Str(t2)) = &self.cx.terms[b[0] as usize] else {
                continue;
            };
            let (qs, qspecs) = format_split(t2);
            let h2 = &b[1..];
            let k = h2.len();
            if k == 0 || k > hs.len() {
                continue;
            }
            let mut j = 0;
            while j + k <= hs.len() {
                let fits = hs[j..j + k] == *h2
                    && ss[j..j + k] == qspecs[..]
                    && ps[j].ends_with(&qs[0])
                    && (1..k).all(|i| ps[j + i] == qs[i])
                    && ps[j + k].starts_with(&qs[k]);
                if !fits {
                    j += 1;
                    continue;
                }
                let before = ps[j][..ps[j].len() - qs[0].len()].to_string();
                let after = ps[j + k][qs[k].len()..].to_string();
                ps.splice(j..=j + k, [before, after]);
                ss.splice(j..j + k, ["{}".to_string()]);
                hs.splice(j..j + k, [o]);
                j += 1;
            }
        }
        let mut out = String::new();
        for (i, p) in ps.iter().enumerate() {
            out.push_str(p);
            if let Some(sp) = ss.get(i) {
                out.push_str(sp);
            }
        }
        (out, hs)
    }

    /// Whether working out `r` reads the value `x` once: `x` is named once in its work (up to
    /// the values it reads), and not inside a loop or a template.
    fn reads_once(&self, r: TermId, x: TermId, p: &Plan) -> bool {
        fn count(g: &Gen, t: TermId, x: TermId, p: &Plan, top: bool) -> Option<usize> {
            if t == x {
                return Some(1);
            }
            if !top && p.slots.contains(&t) {
                return Some(0);
            }
            let term = &g.cx.terms[t as usize];
            let n = term
                .children()
                .into_iter()
                .map(|c| count(g, c, x, p, false))
                .sum::<Option<usize>>()?;
            if n > 0 && matches!(term, Term::Call(..) | Term::Each(..) | Term::Extern(..)) {
                return None;
            }
            Some(n)
        }
        count(self, r, x, p, true) == Some(1)
    }

    /// Whether a value's own work (up to the values it reads) is a few operations: no list
    /// walked, no template, no Rust function.
    fn is_cheap(&self, t: TermId, p: &Plan) -> bool {
        // (codegen loop 6) a walk of a list its set keeps short is no loop to keep a value of
        // (`lazy::constant_time` weighs its body)
        let short = |x: TermId| match &self.cx.terms[x as usize] {
            Term::Each(EachKind::Map | EachKind::Filter | EachKind::All, _, a)
            | Term::Prim(Op::List(graph_compiler::value::ListOp::Sum | graph_compiler::value::ListOp::Contains), a) => {
                a.first().and_then(|l| lazy::list_len_max(self, *l)).is_some_and(|n| n <= lazy::SHORT_WALK)
            }
            _ => false,
        };
        if short(t) {
            return true;
        }
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = self.cx.terms[t as usize].children();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) || p.slots.contains(&x) {
                continue;
            }
            if short(x) {
                stack.extend(self.cx.terms[x as usize].children());
                continue;
            }
            if matches!(
                self.cx.terms[x as usize],
                Term::Call(..)
                    | Term::Each(..)
                    | Term::Extern(..)
                    | Term::Prim(Op::List(_), _)
                    | Term::Prim(Op::Text(_), _)
            ) {
                return false;
            }
            stack.extend(self.cx.terms[x as usize].children());
        }
        !matches!(
            self.cx.terms[t as usize],
            Term::Call(..)
                | Term::Each(..)
                | Term::Extern(..)
                | Term::Prim(Op::List(_), _)
                | Term::Prim(Op::Text(_), _)
        )
    }

    /// Whether working out these values walks a list (a `for`): then each value keeps a flag
    /// of its own, so a change reaches only what reads it.
    fn has_loops(&self, roots: &[TermId]) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = roots.to_vec();
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            if matches!(self.cx.terms[t as usize], Term::Call(..) | Term::Each(..)) {
                return true;
            }
            stack.extend(self.cx.terms[t as usize].children());
        }
        false
    }

    /// Whether working out these values instantiates templates (and so needs the memo).
    fn uses_templates(&self, roots: &[TermId]) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = roots.to_vec();
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            match &self.cx.terms[t as usize] {
                Term::Call(..) => return true,
                Term::Each(_, tpl, _) if self.tpl_recurses(*tpl) => return true,
                _ => {}
            }
            stack.extend(self.cx.terms[t as usize].children());
        }
        false
    }

    /// The templates the steps from `roots` ask for their own answers (`Term::Call`), each
    /// with how its answers are kept, when every one can be written as a `fn` that recurses
    /// with its table (`answerable`) and no walk recurses; else `None` (the struct is then
    /// settled, `graph_pass`).
    fn answered_calls(&mut self, roots: &[TermId]) -> Option<BTreeMap<usize, graph_compiler::Answers>> {
        let mut out = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = roots.to_vec();
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            match self.cx.terms[t as usize].clone() {
                Term::Call(tpl, _) => {
                    let keep = self.answerable(tpl)?;
                    out.insert(tpl, keep);
                }
                Term::Each(_, tpl, _) if self.tpl_recurses(tpl) => return None,
                _ => {}
            }
            stack.extend(self.cx.terms[t as usize].children());
        }
        Some(out)
    }

    /// How the answers of a template that asks for its own are kept, when it can be written
    /// as a `fn` that recurses, as a Rust programmer writes one: it asks for no other
    /// template's answers, walks nothing that does, reads nothing from around it, and its
    /// givens are numbers or Bools (a table's key is `Copy`, `Hash` and `Eq`), or, for a fold
    /// over a list's tails (which keeps no table), a list of such members.
    fn answerable(&mut self, tpl: usize) -> Option<graph_compiler::Answers> {
        let keep = self.cx.answers.get(&tpl)?.2;
        if !self.cx.templates[tpl].captured.is_empty() {
            return None;
        }
        // (a fold over a list's tails keeps no table: its key is the list, lent as a slice)
        let folded = matches!(keep, graph_compiler::Answers::Folded { .. });
        for d in self.cx.templates[tpl].params.clone() {
            let r = self.cx.repr_of(&d, self.span).ok()?;
            let list = folded && matches!(&r, Repr::Vector(e) if self.is_copy(e));
            if !matches!(r, Repr::Int(_) | Repr::Bool) && !list {
                return None;
            }
        }
        let r = self.cx.repr_of(&self.cx.templates[tpl].result.clone(), self.span).ok()?;
        if !self.is_copy(&r) {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = self.cx.templates[tpl].body.into_iter().collect();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            match &self.cx.terms[x as usize] {
                Term::Call(y, _) if *y != tpl => return None,
                Term::Each(_, y, _) if self.tpl_recurses(*y) => return None,
                Term::Extern(..) => return None,
                _ => {}
            }
            stack.extend(self.cx.terms[x as usize].children());
        }
        Some(keep)
    }

    /// Whether every chain of asks a template makes of its own answers ends, seen from its
    /// givens: some given that is a whole number (whose Rust type has a least and a greatest
    /// value) is, at every ask, the given less a positive number, or at every ask the given and
    /// a positive number, so no chain is longer than the type has values and no ask comes back
    /// to givens being worked out (book, "Not built yet": seeing that a struct that combines
    /// with itself ends); or a list that is, at every ask, its rest.
    pub(crate) fn asks_end(&mut self, tpl: usize) -> bool {
        let params = self.cx.templates[tpl].params.clone();
        let mut asks: Vec<Vec<TermId>> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = self.cx.templates[tpl].body.into_iter().collect();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            if let Term::Call(y, args) = &self.cx.terms[x as usize] {
                if *y == tpl {
                    asks.push(args.clone());
                }
            }
            stack.extend(self.cx.terms[x as usize].children());
        }
        (0..params.len()).any(|j| {
            // (a list asked again at its tails only, `rest` or `xs[2..]`: shorter at every
            // ask, so no chain is longer than the list)
            if matches!(self.cx.repr_of(&params[j], self.span), Ok(Repr::Vector(_))) {
                return !asks.is_empty() && asks.iter().all(|a| a.get(j).is_some_and(|&t| self.cx.asked_back(tpl, t).is_some() && j == 0));
            }
            if !matches!(self.cx.repr_of(&params[j], self.span), Ok(Repr::Int(_))) {
                return false;
            }
            let steps: Vec<Option<bool>> = asks.iter().map(|a| a.get(j).and_then(|&t| self.given_step(tpl, j, t))).collect();
            steps.iter().all(|s| *s == Some(false)) || steps.iter().all(|s| *s == Some(true))
        })
    }

    /// Term `t` as given `j` of template `tpl` moved by a number known when compiling:
    /// `Some(false)` when it is less (`n - 2`), `Some(true)` when more (`n + 1`).
    fn given_step(&self, tpl: usize, j: usize, t: TermId) -> Option<bool> {
        let strip = |mut t: TermId| {
            while let Term::Cast(x) = &self.cx.terms[t as usize] {
                t = *x;
            }
            t
        };
        let given = |t: TermId| matches!(self.cx.terms[strip(t) as usize], Term::Param(x, k) if x == tpl && k == j);
        let number = |t: TermId| match &self.cx.terms[strip(t) as usize] {
            Term::Const(Value::Num(r)) if !num_traits::Zero::is_zero(&**r) => Some(r.is_positive()),
            _ => None,
        };
        match &self.cx.terms[strip(t) as usize] {
            Term::Prim(Op::Sub, a) if a.len() == 2 && given(a[0]) => number(a[1]).map(|up| !up),
            Term::Prim(Op::Add, a) if a.len() == 2 && given(a[0]) => number(a[1]),
            Term::Prim(Op::Add, a) if a.len() == 2 && given(a[1]) => number(a[0]),
            _ => None,
        }
    }

    /// Whether `a` and `b` (places holding a `T`) are different values.
    fn differs_tokens(&mut self, r: &Repr, a: TokenStream, b: TokenStream) -> G<TokenStream> {
        Ok(match r {
            Repr::F64 | Repr::F32 => quote!(#a.to_bits() != #b.to_bits()),
            Repr::Tuple(_) | Repr::Array(..) | Repr::Extern(_)
                if !matches!(r, Repr::Extern(_)) || self.is_copy(r) =>
            {
                let f = self.same_fn(r)?;
                quote!(!#f(&#a, &#b))
            }
            _ => quote!(#a != #b),
        })
    }

    /// Whether `a` and `b` (places holding a `T`) are the same value: floats by their bits,
    /// lists and maps by their identities, everything else by `==`.
    fn same_tokens(&mut self, r: &Repr, a: TokenStream, b: TokenStream) -> G<TokenStream> {
        Ok(match r {
            Repr::F64 | Repr::F32 => quote!(#a.to_bits() == #b.to_bits()),
            Repr::Tuple(_) | Repr::Array(..) | Repr::Extern(_)
                if !matches!(r, Repr::Extern(_)) || self.is_copy(r) =>
            {
                let f = self.same_fn(r)?;
                quote!(#f(&#a, &#b))
            }
            _ => quote!(#a == #b),
        })
    }

    /// Whether settling can stop: a `trap`, or run-time recursion (which traps if it does
    /// not terminate), anywhere in the residual program.
    /// A test that a whole number is in a range of known bounds (`lo <= x`, `x < hi`, and
    /// both): the number's term and the bounds, inclusive, within its Rust type.
    /// `x == "a"`, `x == "b"`, … chosen one after another on one text `x`, two tests or more:
    /// the text, each text with its value, and the value when none is.
    /// `c` as the test of a map made in one pass whose pairs give no name two values
    /// (`option_live`): the map, and whether the side taken when `c` holds is the one where
    /// the map is made.
    fn option_guard(&self, c: TermId) -> Option<(TermId, bool)> {
        let (u, unique_is_a) = match self.cx.terms[c as usize] {
            Term::Select(u, f, t)
                if self.cx.term_const_bool(f) == Some(false) && self.cx.term_const_bool(t) == Some(true) =>
            {
                (u, false)
            }
            _ => (c, true),
        };
        let m = self.maps.option_maps.iter().find(|(m, x)| **x == u && self.maps.option_live.contains(m))?.0;
        Some((*m, unique_is_a))
    }

    /// `t` as the length of a list plus a known number (`xs.len - 1`): the list and the
    /// number.
    fn len_offset(&self, t: TermId) -> Option<(TermId, i128)> {
        use num_traits::ToPrimitive;
        let num = |t: TermId| match &self.cx.terms[t as usize] {
            Term::Const(Value::Num(n)) if is_whole(n) => n.to_integer().to_i128(),
            _ => None,
        };
        match &self.cx.terms[t as usize] {
            Term::Prim(Op::Len, a) if a.len() == 1 => Some((a[0], 0)),
            Term::Cast(x) => self.len_offset(*x),
            Term::Prim(Op::Sub, a) if a.len() == 2 => {
                let (xs, o) = self.len_offset(a[0])?;
                Some((xs, o.checked_sub(num(a[1])?)?))
            }
            Term::Prim(Op::Add, a) if a.len() == 2 => match (num(a[0]), num(a[1])) {
                (Some(k), None) => self.len_offset(a[1]).and_then(|(xs, o)| Some((xs, o.checked_add(k)?))),
                (None, Some(k)) => self.len_offset(a[0]).and_then(|(xs, o)| Some((xs, o.checked_add(k)?))),
                _ => None,
            },
            _ => None,
        }
    }

    /// `Select(c, a, _)` where `c` is "the list `xs` is at least `n` long" and `a` reads
    /// members of `xs` at known places from the front or the back (at least one), all within
    /// the first `n`, as a slice pattern binds them: `xs`, `n`, the reads of each place from
    /// the front and from the back (the last first), and the reads of how many members are
    /// between (`xs.len - n`).
    #[allow(clippy::type_complexity)]
    fn slice_arm(&mut self, c: TermId, a: TermId) -> Option<(TermId, usize, Vec<Vec<TermId>>, Vec<Vec<TermId>>, Vec<TermId>)> {
        use num_traits::ToPrimitive;
        let num = |g: &Self, t: TermId| match &g.cx.terms[t as usize] {
            Term::Const(Value::Num(n)) if is_whole(n) => n.to_integer().to_i128(),
            _ => None,
        };
        // the test: `n <= xs.len + o` or `n < xs.len + o`
        let (xs, n) = match &self.cx.terms[c as usize] {
            Term::Prim(op @ (Op::Le | Op::Lt), v) if v.len() == 2 => {
                let k = num(self, v[0])?;
                let (xs, o) = self.len_offset(v[1])?;
                let k = if *op == Op::Lt { k + 1 } else { k };
                (xs, k - o)
            }
            _ => return None,
        };
        let n = usize::try_from(n).ok().filter(|n| *n >= 1 && *n <= 8)?;
        // a list kept as a slice, of members of a Rust type the pattern can bind
        let xr = self.repr(xs).ok()?;
        self.list_elem_repr(&xr)?;
        if !self.default_list_repr(&xr) && self.pool_capacity(&xr).is_none() {
            return None;
        }
        let mut front: Vec<Vec<TermId>> = Vec::new();
        let mut back: Vec<Vec<TermId>> = Vec::new();
        let mut rest: Vec<TermId> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut stack = vec![a];
        while let Some(u) = stack.pop() {
            if !seen.insert(u) {
                continue;
            }
            match &self.cx.terms[u as usize] {
                Term::Prim(Op::Index, v) if v.len() == 2 && v[0] == xs => {
                    if let Some(i) = num(self, v[1]).and_then(|i| usize::try_from(i).ok()) {
                        if front.len() <= i {
                            front.resize(i + 1, Vec::new());
                        }
                        front[i].push(u);
                        continue;
                    }
                    if let Some((ys, o)) = self.len_offset(v[1]) {
                        if ys == xs && o <= -1 {
                            let j = usize::try_from(-1 - o).ok()?;
                            if back.len() <= j {
                                back.resize(j + 1, Vec::new());
                            }
                            back[j].push(u);
                            continue;
                        }
                    }
                }
                // a member at a known place, written as a field (`xs[0]`)
                Term::Field(x, k) if *x == xs => {
                    if let Some(i) = k.as_num().filter(|n| is_whole(n)).and_then(|n| n.to_integer().to_usize()) {
                        if front.len() <= i {
                            front.resize(i + 1, Vec::new());
                        }
                        front[i].push(u);
                        continue;
                    }
                }
                // a template's body is its own `fn`: what it reads is not bound here
                Term::Each(..) | Term::Call(..) => continue,
                _ => {}
            }
            if self.len_offset(u) == Some((xs, -(n as i128))) && self.repr(u).is_ok_and(|r| matches!(r, Repr::Int(_))) {
                rest.push(u);
                continue;
            }
            stack.extend(self.cx.terms[u as usize].children());
        }
        if front.iter().all(Vec::is_empty) && back.iter().all(Vec::is_empty) {
            return None;
        }
        (front.len() + back.len() <= n).then_some((xs, n, front, back, rest))
    }

    /// `x == "a" or x == "b" or …` (at least two known texts, one text `x`): `x` and the
    /// texts.
    fn text_among(&mut self, t: TermId, cx: &Ctx) -> Option<(TermId, Vec<String>)> {
        let text_eq = |g: &mut Self, c: TermId| -> Option<(TermId, String)> {
            let Term::Prim(Op::Eq, v) = g.cx.terms[c as usize].clone() else {
                return None;
            };
            let lit = |g: &Self, t: TermId| match &g.cx.terms[t as usize] {
                Term::Const(Value::Str(s)) => Some(s.to_string()),
                _ => None,
            };
            let (x, s) = match (v.len(), lit(g, v[0]), lit(g, *v.get(1)?)) {
                (2, None, Some(s)) => (v[0], s),
                (2, Some(s), None) => (v[1], s),
                _ => return None,
            };
            (g.repr(x).ok()? == Repr::Str).then_some((x, s))
        };
        // the tests `or` joins, however it nests (`(a or b) or c`, `a or (b or c)`)
        fn leaves(g: &Gen, t: TermId, top: bool, cx: &Ctx, out: &mut Vec<TermId>) {
            match g.cx.terms[t as usize] {
                Term::Select(c, a, b)
                    if g.cx.term_const_bool(a) == Some(true) && (top || !cx.plan.slots.contains(&t)) =>
                {
                    leaves(g, c, false, cx, out);
                    leaves(g, b, false, cx, out);
                }
                _ if g.cx.term_const_bool(t) == Some(false) => {}
                _ => out.push(t),
            }
        }
        if !matches!(self.cx.terms[t as usize], Term::Select(..)) {
            return None;
        }
        let mut ts = Vec::new();
        leaves(self, t, true, cx, &mut ts);
        let mut lits: Vec<String> = Vec::new();
        let mut x = None;
        for u in ts {
            if u != t && cx.plan.slots.contains(&u) {
                return None;
            }
            let (y, s) = text_eq(self, u)?;
            if *x.get_or_insert(y) != y {
                return None;
            }
            if !lits.contains(&s) {
                lits.push(s);
            }
        }
        (lits.len() >= 2).then(|| (x.unwrap(), lits))
    }

    /// `x == 3 or x == 5 or 7 <= x and x <= 9 …` (at least two tests of one whole number
    /// `x`, each a known number or a range of them, joined by `or`): `x` and the ranges.
    #[allow(clippy::type_complexity)]
    fn num_among(&mut self, t: TermId, cx: &Ctx) -> Option<(TermId, Vec<(Option<i128>, Option<i128>)>)> {
        use num_traits::ToPrimitive;
        fn leaves(g: &Gen, t: TermId, top: bool, cx: &Ctx, out: &mut Vec<TermId>) {
            match g.cx.terms[t as usize] {
                Term::Select(c, a, b)
                    if g.cx.term_const_bool(a) == Some(true) && (top || !cx.plan.slots.contains(&t)) =>
                {
                    leaves(g, c, false, cx, out);
                    leaves(g, b, false, cx, out);
                }
                _ if g.cx.term_const_bool(t) == Some(false) => {}
                _ => out.push(t),
            }
        }
        if !matches!(self.cx.terms[t as usize], Term::Select(..)) {
            return None;
        }
        let mut ts = Vec::new();
        leaves(self, t, true, cx, &mut ts);
        let mut x = None;
        let mut rgs = Vec::new();
        for u in ts {
            if u != t && cx.plan.slots.contains(&u) {
                return None;
            }
            let (y, rg) = match self.cx.terms[u as usize].clone() {
                Term::Prim(Op::Eq, v) if v.len() == 2 => {
                    let whole = |g: &Self, t: TermId| match &g.cx.terms[t as usize] {
                        Term::Const(Value::Num(n)) if is_whole(n) => n.to_integer().to_i128(),
                        _ => None,
                    };
                    let (y, k) = match (whole(self, v[0]), whole(self, v[1])) {
                        (None, Some(k)) => (v[0], k),
                        (Some(k), None) => (v[1], k),
                        _ => return None,
                    };
                    if !matches!(self.repr(y), Ok(Repr::Int(_))) {
                        return None;
                    }
                    (y, (Some(k), Some(k)))
                }
                _ => self.int_range(u)?,
            };
            if *x.get_or_insert(y) != y {
                return None;
            }
            if !rgs.contains(&rg) {
                rgs.push(rg);
            }
        }
        (rgs.len() >= 2).then(|| (x.unwrap(), rgs))
    }

    #[allow(clippy::type_complexity)]
    fn text_arms(
        &mut self,
        t: TermId,
        cx: &Ctx,
    ) -> Option<(TermId, Vec<(String, TermId)>, TermId)> {
        let text_eq = |g: &mut Self, c: TermId| -> Option<(TermId, String)> {
            let Term::Prim(Op::Eq, v) = g.cx.terms[c as usize].clone() else {
                return None;
            };
            if v.len() != 2 {
                return None;
            }
            let lit = |g: &Self, t: TermId| match &g.cx.terms[t as usize] {
                Term::Const(Value::Str(s)) => Some(s.to_string()),
                _ => None,
            };
            let (x, s) = match (lit(g, v[0]), lit(g, v[1])) {
                (None, Some(s)) => (v[0], s),
                (Some(s), None) => (v[1], s),
                _ => return None,
            };
            (g.repr(x).ok()? == Repr::Str).then_some((x, s))
        };
        let Term::Select(c, a, b) = self.cx.terms[t as usize].clone() else {
            return None;
        };
        let (x, s) = text_eq(self, c)?;
        let mut arms = vec![(s, a)];
        let mut rest = b;
        while let Term::Select(c2, a2, b2) = self.cx.terms[rest as usize].clone() {
            if cx.plan.slots.contains(&rest) {
                break;
            }
            match text_eq(self, c2) {
                Some((y, s2)) if y == x && !arms.iter().any(|(s, _)| *s == s2) => {
                    arms.push((s2, a2));
                    rest = b2;
                }
                _ => break,
            }
        }
        (arms.len() >= 2).then_some((x, arms, rest))
    }

    fn int_range(&mut self, c: TermId) -> Option<(TermId, (Option<i128>, Option<i128>))> {
        use num_traits::ToPrimitive;
        let whole = |g: &Self, t: TermId| match &g.cx.terms[t as usize] {
            Term::Const(Value::Num(n)) if is_whole(n) => n.to_integer().to_i128(),
            _ => None,
        };
        let (x, lo, hi) = match self.cx.terms[c as usize].clone() {
            Term::Prim(op @ (Op::Lt | Op::Le), v) if v.len() == 2 => {
                let strict = i128::from(op == Op::Lt);
                match (whole(self, v[0]), whole(self, v[1])) {
                    (Some(k), None) => (v[1], Some(k.checked_add(strict)?), None),
                    (None, Some(k)) => (v[0], None, Some(k.checked_sub(strict)?)),
                    _ => return None,
                }
            }
            Term::Select(p, q, f) if self.cx.term_const_bool(f) == Some(false) => {
                let (x, (l1, h1)) = self.int_range(p)?;
                let (y, (l2, h2)) = self.int_range(q)?;
                if x != y {
                    return None;
                }
                let lo = match (l1, l2) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                let hi = match (h1, h2) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                (x, lo, hi)
            }
            _ => return None,
        };
        let Ok(Repr::Int(t)) = self.repr(x) else {
            return None;
        };
        // bounds outside the type are no bounds; an empty range is left to `<`
        let (tl, th) = int_bounds(t);
        let lo = lo.filter(|l| *l > tl);
        let hi = hi.filter(|h| *h < th);
        if lo.is_some_and(|l| l > th) || hi.is_some_and(|h| h < tl) {
            return None;
        }
        if lo.zip(hi).is_some_and(|(l, h)| l > h) || (lo.is_none() && hi.is_none()) {
            return None;
        }
        Some((x, (lo, hi)))
    }

    /// The refusal of a door test, as a constant of the struct named for what fails: the
    /// field that is empty without it (`VALUE_NOT_INT8`, `LEFT_EMPTY`), the input it
    /// tests and how (`N_NOT_POSITIVE`), or the input not in its set. Its name.
    fn refusal(
        &mut self,
        tpl: usize,
        params: &[String],
        field: Option<&str>,
        port: Option<&str>,
        site: u32,
    ) -> Ident {
        let (line, column) = self.site_at(site);
        let body = self.cx.templates[tpl].body;
        // `c == true` (and `true == c`) is `c`
        let body = body.map(|mut b| loop {
            match &self.cx.terms[b as usize] {
                Term::Prim(Op::Eq, v)
                    if v.len() == 2 && self.cx.term_const_bool(v[1]) == Some(true) =>
                {
                    b = v[0]
                }
                Term::Prim(Op::Eq, v)
                    if v.len() == 2 && self.cx.term_const_bool(v[0]) == Some(true) =>
                {
                    b = v[1]
                }
                _ => break b,
            }
        });
        // what the test says of one input: its subject and why it fails
        let why = body.and_then(|b| self.test_why(b, params));
        // the test's `fn` is named for what it tests: `int8`, `n_positive`
        if let Some((x, w)) = &why {
            let what = w.trim_start_matches("NOT_").to_lowercase();
            let n = if what.starts_with("int") || what.starts_with("uint") {
                what
            } else {
                format!("{x}_{what}")
            };
            self.tpls.tpl_given.entry(tpl).or_insert(n);
        }
        // a test of each member of a list (`comments: [{ user: author, … }; _]`): what each
        // member must hold, and what the members are
        let each = body.and_then(|b| self.show_each(b, params));
        let shown = match &each {
            Some((test, _)) => test.clone(),
            None => body
                .and_then(|b| self.show_test(b, params, 0))
                .unwrap_or_else(|| "the test".into()),
        };
        let up = |s: &str| s.to_uppercase();
        let when = match (field, port, &why) {
            (Some(_), _, Some((x, w))) if w.starts_with("NOT_INT") || w.starts_with("NOT_UINT") => {
                let ty = w["NOT_".len()..]
                    .replace("UINT", "UInt")
                    .replace("INT", "Int");
                format!("when `{x}` is not an `{ty}`")
            }
            (Some(_), _, _) | (None, Some(_), Some(_)) => format!("when `{shown}` does not hold"),
            (None, Some(p), None) => format!("when `{p}` is not in its set"),
            (None, None, _) => format!("when `{shown}: true` does not hold"),
        };
        let (name, doc) = match (field, port, &why) {
            (Some(f), _, Some((x, w))) if w.starts_with("NOT_INT") || w.starts_with("NOT_UINT") => {
                let ty = w["NOT_".len()..]
                    .replace("UINT", "UInt")
                    .replace("INT", "Int");
                (
                    format!("{}_{w}", up(f)),
                    format!(" `{f}` is empty: `{x}` is not an `{ty}`."),
                )
            }
            (Some(f), _, _) => (
                format!("{}_EMPTY", up(f)),
                format!(" `{f}` is empty: `{shown}` does not hold."),
            ),
            (None, Some(p), Some((_, w))) => (
                format!("{}_{w}", up(p)),
                format!(" `{p}` is not in its set: `{shown}` does not hold."),
            ),
            (None, Some(p), None) => (
                format!("{}_NOT_IN_SET", up(p)),
                format!(" `{p}` is not in its set."),
            ),
            (None, None, Some((x, w))) => (
                format!("{}_{w}", up(x)),
                format!(" `{shown}: true` does not hold."),
            ),
            (None, None, None) if each.is_some() => (
                format!("CONDITION_{line}_{column}"),
                format!(" `{shown}` does not hold."),
            ),
            (None, None, None) => (
                format!("CONDITION_{line}_{column}"),
                format!(" `{shown}: true` does not hold."),
            ),
        };
        let when = if each.is_some() && field.is_none() && port.is_none() {
            format!("when `{shown}` does not hold")
        } else {
            when
        };
        let mut unique = name.clone();
        let mut n = 2;
        while self.refuse.refusals.iter().any(|r| r.0 == unique) {
            unique = format!("{name}_{n}");
            n += 1;
        }
        let id = format_ident!("{}", unique);
        self.refuse.refusal_when.insert(unique.clone(), when);
        let rt = rt();
        let (l, c) = (
            Literal::u32_unsuffixed(line),
            Literal::u32_unsuffixed(column),
        );
        // the inputs in the order the test writes them
        let mut ordered: Vec<String> = params.to_vec();
        ordered.sort_by_key(|p| {
            shown
                .match_indices(p.as_str())
                .find(|(i, _)| {
                    let before = shown[..*i].chars().next_back();
                    let after = shown[i + p.len()..].chars().next();
                    !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                        && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
                })
                .map_or(usize::MAX, |(i, _)| i)
        });
        let (owner, inputs) = (self.refuse.owner.clone(), ordered.join(", "));
        let reason = doc.trim().trim_end_matches('.').to_string();
        // (said of every member: which members)
        let reason = match &each {
            Some((_, noun)) if field.is_none() && port.is_none() => format!("{reason} for every {noun}"),
            _ => reason,
        };
        self.refuse.refusals.push((
            unique,
            quote! {
                #[doc = #doc]
                pub const #id: #rt::Refusal = #rt::Refusal::new(#owner, #inputs, #reason, #l, #c);
            },
            (line as u64, column as u64),
        ));
        id
    }

    /// Whether a value reads nothing that arrives while the program runs (no input, no
    /// parameter, no slot, no loop): all of it is known when compiling.
    /// `Some(None)` when it is; `Some(Some(c))` when it is but for one choice on the
    /// condition `c` (each side known).
    fn known_but(&self, t: TermId, cx: &Ctx) -> Option<Option<TermId>> {
        let mut stack = vec![t];
        let mut seen = BTreeSet::new();
        let mut cond = None;
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            // (a slot that is the choice itself is read as its side)
            let choice =
                matches!(self.cx.terms[x as usize], Term::Select(c, ..) if !self.known_cond(c));
            if x != t && cx.plan.slots.contains(&x) && !choice {
                return None;
            }
            if cx.leaves.contains(&x) || self.locals.subst.iter().any(|(y, _)| *y == x) {
                return None;
            }
            match &self.cx.terms[x as usize] {
                Term::Const(_) => {}
                Term::Select(c, a, b) if !self.known_cond(*c) => {
                    if cond.is_some_and(|k| k != *c) {
                        return None;
                    }
                    cond = Some(*c);
                    stack.extend([*a, *b]);
                }
                Term::MkRecord(_) | Term::Cast(_) | Term::Select(..) | Term::Field(..) => {
                    stack.extend(self.cx.terms[x as usize].children())
                }
                _ => return None,
            }
        }
        Some(cond)
    }

    /// Whether a condition reads nothing that arrives while the program runs.
    fn known_cond(&self, c: TermId) -> bool {
        !reads_input(self.cx, c, &mut BTreeSet::new())
    }

    /// A bound the generated code relies on and Rust would not check otherwise, asserted
    /// when compiling (once).
    pub(crate) fn assert_once(&mut self, cond: TokenStream) {
        if self.refuse.asserts.insert(cond.to_string()) {
            self.out.helpers.push(quote!(
                const _: () = assert!(#cond);
            ));
        }
    }

    /// The `# Errors` section of a `fn` that returns the refusals named in these tests (the
    /// input a setter is given, if it is one: the struct keeps its old value).
    fn errors_doc(&self, tests: &[TokenStream], setter: Option<&str>) -> TokenStream {
        let mut ids = BTreeSet::new();
        for t in tests {
            token_idents(t.clone(), &mut ids);
        }
        let mut lines = vec![" # Errors".to_string(), String::new()];
        for (name, ..) in &self.refuse.refusals {
            if !ids.contains(name) {
                continue;
            }
            let when = self
                .refuse
                .refusal_when
                .get(name)
                .cloned()
                .unwrap_or_default();
            lines.push(match setter {
                Some(p) => format!(" [`Self::{name}`] {when}; the struct keeps the old `{p}`."),
                None => format!(" [`Self::{name}`] {when}."),
            });
        }
        if lines.len() == 2 {
            return quote!();
        }
        // (a setter's summary comes first: a blank line between)
        if setter.is_some() {
            lines.insert(0, String::new());
        }
        quote!(#(#[doc = #lines])*)
    }

    fn refusal_sites(&self) -> BTreeMap<String, (u64, u64)> {
        self.refuse
            .refusals
            .iter()
            .map(|r| (r.0.clone(), r.2))
            .collect()
    }

    /// What a door test says of one input, when it says something simple: the input and
    /// why it fails, in a constant's words (`NOT_INT8`, `NOT_POSITIVE`, `ZERO`).
    fn test_why(&mut self, t: TermId, params: &[String]) -> Option<(String, String)> {
        let param = |g: &Self, mut x: TermId| loop {
            match g.cx.terms[x as usize] {
                Term::Cast(y) => x = y,
                Term::Param(_, j) => return params.get(j).cloned(),
                _ => return None,
            }
        };
        if let Term::Prim(Op::Not, a) = self.cx.terms[t as usize].clone() {
            if let Term::Prim(Op::Eq, v) = self.cx.terms[a[0] as usize].clone() {
                let zero = |g: &Self, x: TermId| matches!(&g.cx.terms[x as usize], Term::Const(Value::Num(n)) if **n == Rat::from_integer(0.into()));
                let x = if zero(self, v[1]) {
                    v[0]
                } else if zero(self, v[0]) {
                    v[1]
                } else {
                    return None;
                };
                return Some((param(self, x)?, "ZERO".into()));
            }
        }
        let (x, (lo, hi)) = self.int_range(t)?;
        let p = param(self, x)?;
        let sized = [
            IntTy::I8,
            IntTy::I16,
            IntTy::I32,
            IntTy::I64,
            IntTy::U8,
            IntTy::U16,
            IntTy::U32,
            IntTy::U64,
        ];
        let Ok(Repr::Int(xt)) = self.repr(x) else {
            return None;
        };
        let (xl, xh) = int_bounds(xt);
        for b in sized {
            let (bl, bh) = int_bounds(b);
            let want = ((bl > xl).then_some(bl), (bh < xh).then_some(bh));
            if want == (lo, hi) && want != (None, None) {
                return Some((p, format!("NOT_{}", b.sized_name().to_uppercase())));
            }
        }
        let w = match (lo, hi) {
            (Some(1), None) => "NOT_POSITIVE".to_string(),
            (Some(0), None) => "NEGATIVE".to_string(),
            (None, Some(-1)) => "NOT_NEGATIVE".to_string(),
            (None, Some(0)) => "POSITIVE".to_string(),
            _ => "OUT_OF_RANGE".to_string(),
        };
        Some((p, w))
    }

    /// A test that every member of a list holds (`Each(All, …)`), as the program writes it
    /// on the member: `user: author`, `user: in ids`, `author: in [k for [k, _] in users]`;
    /// and the members, named as one of the list (`comment` of `comments`).
    fn show_each(&self, t: TermId, params: &[String]) -> Option<(String, String)> {
        let Term::Each(EachKind::All, ltpl, args) = &self.cx.terms[t as usize] else {
            return None;
        };
        let lt = &self.cx.templates[*ltpl];
        let body = lt.body?;
        let member = lt.params.len().checked_sub(1)?;
        let list = self.show_test(args[0], params, 0)?;
        // inside the loop its captured values are the terms the loop is given
        let field = |mut x: TermId| -> Option<String> {
            loop {
                match &self.cx.terms[x as usize] {
                    Term::Cast(y) => x = *y,
                    Term::Field(y, k) => {
                        let mut y = *y;
                        while let Term::Cast(z) = &self.cx.terms[y as usize] {
                            y = *z;
                        }
                        return match (&self.cx.terms[y as usize], k) {
                            (Term::Param(tp, j), Value::Kw(k)) if *tp == *ltpl && *j == member => Some(k.to_string()),
                            (Term::Param(tp, j), Value::Str(k)) if *tp == *ltpl && *j == member => Some(k.to_string()),
                            _ => None,
                        };
                    }
                    _ => return None,
                }
            }
        };
        // (what the member is compared with reads nothing of the member)
        let outer = |x: TermId| -> Option<String> {
            if let Some(j) = lt.captured.iter().position(|c| *c == x) {
                return self.show_test(*args.get(1 + j)?, params, 0);
            }
            let mut stack = vec![x];
            let mut seen = BTreeSet::new();
            while let Some(y) = stack.pop() {
                if !seen.insert(y) {
                    continue;
                }
                if matches!(self.cx.terms[y as usize], Term::Param(tp, _) if tp == *ltpl) {
                    return None;
                }
                stack.extend(self.cx.terms[y as usize].children());
            }
            self.show_test(x, params, 0)
        };
        let test = match &self.cx.terms[body as usize] {
            Term::Prim(Op::Eq, v) if v.len() == 2 => match (field(v[0]), field(v[1])) {
                (Some(k), None) => format!("{k}: {}", outer(v[1])?),
                (None, Some(k)) => format!("{k}: {}", outer(v[0])?),
                _ => return None,
            },
            Term::Prim(Op::List(graph_compiler::value::ListOp::Contains), v) if v.len() == 2 => {
                let mut l = v[0];
                if let Term::Each(EachKind::Map, tpl, a) = &self.cx.terms[l as usize] {
                    if a.len() == 1 && self.tpl_is_identity(*tpl) {
                        l = a[0];
                    }
                }
                format!("{}: in {}", field(v[1])?, outer(l)?)
            }
            Term::Prim(Op::Has, v) if v.len() == 2 => {
                format!("{}: in [k for [k, _] in {}]", field(v[1])?, outer(v[0])?)
            }
            // one field among known values: `user: 3 | 5 | 8`
            Term::Select(..) => {
                let mut leaves = vec![body];
                let mut tests = Vec::new();
                while let Some(x) = leaves.pop() {
                    match &self.cx.terms[x as usize] {
                        Term::Select(c, a, b) if self.cx.term_const_bool(*a) == Some(true) => {
                            leaves.push(*b);
                            leaves.push(*c);
                        }
                        _ => tests.push(x),
                    }
                }
                let mut k0 = None;
                let mut vals = Vec::new();
                for x in tests {
                    let Term::Prim(Op::Eq, v) = &self.cx.terms[x as usize] else { return None };
                    let (k, c) = match (field(v[0]), field(v[1])) {
                        (Some(k), None) => (k, v[1]),
                        (None, Some(k)) => (k, v[0]),
                        _ => return None,
                    };
                    if *k0.get_or_insert(k.clone()) != k {
                        return None;
                    }
                    vals.push(match &self.cx.terms[c as usize] {
                        Term::Const(Value::Num(n)) => n.to_string(),
                        Term::Const(Value::Str(t)) => format!("{t:?}"),
                        _ => return None,
                    });
                }
                format!("{}: {}", k0?, vals.join(" | "))
            }
            _ => return None,
        };
        let noun = graph_compiler::book::lower::singular(&list);
        let noun = if noun == list { "member".to_string() } else { noun };
        Some((test, noun))
    }

    /// A door test as the program would write it (`n > 0`, `-128 <= n && n <= 127`), when
    /// it is made of comparisons of inputs and numbers.
    fn show_test(&self, t: TermId, params: &[String], depth: usize) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let sh = |x: TermId| self.show_test(x, params, depth + 1);
        Some(match &self.cx.terms[t as usize] {
            Term::Param(_, j) => params.get(*j)?.clone(),
            Term::Cast(x) => sh(*x)?,
            Term::Const(Value::Num(n)) => n.to_string(),
            Term::Prim(Op::Not, a) => match &self.cx.terms[a[0] as usize] {
                Term::Prim(Op::Eq, v) => format!("{} != {}", sh(v[0])?, sh(v[1])?),
                _ => format!("!({})", sh(a[0])?),
            },
            Term::Prim(op @ (Op::Lt | Op::Le | Op::Eq), v) if v.len() == 2 => {
                let (a, b) = (sh(v[0])?, sh(v[1])?);
                // a number first reads as the input compared with it
                let num_first = matches!(self.cx.terms[v[0] as usize], Term::Const(_));
                match (op, num_first) {
                    (Op::Lt, true) => format!("{b} > {a}"),
                    (Op::Le, true) => format!("{b} >= {a}"),
                    (Op::Lt, false) => format!("{a} < {b}"),
                    (Op::Le, false) => format!("{a} <= {b}"),
                    _ => format!("{a} == {b}"),
                }
            }
            Term::Select(c, a, f) if self.cx.term_const_bool(*f) == Some(false) => {
                format!("{} && {}", sh(*c)?, sh(*a)?)
            }
            Term::Select(c, t, b) if self.cx.term_const_bool(*t) == Some(true) => {
                format!("{} || {}", sh(*c)?, sh(*b)?)
            }
            Term::Prim(Op::List(graph_compiler::value::ListOp::IsUnique), v) if v.len() == 1 => {
                format!("{}.is_unique", sh(v[0])?)
            }
            Term::Prim(Op::Text(graph_compiler::value::TextOp::Matches), v) if v.len() == 2 => {
                match &self.cx.terms[v[1] as usize] {
                    Term::Const(Value::Str(re)) => format!("{} is r\"{re}\"", sh(v[0])?),
                    _ => return None,
                }
            }
            // a member of a list (`sel: in ids`), the list seen through a copy of it
            Term::Prim(Op::List(graph_compiler::value::ListOp::Contains), v) if v.len() == 2 => {
                let mut l = v[0];
                if let Term::Each(EachKind::Map, tpl, args) = &self.cx.terms[l as usize] {
                    if args.len() == 1 && self.tpl_is_identity(*tpl) {
                        l = args[0];
                    }
                }
                format!("{} is in {}", sh(v[1])?, sh(l)?)
            }
            // a name of a map (`sel: in [k for [k, _] in users]`)
            Term::Prim(Op::Has, v) if v.len() == 2 => {
                format!("{} is in [k for [k, _] in {}]", sh(v[1])?, sh(v[0])?)
            }
            _ => return None,
        })
    }

    /// The default value of an input of this representation, as a known value (numbers,
    /// Bools and texts only).
    fn default_value(&self, r: &Repr) -> Option<Value> {
        Some(match r {
            Repr::Int(_) => Value::Num(std::rc::Rc::new(Rat::from_integer(0.into()))),
            Repr::F64 => Value::F64(0.0),
            Repr::F32 => Value::F32(0.0),
            Repr::Bool => self.cx.bool_val(false),
            Repr::Str => Value::Str("".into()),
            _ => return None,
        })
    }

    /// A test's value for known parameters, worked out here (numbers, comparisons and Bools;
    /// `None` for anything else).
    fn eval_known(&self, t: TermId, params: &[Value], depth: usize) -> Option<Value> {
        use num_traits::Zero;
        if depth > 64 {
            return None;
        }
        let ev = |x: TermId| self.eval_known(x, params, depth + 1);
        let num = |v: Value| match v {
            Value::Num(n) => Some(Rat::clone(&n)),
            _ => None,
        };
        Some(match &self.cx.terms[t as usize] {
            Term::Param(_, j) => params.get(*j)?.clone(),
            Term::Const(v) => v.clone(),
            Term::Cast(x) => ev(*x)?,
            Term::Select(c, a, b) => match self.cx.as_bool(&ev(*c)?)? {
                true => ev(*a)?,
                false => ev(*b)?,
            },
            Term::Prim(op, a) => {
                let vs: Vec<Value> = a.iter().map(|x| ev(*x)).collect::<Option<_>>()?;
                match (op, vs.as_slice()) {
                    (Op::Not, [x]) => self.cx.bool_val(!self.cx.as_bool(x)?),
                    (Op::Neg, [x]) => Value::Num(std::rc::Rc::new(-num(x.clone())?)),
                    (Op::Eq, [x, y]) => self.cx.bool_val(x == y),
                    (Op::Lt | Op::Le | Op::Add | Op::Sub | Op::Mul | Op::Rem, [x, y]) => {
                        let (x, y) = (num(x.clone())?, num(y.clone())?);
                        match op {
                            Op::Lt => self.cx.bool_val(x < y),
                            Op::Le => self.cx.bool_val(x <= y),
                            Op::Add => Value::Num(std::rc::Rc::new(x + y)),
                            Op::Sub => Value::Num(std::rc::Rc::new(x - y)),
                            Op::Mul => Value::Num(std::rc::Rc::new(x * y)),
                            _ if y.is_zero() => return None,
                            _ => Value::Num(std::rc::Rc::new(x.clone() - (x / y.clone()).trunc() * y)),
                        }
                    }
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// Whether the default inputs (`0`, `false`, `""`) pass every door test of the struct.
    fn defaults_pass(&mut self, ge: &GraphExport) -> bool {
        let mut defaults = Vec::new();
        for p in &ge.ports {
            let Ok(r) = self.cx.repr_of(&p.ty, p.span) else {
                return false;
            };
            defaults.push(self.default_value(&r));
        }
        let holds = |g: &Self, tpl: usize, args: Option<Vec<Value>>| -> bool {
            let (Some(args), Some(b)) = (args, g.cx.templates[tpl].body) else {
                return false;
            };
            g.eval_known(b, &args, 0)
                .is_some_and(|v| g.cx.as_bool(&v) == Some(true))
        };
        for (tpl, reads, _) in &ge.checks {
            let args = reads.iter().map(|j| defaults[*j].clone()).collect();
            if !holds(self, *tpl, args) {
                return false;
            }
        }
        for (i, tpl) in &ge.doors {
            if !holds(self, *tpl, defaults[*i].clone().map(|d| vec![d])) {
                return false;
            }
        }
        true
    }

    fn can_trap(&self, roots: &[TermId]) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = roots.to_vec();
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            match &self.cx.terms[t as usize] {
                Term::Call(..) => return true,
                Term::Each(_, tpl, _) => stack.extend(self.cx.templates[*tpl].body),
                _ => {}
            }
            stack.extend(self.cx.terms[t as usize].children());
        }
        false
    }

    /// A unit struct for each tag the program names (`Odd: id;`), the Rust type of its value.
    fn type_decls(&mut self) -> G<Vec<(book::ItemKey, TokenStream)>> {
        let mut out = Vec::new();
        for k in 0..self.cx.tags.len() {
            if !self.cx.tags[k].user {
                continue;
            }
            let name = self.tag_ident(k);
            self.out.emitted.insert(self.cx.tags[k].name.clone());
            out.push((
                book::ItemKey::Defines(vec![self.cx.tags[k].name.clone()]),
                quote!(#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)] pub struct #name;),
            ));
        }
        Ok(out)
    }
}

/// The first name of a field or an init (`name: …`, `pub name: …`, or a name alone).
/// Each output a listed struct is made of, with its path in the struct (`speed.amount`).
fn whole_leaves(shape: &graph_compiler::Shape, path: &mut Vec<Ident>, f: &mut dyn FnMut(usize, &[Ident])) {
    if let graph_compiler::Shape::Struct { fields, .. } = shape {
        for (name, s) in fields {
            path.push(format_ident!("{}", name));
            match s {
                graph_compiler::Shape::Out(o) => f(*o, path),
                inner => whole_leaves(inner, path, f),
            }
            path.pop();
        }
    }
}

/// The code of a struct Rust runs with each step of a struct kept whole read where it is
/// kept: `self.speed_amount` is `self.speed.amount` (and `self.g.speed_amount` the view's).
fn read_whole(ts: TokenStream, wholes: &[Whole]) -> TokenStream {
    use proc_macro2::{Group, Punct, Spacing, TokenTree};
    let find = |n: &str| {
        wholes.iter().find_map(|w| w.leaves.iter().find(|l| l.0 == n).map(|l| (w.field.clone(), l.1.clone())))
    };
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let dot = || TokenTree::Punct(Punct::new('.', Spacing::Alone));
    let mut out: Vec<TokenTree> = Vec::new();
    let mut k = 0;
    let is_dot = |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == '.');
    while k < v.len() {
        match &v[k] {
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), read_whole(g.stream(), wholes));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
                k += 1;
            }
            TokenTree::Ident(i) if i == "self" && is_dot(v.get(k + 1)) => {
                // `self.g.x` (the view) or `self.x`
                let (skip, at) = match (v.get(k + 2), v.get(k + 3)) {
                    (Some(TokenTree::Ident(g)), _) if g == "g" && is_dot(v.get(k + 3)) => (true, k + 4),
                    _ => (false, k + 2),
                };
                // (not a method: `self.last()` is a kept field's)
                let call = matches!(v.get(at + 1), Some(TokenTree::Group(g)) if g.delimiter() == proc_macro2::Delimiter::Parenthesis);
                if let (Some(TokenTree::Ident(x)), false) = (v.get(at), call) {
                    if let Some((field, path)) = find(&x.to_string()) {
                        out.push(v[k].clone());
                        out.push(dot());
                        if skip {
                            out.push(v[k + 2].clone());
                            out.push(dot());
                        }
                        out.push(TokenTree::Ident(field));
                        for p in path {
                            out.push(dot());
                            out.push(TokenTree::Ident(p));
                        }
                        k = at + 1;
                        continue;
                    }
                }
                out.push(v[k].clone());
                k += 1;
            }
            t => {
                out.push(t.clone());
                k += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// The type a struct literal makes (`Quantity` of `Quantity { … }`).
fn whole_ty(lit: &TokenStream) -> TokenStream {
    lit.clone()
        .into_iter()
        .take_while(|t| !matches!(t, proc_macro2::TokenTree::Group(_)))
        .collect()
}

/// A literal of a struct kept whole, from the literal the view would build (`Quantity {
/// amount: self.g.speed_amount }`) with each step's value as `new` works it out.
fn whole_literal(lit: TokenStream, inits: &BTreeMap<String, TokenStream>) -> TokenStream {
    use proc_macro2::{Group, TokenTree};
    let v: Vec<TokenTree> = lit.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let mut k = 0;
    let is_dot = |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == '.');
    while k < v.len() {
        match &v[k] {
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), whole_literal(g.stream(), inits));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
                k += 1;
            }
            TokenTree::Ident(i) if i == "self" && is_dot(v.get(k + 1)) && is_dot(v.get(k + 3)) => {
                let Some(TokenTree::Ident(x)) = v.get(k + 4) else {
                    out.push(v[k].clone());
                    k += 1;
                    continue;
                };
                let e = inits.get(&x.to_string()).cloned().unwrap_or_else(|| quote!(#x));
                out.extend(quote!(#e));
                k += 5;
                // a `.clone()` of what the view reads: the value is moved here
                if is_dot(v.get(k)) && matches!(v.get(k + 1), Some(TokenTree::Ident(c)) if c == "clone") {
                    k += 3;
                }
            }
            t => {
                out.push(t.clone());
                k += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// A setter of a struct Rust runs, in its parts: its tests (the conditions that read its
/// input, on the value given) and what it does once they pass (`body`, on `v` of type
/// `kept_ty`). Written as one `fn` when it tests nothing; else as the setter, which tests
/// and then calls `put_…`, the body, which `update` calls too once it has tested everything.
struct PutParts {
    port: usize,
    setter: Ident,
    doc: TokenStream,
    errs: TokenStream,
    arg: TokenStream,
    conv: TokenStream,
    memo: TokenStream,
    tests: Vec<TokenStream>,
    kept_ty: TokenStream,
    body: TokenStream,
}

/// `inputs.n` read as the value it holds (`inputs.n.0`) where `n` is of a set's own type.
fn unwrap_given(ts: TokenStream, names: &BTreeSet<String>) -> TokenStream {
    use proc_macro2::{Group, Punct, Spacing, TokenTree};
    if names.is_empty() {
        return ts;
    }
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let mut k = 0;
    while k < v.len() {
        match &v[k] {
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), unwrap_given(g.stream(), names));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
                k += 1;
            }
            TokenTree::Ident(i)
                if i == "inputs"
                    && matches!(v.get(k + 1), Some(TokenTree::Punct(p)) if p.as_char() == '.')
                    && matches!(v.get(k + 2), Some(TokenTree::Ident(f)) if names.contains(&f.to_string())) =>
            {
                out.extend(v[k..k + 3].iter().cloned());
                let already = matches!(v.get(k + 3), Some(TokenTree::Punct(p)) if p.as_char() == '.')
                    && matches!(v.get(k + 4), Some(TokenTree::Literal(l)) if l.to_string() == "0");
                if !already {
                    out.push(TokenTree::Punct(Punct::new('.', Spacing::Alone)));
                    out.push(TokenTree::Literal(Literal::usize_unsuffixed(0)));
                }
                k += 3;
            }
            t => {
                out.push(t.clone());
                k += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// The input as given, kept beside what the struct reads of it (for `to_inputs`).
fn raw_store(pf: &Ident, copy: bool) -> TokenStream {
    if copy {
        quote!(self.#pf = v;)
    } else {
        quote!(self.#pf = v.clone();)
    }
}

fn lead(ts: &TokenStream) -> Option<String> {
    match ts.clone().into_iter().next() {
        Some(proc_macro2::TokenTree::Ident(i)) => Some(i.to_string()),
        _ => None,
    }
}

/// The inits of a struct literal in the order the struct declares its fields, unless a
/// field's value reads a local an earlier field moves: then as worked out.
fn literal_order(fields: &[TokenStream], mut inits: Vec<TokenStream>) -> Vec<TokenStream> {
    let field_at = |ts: &TokenStream| -> usize {
        lead(ts)
            .and_then(|n| {
                fields
                    .iter()
                    .position(|f| lead(f).as_deref() == Some(n.as_str()))
            })
            .unwrap_or(usize::MAX)
    };
    // (unless a field's value reads a local an earlier field moves: then as worked out)
    let mut sorted = inits.clone();
    sorted.sort_by_key(|i| field_at(i));
    let prim_field = |n: &str| {
        fields.iter().any(|f| {
            lead(f).as_deref() == Some(n)
                && (f.to_string().contains("NonZero")
                    || matches!(
                        f.clone().into_iter().nth(2),
                        Some(proc_macro2::TokenTree::Ident(t)) if matches!(
                            t.to_string().as_str(),
                            "f64" | "f32" | "bool" | "i8" | "i16" | "i32" | "i64" | "i128"
                                | "u8" | "u16" | "u32" | "u64" | "u128" | "usize"
                        )
                    ))
        })
    };
    let mut moved: BTreeSet<String> = BTreeSet::new();
    let mut safe = true;
    for i in &sorted {
        let toks: Vec<proc_macro2::TokenTree> = i.clone().into_iter().collect();
        let mut read = BTreeSet::new();
        token_idents(toks.iter().skip(2).cloned().collect(), &mut read);
        if read.iter().any(|r| moved.contains(r)) {
            safe = false;
            break;
        }
        let local = match toks.as_slice() {
            [proc_macro2::TokenTree::Ident(n)] => Some(n.to_string()),
            [_, _, proc_macro2::TokenTree::Ident(n)] => Some(n.to_string()),
            _ => None,
        };
        if let Some(n) = local {
            if !prim_field(&lead(i).unwrap_or_default()) {
                moved.insert(n);
            }
        }
    }
    if safe {
        inits = sorted;
    }
    inits
}

/// `#[allow]` only where a program's name is not written as Rust writes names.
fn naming_allow(ty: &Ident, fs: &[TokenStream]) -> TokenStream {
    let camel = {
        let n = ty.to_string();
        n.starts_with(|c: char| c.is_ascii_uppercase()) && !n.contains('_')
    };
    let snake = fs.iter().all(|f| {
        let mut it = f.clone().into_iter();
        let mut first = it.next();
        if matches!(&first, Some(proc_macro2::TokenTree::Ident(i)) if i == "pub") {
            first = it.next();
        }
        match first {
            Some(proc_macro2::TokenTree::Ident(i)) => i
                .to_string()
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            _ => true,
        }
    });
    match (camel, snake) {
        (true, true) => quote!(),
        (true, false) => quote!(#[allow(non_snake_case)]),
        (false, true) => quote!(#[allow(non_camel_case_types)]),
        (false, false) => quote!(#[allow(non_snake_case, non_camel_case_types)]),
    }
}

/// A test of a door condition: its template's `fn` on these arguments, with the door's memo
/// when it needs one.
fn door_call(f: &Ident, plain: bool, args: Vec<TokenStream>) -> TokenStream {
    if plain {
        quote!(#f(#(#args),*))
    } else {
        quote!(#f(&mut __door_memo, #(#args),*).unwrap_or(false))
    }
}

/// The Rust for a compiled program (`Source::lower`), with or without the items only Rust
/// tooling reads.
pub fn generate(c: &mut Compiled, tooling: Tooling) -> Result<TokenStream, Error> {
    // a quoted name with what no Rust name holds (`"data-row"`) has no Rust spelling yet: the
    // generator makes its names as the program spells them, and Rust refuses that one
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| generate_items(c, tooling)));
    std::panic::set_hook(prev);
    match made {
        Ok(r) => r.map(post::raw_program_keywords),
        Err(p) => {
            let said = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            // (proc_macro2 says `"data-row" is not a valid Ident`, rustc's bridge `… identifier`)
            let invalid = said.contains("is not a valid Ident") || said.contains("is not a valid identifier");
            match said.split('"').nth(1).filter(|_| invalid) {
                Some(name) => Err(Error::new(
                    "E-UNSUPPORTED",
                    Span::call_site(),
                    format!("not built yet: a name Rust cannot spell, `{name}` (a quoted name with what no Rust name holds), where Rust sees it"),
                )),
                None => std::panic::resume_unwind(p),
            }
        }
    }
}

fn generate_items(c: &mut Compiled, tooling: Tooling) -> Result<TokenStream, Error> {
    let nav = tooling == Tooling::With;
    let uid = c
        .exports
        .iter()
        .map(|e| match e {
            Export::Graph(g) => g.rust_name.clone(),
            Export::Const { rust_name, .. } => rust_name.clone(),
        })
        .next()
        .unwrap_or_else(|| "unit".into());
    let exports = std::mem::take(&mut c.exports);
    output_choice_names(c, &exports);
    let mut g = Gen {
        cx: &mut c.cx,
        span: Span::call_site(),
        src: nav::SourceSpans::default(),
        stores: BTreeMap::new(),
        alt_bind: vec![],
        port_fields: vec![],
        nonzero: BTreeMap::new(),
        slot_opt: BTreeSet::new(),
        pre: Prepass::default(),
        copy_stores: BTreeSet::new(),
        in_place_fns: BTreeSet::new(),
        hosted_steps: BTreeSet::new(),
        ref_slots: BTreeSet::new(),
        in_const: false,
        store_fns: BTreeMap::new(),
        store_terms: BTreeMap::new(),
        names: Names {
            uid,
            ..Default::default()
        },
        tpls: Templates::default(),
        locals: Locals::default(),
        refuse: Refusals::default(),
        maps: Maps::default(),
        texts: Texts::default(),
        out: Out::default(),
        plain_types: c.items.plain_types.clone(),
        named_sets: c.items.named_sets.clone(),
        set_of: c.items.set_of.clone(),
        port_nt: BTreeMap::new(),
        port_alias: BTreeMap::new(),
        port_len_max: BTreeMap::new(),
        lazy: false,
        running: graph_compiler::Running::default(),
        par_walk: None,
        select_as: None,
        static_texts: false,
    };
    // Only what Rust sees is written (section 12: the names whose `build.visible` is true),
    // with what it needs: each item
    // keyed by the name it is in the program, or by the Rust names (or path) it defines
    let exported: BTreeSet<String> = c
        .items
        .exported
        .iter()
        .map(|e| e.name.name.to_string())
        .collect();
    let mut keyed: Vec<(book::ItemKey, TokenStream)> = Vec::new();
    let mut notes_item = quote!();
    // the names' doc comments, put on the items they become (section 12)
    let docs = book::program_docs(&c.items.program);
    let b = &c.items;
    g.stores = book::infos(b);
    // a store the program names and exports is a `pub type` of that name, and a pool's
    // size a named constant (`Window = PoolVec<u16, WINDOW_LEN>`)
    for st in &b.stores {
        if st.ext.is_some()
            && matches!(st.kind, graph_compiler::book::lower::StoreKind::List { .. })
            && exported.contains(&st.name)
            && !g.names.aliases.contains_key(&st.ty)
        {
            let len = g
                .pool_size(st.ty)
                .map(|_| format_ident!("{}_LEN", upper_snake(&st.name), span = st.span));
            g.names
                .aliases
                .insert(st.ty, (Ident::new(&st.name, st.span), len));
        }
    }
    // what got no Rust item, and why, for the names Rust sees: readable in the expansion
    let notes: Vec<String> = b
        .notes
        .iter()
        .filter(|n| {
            let name = n.name.split('.').next().unwrap_or_default();
            exported.contains(name) && !g.names.aliases.values().any(|(a, _)| *a == name)
        })
        .map(|n| n.to_string())
        .collect();
    if !notes.is_empty() {
        notes_item = quote! {
            #[cfg(rust_analyzer)]
            #(#[doc = #notes])*
            mod __graph_notes {}
        };
    }
    for (sp, keys) in &b.output_spans {
        g.src.add_outputs(*sp, keys);
    }
    keyed.extend(g.store_items(b)?);
    keyed.extend(plain_items(b));
    // maps only looked up in are `HashMap`s (never one Rust is given); what a struct Rust
    // does not run reads is not a use
    let out_terms: BTreeSet<TermId> = exports
        .iter()
        .filter_map(|e| match e {
            Export::Graph(ge) if exported.contains(&ge.name) => {
                Some(ge.outputs.iter().map(|o| o.term).collect::<Vec<_>>())
            }
            _ => None,
        })
        .flatten()
        .collect();
    let given: Vec<GraphExport> = exports
        .iter()
        .filter_map(|e| match e {
            Export::Graph(ge) if exported.contains(&ge.name) => Some(ge.clone()),
            _ => None,
        })
        .collect();
    g.choose_hash_maps(&out_terms, &given);
    for e in &exports {
        if let Export::Graph(ge) = e {
            if exported.contains(&ge.name) {
                g.names.mod_taken.insert(ge.rust_name.clone());
            }
        }
    }
    for (k, t) in &keyed {
        defined_names(t.clone(), &mut g.names.mod_taken);
        if let book::ItemKey::Defines(ds) = k {
            g.names.mod_taken.extend(
                ds.iter()
                    .filter_map(|d| d.strip_prefix("mod:"))
                    .map(String::from),
            );
        }
    }
    for e in &exports {
        match e {
            Export::Const {
                rust_name,
                value,
                span,
            } => {
                if !exported.contains(rust_name) {
                    continue;
                }
                let name = Ident::new(rust_name, *span);
                // a name the program writes in capitals is a Rust constant's name already
                let allow = if rust_name.chars().all(|c| !c.is_lowercase()) {
                    quote!()
                } else {
                    quote!(#[allow(non_upper_case_globals)])
                };
                g.span = *span;
                let (ty, e, _) = g.known_tokens(value, *span, false)?;
                let item = quote!(#allow pub const #name: #ty = #e;);
                keyed.push((book::ItemKey::Value(rust_name.clone()), item));
            }
            Export::Graph(ge) if exported.contains(&ge.name) => {
                keyed.push((book::ItemKey::Value(ge.name.to_string()), g.graph(ge)?))
            }
            Export::Graph(_) => {}
        }
    }
    // the struct types of listed fields, one item each (beside its one user, or shared)
    for (n, item) in std::mem::take(&mut g.names.out_types) {
        keyed.push((book::ItemKey::Defines(vec![n]), item));
    }
    // an exported set of many values: its Rust type, named, and its test
    for st in &c.items.sets {
        keyed.push((book::ItemKey::Value(st.name.to_string()), g.set_item(st)?));
    }
    // a name the program makes visible (`name.build.visible: true;`) asks for its Rust item:
    // when it got none, the reason it got none is an error (section 12), at the field or
    // statement that is the reason. What only something visible needs, and is left out, stays
    // a note.
    let b = &c.items;
    for e in &b.exported {
        let n = &e.name.name;
        let made = keyed.iter().any(|(k, _)| match k {
            book::ItemKey::Value(v) => v == n,
            book::ItemKey::Defines(ds) => ds.iter().any(|q| *q == *n),
        }) || g.names.aliases.values().any(|(a, _)| a == n);
        if made {
            continue;
        }
        // the note of the name itself, else one of a field of it (`P.page`): never a visible
        // name that gives nothing and says nothing
        let prefix = format!("{n}.");
        let note = b
            .notes
            .iter()
            .find(|x| &x.name == n)
            .or_else(|| b.notes.iter().find(|x| x.name.starts_with(&prefix)));
        if let Some(note) = note {
            // what is not built has no Rust form yet; an error of the program has none
            let yet = if note.why.code == "E-UNSUPPORTED" { " yet" } else { "" };
            let mut e = note.why.clone();
            let field = match note.name.strip_prefix(&prefix) {
                Some(f) => format!("the field `{f}`: "),
                None => String::new(),
            };
            e.message = format!("`{n}` is visible to Rust (`{n}.build.visible: true`), but has no Rust form{yet}: {field}{}", e.message);
            return Err(e);
        }
    }
    // after the structs: generating them may meet tags nobody named
    let mut tags = g.type_decls()?;
    // the tag of `Name: { tag, … }` is shown as `Name` (the statement it is written in), and
    // `Name` is also the set: the tag is a constant of the set's values, never kept, so the
    // set's Rust type has the name
    let defined: BTreeSet<&String> = keyed
        .iter()
        .flat_map(|(k, _)| match k {
            book::ItemKey::Defines(ds) => ds.iter().collect::<Vec<_>>(),
            book::ItemKey::Value(v) => vec![v],
        })
        .collect();
    tags.retain(|(k, _)| !matches!(k, book::ItemKey::Defines(ds) if ds.iter().any(|d| defined.contains(d))));
    tags.extend(keyed);
    let keyed = tags;
    // what is written: the visible items, then every type that is visible or named by
    // something written, until nothing more is named
    let mut written = vec![false; keyed.len()];
    // what written items name: their identifiers, and their text without spaces (for a path
    // with type arguments, `graph_std::PoolVec<Event,2>`); the same whether the tokens are
    // printed by `proc_macro` or by `proc_macro2`
    //
    // (round 5) An alternative of an enum is not a use of an item of its name: in `enum Size
    // { Small, Large }` and in `Size::Small` the ids name variants, so a `struct Small;` that
    // nothing else names, a type no value is in, is not written.
    let mut enums: BTreeSet<String> = BTreeSet::new();
    for (_, t) in &keyed {
        enum_names(t.clone(), &mut enums);
    }
    for h in &g.out.helpers {
        enum_names(h.clone(), &mut enums);
    }
    let idents = |ts: TokenStream, out: &mut BTreeSet<String>| item_uses(ts, &enums, out);
    let compact = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let mut named: BTreeSet<String> = BTreeSet::new();
    let mut text = String::new();
    let note = |t: &TokenStream, named: &mut BTreeSet<String>, text: &mut String| {
        idents(t.clone(), named);
        text.push_str(&compact(&t.to_string()));
    };
    for h in &g.out.helpers {
        note(h, &mut named, &mut text);
    }
    let names_it = |named: &BTreeSet<String>, text: &str, key: &str| -> bool {
        if key.chars().all(|c| c.is_alphanumeric() || c == '_') {
            named.contains(key)
        } else {
            text.contains(&compact(key))
        }
    };
    for (i, (k, t)) in keyed.iter().enumerate() {
        let root = match k {
            book::ItemKey::Value(n) => exported.contains(n),
            book::ItemKey::Defines(ds) => ds.iter().any(|d| {
                exported.contains(d)
                    || exported
                        .iter()
                        .any(|e| graph_compiler::book::lower::upper_camel(e) == *d)
            }),
        };
        if root {
            written[i] = true;
            note(t, &mut named, &mut text);
        }
    }
    loop {
        let mut more = false;
        for (i, (k, t)) in keyed.iter().enumerate() {
            if written[i] {
                continue;
            }
            if let book::ItemKey::Defines(ds) = k {
                if ds.iter().any(|d| names_it(&named, &text, d)) {
                    written[i] = true;
                    more = true;
                    note(t, &mut named, &mut text);
                }
            }
        }
        if !more {
            break;
        }
    }
    // the items of an included file in a module of its own, `use`d from the top unless the
    // program defines the same name there
    let mut items = Vec::new();
    let mut modules: BTreeMap<String, (Vec<TokenStream>, Vec<String>)> = BTreeMap::new();
    let mut top_names: BTreeSet<String> = BTreeSet::new();
    for ((k, t), w) in keyed.into_iter().zip(written) {
        if !w {
            continue;
        }
        let m = match &k {
            book::ItemKey::Defines(ds) => ds.iter().find_map(|d| d.strip_prefix("mod:")),
            _ => None,
        };
        match m {
            Some(m) => {
                let e = modules.entry(m.to_string()).or_default();
                e.0.push(t);
                if let book::ItemKey::Defines(ds) = &k {
                    e.1.extend(
                        ds.iter()
                            .filter(|d| !d.starts_with("mod:") && !d.contains(':'))
                            .cloned(),
                    );
                }
            }
            None => {
                if let book::ItemKey::Defines(ds) = &k {
                    top_names.extend(ds.iter().cloned());
                }
                if let book::ItemKey::Value(v) = &k {
                    top_names.insert(v.clone());
                }
                items.push(t);
            }
        }
    }
    // the included files' modules: a path that starts with one is the expansion's own
    let module_names: BTreeSet<String> = modules.keys().cloned().collect();
    for (m, (its, names)) in modules {
        let mi = format_ident!("{}", m);
        // the names its items define that something in it makes (a `Look` only when made)
        let mut made = BTreeSet::new();
        for t in &its {
            let mut it = t.clone().into_iter().peekable();
            let mut prev_kw = false;
            while let Some(tt) = it.next() {
                if let proc_macro2::TokenTree::Ident(i) = &tt {
                    let s = i.to_string();
                    if prev_kw {
                        made.insert(s.clone());
                    }
                    prev_kw = s == "struct" || s == "enum" || s == "trait" || s == "type";
                } else {
                    prev_kw = false;
                }
            }
        }
        let uses: Vec<Ident> = names
            .iter()
            .filter(|n| made.contains(*n) && !top_names.contains(*n))
            .map(|n| format_ident!("{}", n))
            .collect();
        // inside the module its own items are named without its name
        let shifted = its
            .iter()
            .map(|t| shift_relative(without_module(t.clone(), &m), 1));
        // like a struct's module: what it names of the expansion's items is imported by name
        // (`narrow_super_glob`), and what is read outside it is named there
        let reexport = if uses.is_empty() {
            quote!()
        } else {
            quote!(pub use #mi::{#(#uses),*};)
        };
        items.push(quote! {
            /// The items of the included file of this name: a name of it is also a name of
            /// another file of the program, and Rust keeps the two apart so.
            pub mod #mi {
                use super::*;
                #(#shifted)*
            }
            #reexport
        });
    }
    // what no struct's module holds (the structs' helpers are in their modules)
    // (a step two structs make the same way is written once for both by `tidy`'s
    // `share_fns`)
    let helpers = std::mem::take(&mut g.out.helpers);
    let _ = std::mem::take(&mut g.out.emitted);
    c.exports = exports;
    // only for Rust tooling (`cfg(rust_analyzer)`): the navigation, and what got no Rust
    // item and why, in a block of their own so that two expansions in one module do not meet
    let tooling = if nav {
        let anchors = nav::book_anchors(&c.items);
        quote! {
            const _: () = {
                #notes_item
                #anchors
            };
        }
    } else {
        quote!()
    };
    // a struct's module imports what it names of the expansion's own items, by name; it
    // takes all of the invocation's names only where it names a Rust item by a relative path
    let mut defined = BTreeSet::new();
    for it in items.iter().chain(&helpers) {
        defined_names(it.clone(), &mut defined);
    }
    // an included file's module is named by the items that read its items
    defined.extend(module_names.iter().cloned());
    let roots = [
        "crate",
        "self",
        "super",
        "std",
        "core",
        "alloc",
        "graph_std",
        "graph_runtime",
    ];
    let relative: BTreeSet<String> =
        g.cx.extern_fns
            .iter()
            .map(|f| &f.tokens)
            .chain(g.cx.extern_tys.iter().map(|t| &t.tokens))
            .filter_map(|ts| match ts.clone().into_iter().next() {
                Some(proc_macro2::TokenTree::Ident(i)) => Some(i.to_string()),
                _ => None,
            })
            .filter(|n| {
                !roots.contains(&n.as_str()) && !defined.contains(n) && !module_names.contains(n)
            })
            .collect();
    let n_items = items.len();
    let mut all = home_items(items.into_iter().chain(helpers).collect());
    let helpers = all.split_off(n_items.min(all.len()));
    let items: Vec<TokenStream> = all
        .into_iter()
        .map(|it| book::add_docs(narrow_super_glob(it, &defined, &relative), &docs))
        .collect();
    // (round 5) what the program exports by name is kept whatever names it
    let roots: BTreeSet<String> = exported
        .iter()
        .flat_map(|e| [e.clone(), graph_compiler::book::lower::upper_camel(e)])
        .collect();
    tidy::ROOTS.with(|r| *r.borrow_mut() = roots);
    tidy::INLINING.with(|i| i.set(g.cx.inlining.once == graph_compiler::Naming::Inlined));
    let out = tidy::tidy(
        quote! {
            #(#items)*
            #(#helpers)*
            #tooling
        },
        &g.in_place_fns,
    );
    tidy::ROOTS.with(|r| r.borrow_mut().clear());
    tidy::INLINING.with(|i| i.set(true));
    Ok(out)
}

/// (round 5) A choice the compiler named by where it is made (`ParsePortResult`), read by
/// Rust through a field of a visible struct, is named for that field (`PortParserResult`),
/// as `one`'s `x` is `OneX` (README, "Conventions" 2): what Rust reads names it.
fn output_choice_names(c: &mut Compiled, exports: &[Export]) {
    let exported: BTreeSet<String> = c.items.exported.iter().map(|e| e.name.name.to_string()).collect();
    let mut taken: BTreeSet<String> = c.items.stores.iter().map(|s| s.name.to_string()).collect();
    for e in exports {
        let Export::Graph(ge) = e else { continue };
        if !exported.contains(&ge.name) {
            continue;
        }
        for l in &ge.listed {
            let graph_compiler::Shape::Out(o) = &l.shape else { continue };
            let Desc::Extern(x) = &*ge.outputs[*o].desc else { continue };
            let Some(si) = c.items.stores.iter().position(|s| s.ty == x.id && s.auto && s.ext.is_none()) else {
                continue;
            };
            // (read through one field only: else it keeps the name of where it is made)
            let readers = exports
                .iter()
                .filter_map(|e| match e {
                    Export::Graph(g) if exported.contains(&g.name) => Some(g),
                    _ => None,
                })
                .flat_map(|g| g.outputs.iter().filter(|o| matches!(&*o.desc, Desc::Extern(y) if y.id == x.id)))
                .count();
            if readers != 1 {
                continue;
            }
            let name = format!("{}{}", ge.rust_name, graph_compiler::book::lower::upper_camel(&l.name));
            if taken.contains(&name) {
                continue;
            }
            taken.insert(name.clone());
            let st = &mut c.items.stores[si];
            st.name = name.clone();
            let id = st.ty;
            let tokens = Ident::new(&name, st.span).into_token_stream();
            c.cx.extern_tys[id] = Rc::new(graph_compiler::value::ExternTy { id, name: name.clone(), path: name, tokens });
        }
    }
}

/// The names of the enums these tokens define (`enum Size { … }`).
pub(crate) fn enum_names(ts: TokenStream, out: &mut BTreeSet<String>) {
    use proc_macro2::TokenTree as T;
    let mut prev_enum = false;
    for t in ts {
        match t {
            T::Ident(i) => {
                if prev_enum {
                    out.insert(i.to_string());
                }
                prev_enum = i == "enum";
            }
            T::Group(g) => {
                enum_names(g.stream(), out);
                prev_enum = false;
            }
            _ => prev_enum = false,
        }
    }
}

/// The names of items these tokens use: every identifier, but the name of an alternative
/// (a variant in an `enum`'s body, and `V` in `E::V` for an enum `E` of `enums`), and those
/// of an attribute (`#[derive(Clone, Default)]` names traits, not items: a known struct the
/// program calls `Default` is no more used for it).
pub(crate) fn item_uses(ts: TokenStream, enums: &BTreeSet<String>, out: &mut BTreeSet<String>) {
    use proc_macro2::TokenTree as T;
    let toks: Vec<T> = ts.into_iter().collect();
    let mut i = 0;
    let mut prev_enum = false;
    while i < toks.len() {
        // (an attribute, `#[…]` or `#![…]`: passed over)
        if matches!(&toks[i], T::Punct(p) if p.as_char() == '#') {
            let j = if matches!(toks.get(i + 1), Some(T::Punct(p)) if p.as_char() == '!') { i + 2 } else { i + 1 };
            if matches!(toks.get(j), Some(T::Group(g)) if g.delimiter() == proc_macro2::Delimiter::Bracket) {
                i = j + 1;
                prev_enum = false;
                continue;
            }
        }
        match &toks[i] {
            T::Ident(id) => {
                let s = id.to_string();
                out.insert(s.clone());
                if prev_enum {
                    // `enum Name<…> { … }`: the body's variants
                    if let Some(j) = toks[i + 1..]
                        .iter()
                        .position(|t| matches!(t, T::Group(g) if g.delimiter() == proc_macro2::Delimiter::Brace))
                    {
                        for t in &toks[i + 1..i + 1 + j] {
                            if let T::Group(g) = t {
                                item_uses(g.stream(), enums, out);
                            } else if let T::Ident(x) = t {
                                out.insert(x.to_string());
                            }
                        }
                        if let T::Group(body) = &toks[i + 1 + j] {
                            variant_uses(body.stream(), enums, out);
                        }
                        i += j + 2;
                        prev_enum = false;
                        continue;
                    }
                }
                prev_enum = s == "enum";
                let path_sep = |k: usize| matches!(toks.get(k), Some(T::Punct(p)) if p.as_char() == ':');
                if enums.contains(&s) && path_sep(i + 1) && path_sep(i + 2) && matches!(toks.get(i + 3), Some(T::Ident(_))) {
                    i += 4;
                    continue;
                }
            }
            T::Group(g) => {
                item_uses(g.stream(), enums, out);
                prev_enum = false;
            }
            _ => prev_enum = false,
        }
        i += 1;
    }
}

/// The uses in an enum's body: each variant's payload, not its name (nor its attributes).
fn variant_uses(body: TokenStream, enums: &BTreeSet<String>, out: &mut BTreeSet<String>) {
    use proc_macro2::TokenTree as T;
    let mut at_name = true;
    let mut after_hash = false;
    for t in body {
        match &t {
            T::Punct(p) if p.as_char() == ',' => at_name = true,
            T::Punct(p) if p.as_char() == '#' => after_hash = true,
            T::Group(g) if after_hash && g.delimiter() == proc_macro2::Delimiter::Bracket => after_hash = false,
            T::Ident(_) if at_name => at_name = false,
            T::Group(g) => item_uses(g.stream(), enums, out),
            T::Ident(i) => {
                out.insert(i.to_string());
            }
            _ => {}
        }
    }
}

/// A range of whole numbers as a Rust range pattern (`-128..=127`, `128..`, `..=-1`).
fn range_pattern((lo, hi): (Option<i128>, Option<i128>), _t: IntTy) -> TokenStream {
    let lit = |n: i128| -> TokenStream {
        let l = Literal::i128_unsuffixed(n.abs());
        if n < 0 {
            quote!(-#l)
        } else {
            quote!(#l)
        }
    };
    match (lo, hi) {
        (Some(l), Some(h)) if l == h => lit(l),
        (Some(l), Some(h)) => {
            let (l, h) = (lit(l), lit(h));
            quote!(#l..=#h)
        }
        (Some(l), None) => {
            let l = lit(l);
            quote!(#l..)
        }
        (None, Some(h)) => {
            let h = lit(h);
            quote!(..=#h)
        }
        (None, None) => quote!(_),
    }
}

/// The first output a listed field is made of.
fn first_out(s: &graph_compiler::Shape) -> Option<usize> {
    match s {
        graph_compiler::Shape::Out(o) => Some(*o),
        graph_compiler::Shape::Struct { fields, .. } => fields.iter().filter_map(|f| first_out(&f.1)).min(),
    }
}

/// A program's name as a Rust constant's (`Window` → `WINDOW`, `cal.offset` → `CAL_OFFSET`).
pub(crate) fn upper_snake(n: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in n.chars() {
        if c.is_ascii_uppercase() && prev_lower {
            out.push('_');
        }
        prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        if c.is_alphanumeric() {
            out.extend(c.to_uppercase());
        } else {
            out.push('_');
        }
    }
    out
}

/// The size and sign of a Rust integer type.
fn int_bits(t: IntTy) -> (u32, bool) {
    match t {
        IntTy::I8 => (8, true),
        IntTy::I16 => (16, true),
        IntTy::I32 => (32, true),
        IntTy::I64 => (64, true),
        IntTy::I128 => (128, true),
        IntTy::U8 => (8, false),
        IntTy::U16 => (16, false),
        IntTy::U32 => (32, false),
        IntTy::U64 => (64, false),
    }
}

/// A plain type's Rust type.
fn plain_ty(t: &graph_compiler::book::lower::PlainTy) -> TokenStream {
    use graph_compiler::book::lower::PlainTy;
    match t {
        PlainTy::Int(i) => i.name().parse().unwrap(),
        PlainTy::F64 => quote!(f64),
        PlainTy::F32 => quote!(f32),
        PlainTy::Str => quote!(&'static str),
        PlainTy::Bool => quote!(bool),
        PlainTy::Named(n) => format_ident!("{}", n).into_token_stream(),
        PlainTy::Array(e, n) => {
            let (e, n) = (plain_ty(e), Literal::usize_unsuffixed(*n));
            quote!([#e; #n])
        }
        PlainTy::Ratio(i) => {
            let i: TokenStream = i.name().parse().unwrap();
            quote!(::graph_std::Ratio<#i>)
        }
    }
}

/// The Rust name of a plain type's field: in snake case (`a` for `A`) unless another field
/// of the type has that name.
fn plain_field(fields: &[(String, graph_compiler::book::lower::PlainTy)], f: &str) -> Ident {
    // an entry kept in a plain type, `["u1"]` or `[0]` (OPEN_QUESTIONS 159), is named by its
    // key as a field of that name would be
    let key;
    let f = match graph_syntax::book::entry_key(f) {
        Some(graph_syntax::book::EntryKey::Text(t)) | Some(graph_syntax::book::EntryKey::Number(t)) => {
            key = t.to_string();
            key.as_str()
        }
        None => f,
    };
    // a name that is a number (`s[i for [i, n] in pairs]: n`) is not a Rust name: `_0`,
    // with more `_` while another field has that name
    if f.chars().all(|c| c.is_ascii_digit()) && !f.is_empty() {
        let mut n = format!("_{f}");
        while fields.iter().any(|x| x.0 == n) {
            n.insert(0, '_');
        }
        return format_ident!("{}", n);
    }
    let lower = f.to_lowercase();
    if lower != f && !fields.iter().any(|x| x.0 == lower) {
        format_ident!("{}", lower)
    } else {
        format_ident!("{}", f)
    }
}

/// Whether values of a plain type hold no float (so it derives `Eq` and `Hash`).
fn plain_no_float(
    t: &graph_compiler::book::lower::PlainTy,
    types: &[graph_compiler::book::lower::PlainType],
    depth: u32,
) -> bool {
    use graph_compiler::book::lower::PlainTy;
    match t {
        PlainTy::F64 | PlainTy::F32 => false,
        PlainTy::Array(e, _) => plain_no_float(e, types, depth),
        PlainTy::Named(n) if depth < 16 => types
            .iter()
            .find(|x| &x.name == n)
            .is_none_or(|x| x.fields.iter().all(|f| plain_no_float(&f.1, types, depth + 1))),
        _ => true,
    }
}

/// A known value of a plain type as a `const` expression; a struct value equal to one in
/// `named` is written as that one's name.
fn plain_val(
    v: &graph_compiler::book::lower::PlainVal,
    types: &[graph_compiler::book::lower::PlainType],
    want: Option<&graph_compiler::book::lower::PlainTy>,
    named: &[(String, TokenStream)],
) -> TokenStream {
    use graph_compiler::book::lower::{PlainTy, PlainVal};
    let int = |n: &num_bigint::BigInt| -> TokenStream {
        let i: i128 = n.try_into().unwrap_or(0);
        let l = Literal::i128_unsuffixed(i.abs());
        if i < 0 {
            quote!(-#l)
        } else {
            quote!(#l)
        }
    };
    match v {
        // a number in a `Ratio` field: made in lowest terms, as it is kept
        PlainVal::Scalar(Value::Num(n)) if matches!(want, Some(PlainTy::Ratio(_))) || !is_whole(n) => {
            let (p, q) = (int(n.numer()), int(n.denom()));
            quote!(::graph_std::Ratio::new_raw(#p, #q))
        }
        PlainVal::Scalar(Value::Num(n)) => int(&n.to_integer()),
        PlainVal::Scalar(Value::F64(f)) => quote!(#f),
        PlainVal::Scalar(Value::F32(f)) => quote!(#f),
        PlainVal::Scalar(Value::Str(t)) => {
            let t: &str = t;
            quote!(#t)
        }
        PlainVal::Scalar(Value::Tag(k, _)) => {
            let t = k.name == "true";
            quote!(#t)
        }
        PlainVal::Scalar(_) => quote!(false),
        PlainVal::List(xs) => {
            let el = match want {
                Some(PlainTy::Array(e, _)) => Some(&**e),
                _ => None,
            };
            let xs = xs.iter().map(|x| plain_val(x, types, el, named));
            quote!([#(#xs),*])
        }
        PlainVal::Struct(n, fs) => {
            let key = format!("{v:?}");
            if let Some((_, e)) = named.iter().find(|x| x.0 == key) {
                return e.clone();
            }
            let def = types.iter().find(|t| &t.name == n);
            let name = format_ident!("{}", n);
            let inits = fs.iter().map(|(f, x)| {
                let want = def
                    .and_then(|d| d.fields.iter().find(|y| &y.0 == f))
                    .map(|y| &y.1);
                let fi = match def {
                    Some(d) => plain_field(&d.fields, f),
                    None => plain_field(&[], f),
                };
                let e = plain_val(x, types, want, named);
                quote!(#fi: #e)
            });
            quote!(#name { #(#inits),* })
        }
    }
}

/// Records a struct value written at `at`, and each struct value in it at its field's path,
/// for `plain_val` to name.
fn plain_record(
    v: &graph_compiler::book::lower::PlainVal,
    types: &[graph_compiler::book::lower::PlainType],
    at: TokenStream,
    named: &mut Vec<(String, TokenStream)>,
) {
    use graph_compiler::book::lower::PlainVal;
    let PlainVal::Struct(n, fs) = v else { return };
    let key = format!("{v:?}");
    if named.iter().any(|x| x.0 == key) {
        return;
    }
    named.push((key, at.clone()));
    let def = types.iter().find(|t| &t.name == n);
    for (f, x) in fs {
        let fi = match def {
            Some(d) => plain_field(&d.fields, f),
            None => plain_field(&[], f),
        };
        plain_record(x, types, quote!(#at.#fi), named);
    }
}

/// Known structs of no store: a plain struct for each of their types, and a constant each.
fn plain_items(b: &graph_compiler::book::lower::BookItems) -> Vec<(book::ItemKey, TokenStream)> {
    use graph_compiler::book::lower::PlainVal;
    let ty = plain_ty;
    let val = |v: &PlainVal, b: &graph_compiler::book::lower::BookItems, want| plain_val(v, &b.plain_types, want, &[]);
    let mut out = Vec::new();
    for t in &b.plain_types {
        let name = Ident::new(&t.name, t.span);
        let fs = t.fields.iter().map(|(f, x)| {
            let (f, x) = (plain_field(&t.fields, f), ty(x));
            quote!(pub #f: #x)
        });
        // (a field whose name in snake case is another's keeps its own)
        let allow = if t
            .fields
            .iter()
            .any(|(f, _)| plain_field(&t.fields, f) == f.as_str() && f.chars().any(|c| c.is_uppercase()))
        {
            quote!(#[allow(non_snake_case)])
        } else {
            quote!()
        };
        let eq = if t.fields.iter().all(|f| plain_no_float(&f.1, &b.plain_types, 0)) {
            quote!(Eq, Hash,)
        } else {
            quote!()
        };
        out.push((
            book::ItemKey::Defines(vec![t.name.to_string()]),
            quote! {
                /// The type of known values of the program (their fields as written).
                #[derive(Clone, Copy, Debug, PartialEq, #eq)]
                #allow
                pub struct #name { #(#fs,)* }
            },
        ));
    }
    // a value written out once: where another constant holds the same value, its name
    let mut named: Vec<(String, Ident)> = Vec::new();
    for c in &b.plain_consts {
        let name = Ident::new(&c.name, c.span);
        let PlainVal::Struct(t, _) = &c.value else {
            continue;
        };
        let t = format_ident!("{}", t);
        let mut e = val(&c.value, b, None).to_string();
        for (text, n) in &named {
            e = e.replace(text.as_str(), &n.to_string());
        }
        let e: TokenStream = e.parse().unwrap();
        named.push((val(&c.value, b, None).to_string(), name.clone()));
        out.push((
            book::ItemKey::Value(c.name.to_string()),
            quote! {
                #[allow(non_upper_case_globals)]
                pub const #name: #t = #e;
            },
        ));
    }
    out
}

/// The run-time steps of a program's structs Rust runs that read no input: each would be the
/// same at every settle, so the compiler should have worked it out (the designer: "write the
/// Rust in such a way that it can const fold everything"). For tests; empty is right.
pub fn constant_steps(ts: TokenStream) -> Result<Vec<String>, Error> {
    let c = Source::tokens(ts).lower()?;
    let mut out = Vec::new();
    for e in &c.exports {
        let Export::Graph(g) = e else { continue };
        let roots: Vec<TermId> = g.outputs.iter().map(|o| o.term).collect();
        let p = plan(&c.cx, &roots, &BTreeSet::new());
        for t in &p.order {
            // a known struct value put into its store (a constant written in Rust, made once
            // at the first settle: `Store::make` is not `const` for every store) is not a step
            if is_known_value(&c.cx, *t) {
                continue;
            }
            if !reads_input(&c.cx, *t, &mut BTreeSet::new()) {
                let what = match &c.cx.terms[*t as usize] {
                    Term::Cast(x) => format!("Cast of {:?}", c.cx.terms[*x as usize]),
                    other => format!("{other:?}"),
                };
                out.push(format!("{}: {what}", g.rust_name));
            }
        }
    }
    Ok(out)
}

fn reads_input(cx: &Cx, t: TermId, seen: &mut BTreeSet<TermId>) -> bool {
    if !seen.insert(t) {
        return false;
    }
    match &cx.terms[t as usize] {
        Term::Port(_) | Term::Param(..) | Term::Sym(_) => true,
        Term::Each(_, tpl, args) => {
            args.iter().any(|a| reads_input(cx, *a, seen))
                || cx.templates[*tpl]
                    .captured
                    .iter()
                    .any(|a| reads_input(cx, *a, seen))
        }
        Term::Call(_, args) => args.iter().any(|a| reads_input(cx, *a, seen)),
        other => other.children().iter().any(|k| reads_input(cx, *k, seen)),
    }
}

fn is_known_value(cx: &Cx, t: TermId) -> bool {
    match &cx.terms[t as usize] {
        Term::Const(_) => true,
        Term::Cast(x) => is_known_value(cx, *x),
        Term::MkRecord(es) => es.iter().all(|(_, e)| is_known_value(cx, *e)),
        Term::Prim(Op::Push, a) => a.iter().all(|e| is_known_value(cx, *e)),
        _ => false,
    }
}

/// The least and the greatest value of an integer type.
fn int_bounds(t: IntTy) -> (i128, i128) {
    match t {
        IntTy::I8 => (i8::MIN as i128, i8::MAX as i128),
        IntTy::I16 => (i16::MIN as i128, i16::MAX as i128),
        IntTy::I32 => (i32::MIN as i128, i32::MAX as i128),
        IntTy::I64 => (i64::MIN as i128, i64::MAX as i128),
        IntTy::I128 => (i128::MIN, i128::MAX),
        IntTy::U8 => (0, u8::MAX as i128),
        IntTy::U16 => (0, u16::MAX as i128),
        IntTy::U32 => (0, u32::MAX as i128),
        IntTy::U64 => (0, u64::MAX as i128),
    }
}

/// The identifiers in some tokens.
/// The pieces of a format's text between its holes (`{{` kept doubled), and each hole's `{…}`.
fn format_split(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut pieces, mut specs, mut cur) = (Vec::new(), Vec::new(), String::new());
    let cs: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        match (cs[i], cs.get(i + 1)) {
            ('{', Some('{')) | ('}', Some('}')) => {
                cur.push(cs[i]);
                cur.push(cs[i]);
                i += 2;
            }
            ('{', _) => {
                let mut spec = String::from("{");
                i += 1;
                while i < cs.len() && cs[i] != '}' {
                    spec.push(cs[i]);
                    i += 1;
                }
                spec.push('}');
                i += 1;
                pieces.push(std::mem::take(&mut cur));
                specs.push(spec);
            }
            (c, _) => {
                cur.push(c);
                i += 1;
            }
        }
    }
    pieces.push(cur);
    (pieces, specs)
}

/// The key of the shared lookup named `id`.
fn ge_key(shared: &[((TermId, TermId), Ident)], id: &Ident) -> TermId {
    shared
        .iter()
        .find(|(_, i)| i == id)
        .map(|((_, k), _)| *k)
        .unwrap()
}

/// Where in the program a door test's refusal points: the site of the refusal constant it
/// returns (`Err(Self::NAME)`).
fn refusal_key(ts: &TokenStream, sites: &BTreeMap<String, (u64, u64)>) -> (u64, u64) {
    let mut found = (u64::MAX, u64::MAX);
    for t in ts.clone() {
        let k = match t {
            proc_macro2::TokenTree::Group(g) => refusal_key(&g.stream(), sites),
            proc_macro2::TokenTree::Ident(i) => sites
                .get(&i.to_string())
                .copied()
                .unwrap_or((u64::MAX, u64::MAX)),
            _ => continue,
        };
        found = found.min(k);
    }
    found
}

/// `"pre{}post"` with no other hole (and no braces written double): the two texts.
fn one_hole(text: &str) -> Option<(String, String)> {
    let i = text.find("{}")?;
    let (pre, post) = (&text[..i], &text[i + 2..]);
    if pre.contains(['{', '}']) || post.contains(['{', '}']) {
        return None;
    }
    Some((pre.to_string(), post.to_string()))
}

/// A regex that is one text written out, with `.*` before it, after it, both or neither,
/// under `(?s)` (so that `.` is any character): whether anything may come before, the text,
/// and whether anything may come after. `None` for any other regex.
fn literal_regex(re: &str) -> Option<(bool, String, bool)> {
    let body = re.strip_prefix("(?s)")?;
    let (before, body) = match body.strip_prefix(".*") {
        Some(b) => (true, b),
        None => (false, body),
    };
    // a trailing `.*` that is not an escaped dot followed by a star
    let (after, body) = match body.strip_suffix(".*") {
        Some(b) if !ends_with_odd_backslashes(b) => (true, b),
        _ => (false, body),
    };
    let mut lit = String::new();
    let mut cs = body.chars();
    while let Some(c) = cs.next() {
        match c {
            '\\' => {
                let n = cs.next()?;
                // an escaped punctuation character is itself; `\n`, `\d`, `\b`, … are not
                if n.is_ascii_alphanumeric() {
                    return None;
                }
                lit.push(n);
            }
            '.' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$' => return None,
            c => lit.push(c),
        }
    }
    Some((before, lit, after))
}

/// (round 5) A regex that is a fixed number of ASCII characters, each a character or a class
/// of them (`[A-Z]{3}`, `[a-z][0-9]`), as the slice pattern of each byte (`b'A'..=b'Z'`):
/// what it matches from the first character to the last. `None` for any other regex (a
/// class that may match a character outside ASCII, `\d`, `.`, a repeat of no fixed count).
fn byte_pattern(re: &str) -> Option<Vec<TokenStream>> {
    let body = re.strip_prefix("(?s)").unwrap_or(re);
    let cs: Vec<char> = body.chars().collect();
    let byte = |c: char| -> Option<TokenStream> { c.is_ascii().then(|| Literal::byte_character(c as u8).into_token_stream()) };
    let mut out: Vec<TokenStream> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let atom: TokenStream = match cs[i] {
            '[' => {
                let mut j = i + 1;
                if cs.get(j) == Some(&'^') {
                    return None;
                }
                let mut alts: Vec<TokenStream> = Vec::new();
                while cs.get(j)? != &']' || j == i + 1 {
                    let a = match cs[j] {
                        '\\' => {
                            j += 1;
                            let n = *cs.get(j)?;
                            if n.is_ascii_alphanumeric() {
                                return None;
                            }
                            n
                        }
                        '[' => return None,
                        c => c,
                    };
                    if cs.get(j + 1) == Some(&'-') && cs.get(j + 2).is_some_and(|c| *c != ']') {
                        let b = *cs.get(j + 2)?;
                        if b == '\\' || b == '[' || !(a.is_ascii() && b.is_ascii()) || a > b {
                            return None;
                        }
                        let (x, y) = (byte(a)?, byte(b)?);
                        alts.push(quote!(#x..=#y));
                        j += 3;
                    } else {
                        let x = byte(a)?;
                        alts.push(x);
                        j += 1;
                    }
                }
                i = j + 1;
                if alts.is_empty() {
                    return None;
                }
                quote!(#(#alts)|*)
            }
            '\\' => {
                let n = *cs.get(i + 1)?;
                if n.is_ascii_alphanumeric() {
                    return None;
                }
                i += 2;
                byte(n)?
            }
            '.' | '+' | '*' | '?' | '(' | ')' | '|' | ']' | '{' | '}' | '^' | '$' => return None,
            c => {
                i += 1;
                byte(c)?
            }
        };
        // a fixed count, `{n}`
        let mut n = 1usize;
        if cs.get(i) == Some(&'{') {
            let close = cs[i..].iter().position(|c| *c == '}')? + i;
            let digits: String = cs[i + 1..close].iter().collect();
            n = digits.parse().ok()?;
            i = close + 1;
        }
        for _ in 0..n {
            out.push(atom.clone());
        }
        if out.len() > 16 {
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

fn ends_with_odd_backslashes(s: &str) -> bool {
    s.chars().rev().take_while(|c| *c == '\\').count() % 2 == 1
}

#[cfg(test)]
mod literal_regex_tests {
    use super::literal_regex;

    #[test]
    fn a_text_written_out_with_anything_around_it() {
        assert_eq!(literal_regex(r"(?s)\.rs"), Some((false, ".rs".into(), false)));
        assert_eq!(literal_regex(r"(?s)ab.*"), Some((false, "ab".into(), true)));
        assert_eq!(literal_regex(r"(?s).*\.rs"), Some((true, ".rs".into(), false)));
        assert_eq!(literal_regex(r"(?s).*a\+b.*"), Some((true, "a+b".into(), true)));
        assert_eq!(literal_regex(r"(?s).*.*"), Some((true, "".into(), true)));
        // a literal that ends in an escaped dot, then a star: not "anything after"
        assert_eq!(literal_regex(r"(?s)a\.*"), None);
        assert_eq!(literal_regex(r"(?s)a\\.*"), Some((false, "a\\".into(), true)));
    }

    /// (codegen loop 5) A fixed number of ASCII characters, each one of some: one pattern per
    /// byte; anything that may match more or other characters is left to the regex.
    #[test]
    fn a_fixed_run_of_ascii_classes_is_a_byte_pattern() {
        let p = |re: &str| super::byte_pattern(re).map(|v| v.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", "));
        assert_eq!(p("[A-Z]{3}").as_deref(), Some("b'A' ..= b'Z', b'A' ..= b'Z', b'A' ..= b'Z'"));
        assert_eq!(p(r"(?s)a[0-9_]\-").as_deref(), Some("b'a', b'0' ..= b'9' | b'_', b'-'"));
        for re in [r"[^a]", r"\d{2}", r"[a-z]+", r"a{1,2}", r"[é]", r"a.b", r"[a-z]{17}"] {
            assert_eq!(p(re), None, "{re}");
        }
    }

    #[test]
    fn any_other_regex_is_left_to_the_regex() {
        for re in [r"[a-z]+", r"ab.*", r"(?s)a.b", r"(?s)a|b", r"(?s)\d+", r"(?s)a+", r"(?s).+", r"(?s)(ab).*"] {
            assert_eq!(literal_regex(re), None, "{re}");
        }
    }
}

/// `1000`, `65 536`: a number as the book writes one (a space between groups of three past
/// four digits).
fn thousands(n: usize) -> String {
    let d = n.to_string();
    if d.len() <= 4 {
        return d;
    }
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// `ts` with every identifier `from` named `to` (or kept, with no `to`).
fn rename_ident(ts: TokenStream, from: &str, to: Option<&Ident>) -> TokenStream {
    let Some(to) = to else { return ts };
    ts.into_iter()
        .map(|t| match t {
            proc_macro2::TokenTree::Ident(i) if i == from => {
                proc_macro2::TokenTree::Ident(Ident::new(&to.to_string(), i.span()))
            }
            proc_macro2::TokenTree::Group(g) => {
                let mut n = proc_macro2::Group::new(g.delimiter(), rename_ident(g.stream(), from, Some(to)));
                n.set_span(g.span());
                proc_macro2::TokenTree::Group(n)
            }
            other => other,
        })
        .collect()
}


/// Whether `name` is only walked, counted or read at a place in these tokens (`c0.iter()`,
/// `(c0).len()`, `c0.get(i)`): what a slice does as a run-time vector does.
fn slice_reads_only(ts: &TokenStream, name: &str) -> bool {
    use proc_macro2::{Delimiter, TokenTree};
    const READS: &[&str] = &["iter", "len", "is_empty", "get", "first", "last", "contains"];
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    let method_after = |i: usize| {
        matches!(v.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '.')
            && matches!(v.get(i + 2), Some(TokenTree::Ident(m)) if READS.contains(&m.to_string().as_str()))
            && matches!(v.get(i + 3), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis)
    };
    v.iter().enumerate().all(|(i, t)| match t {
        TokenTree::Ident(id) if id == name => method_after(i),
        TokenTree::Group(g) => {
            let alone: Vec<TokenTree> = g.stream().into_iter().collect();
            if g.delimiter() == Delimiter::Parenthesis
                && matches!(alone.as_slice(), [TokenTree::Ident(id)] if id == name)
            {
                method_after(i)
            } else {
                slice_reads_only(&g.stream(), name)
            }
        }
        _ => true,
    })
}

/// Whether each `name` in the tokens is followed by a `.` (a field or method of it read):
/// an owned value reads there as one given by reference does.
fn only_dotted(ts: &TokenStream, name: &str) -> bool {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    v.iter().enumerate().all(|(i, t)| match t {
        TokenTree::Ident(id) if id == name => {
            matches!(v.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '.')
                && !matches!(v.get(i + 2), Some(TokenTree::Punct(p)) if p.as_char() == '.')
        }
        TokenTree::Group(g) => only_dotted(&g.stream(), name),
        _ => true,
    })
}

/// Each `name` in the tokens as `with`.
pub(crate) fn with_ident(ts: TokenStream, name: &str, with: &TokenStream) -> TokenStream {
    use proc_macro2::{Group, TokenTree};
    ts.into_iter()
        .flat_map(|t| -> Vec<TokenTree> {
            match t {
                TokenTree::Ident(i) if i == name => with.clone().into_iter().collect(),
                TokenTree::Group(g) => {
                    let mut ng = Group::new(g.delimiter(), with_ident(g.stream(), name, with));
                    ng.set_span(g.span());
                    vec![TokenTree::Group(ng)]
                }
                t => vec![t],
            }
        })
        .collect()
}

/// `let name = e;` where `e` is a value read where it is kept: the name and `e`.
pub(crate) fn let_of_place(ts: &TokenStream) -> Option<(String, TokenStream)> {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    let (Some(TokenTree::Ident(l)), Some(TokenTree::Ident(n)), Some(TokenTree::Punct(eq)), Some(TokenTree::Punct(semi))) =
        (v.first(), v.get(1), v.get(2), v.last())
    else {
        return None;
    };
    if l != "let" || eq.as_char() != '=' || semi.as_char() != ';' || v.len() < 5 {
        return None;
    }
    if v[3..v.len() - 1].iter().any(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ';' || p.as_char() == '=')) {
        return None;
    }
    let e: TokenStream = v[3..v.len() - 1].iter().cloned().collect();
    (tidy::is_place_tokens(&e) || tidy::is_slice_of_place(&e)).then(|| (n.to_string(), e))
}

/// (codegen loop 6) Whether an automaton over the classes of members accepts exactly the
/// lists with a member of some classes (`Some((classes, true))`: a walk's `any`), or exactly
/// those whose every member is of some classes (`Some((classes, false))`: `all`).
fn dfa_any(d: &graph_compiler::cx::Dfa) -> Option<(Vec<u32>, bool)> {
    let k = d.classes;
    if k < 2 || k > 8 {
        return None;
    }
    // for each set of classes `s` (a mask): every reachable state is "one of `s` has come" or
    // not, its start not, and acceptance is that
    for mask in 1u32..(1 << k) - 1 {
        for want in [true, false] {
            let mut seen: std::collections::BTreeMap<u32, bool> = std::collections::BTreeMap::new();
            let mut stack = vec![(d.start, false)];
            let mut ok = true;
            while let Some((q, came)) = stack.pop() {
                match seen.get(&q) {
                    Some(c) if *c == came => continue,
                    Some(_) => {
                        ok = false;
                        break;
                    }
                    None => {}
                }
                seen.insert(q, came);
                // any: accepted once one has come; all: accepted while none of the others has
                if d.accept[q as usize] != (came == want) {
                    ok = false;
                    break;
                }
                for c in 0..k {
                    let next = d.table[(q * k + c) as usize];
                    let hit = (mask >> c) & 1 == 1;
                    let came2 = came || if want { hit } else { !hit };
                    stack.push((next, came2));
                }
            }
            if ok {
                let classes: Vec<u32> = (0..k).filter(|c| ((mask >> c) & 1 == 1) == true).collect();
                return Some((classes, want));
            }
        }
    }
    None
}

/// What a template that asks for its own answers works out, in words: a field of a struct
/// that combines with itself (`` `fib`'s `value` ``), or the member of a rule that reads its
/// own members, whose template has no field's name (`` `fib`'s member ``).
pub(crate) fn asked_of(of: &str, field: &str) -> String {
    if field.is_empty() {
        format!("`{of}`'s member")
    } else {
        format!("`{of}`'s `{field}`")
    }
}
