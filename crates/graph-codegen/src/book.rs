//! Code for a program in the book's notation (book sections 10 and 12): the stores of its
//! sets, known values built in `const` code, and reading values kept by a store.
//!
//! What a store is and what generated code does with it is `crates/graph-std/DESIGN.md`:
//! for each struct set an `XLook<'a>` and `XParts` made from the definition, the default
//! `struct X` of its stored fields (unless `X.build.rust: "path";` names another store), `impl
//! Store`, and `impl FromKnown`; for a choice the same as enums. Generated code reads a value
//! of a store only through `Store::look`.

use super::*;
use graph_compiler::book::lower::{BookItems, StoreKind};

/// A field of a store's struct worked out from its stored fields, as Rust has it: an
/// associated constant (and its type), or a method (its type, and whether it is `const`).
#[derive(Clone)]
pub enum FieldFn {
    Const(Ident, TokenStream),
    Method(Ident, TokenStream, bool),
}

impl FieldFn {
    fn ty(&self) -> &TokenStream {
        match self {
            FieldFn::Const(_, t) | FieldFn::Method(_, t, _) => t,
        }
    }
}

/// (round 5) The arms after a variant's: every other value `be`, or, when `be` is itself a
/// `match` on the same value (a choice of the same term, worked out once), its arms, so the
/// value is matched once.
fn rest_arms(be: &TokenStream, xe: &TokenStream) -> TokenStream {
    use proc_macro2::{Delimiter, TokenTree as T};
    let mut toks: Vec<T> = be.clone().into_iter().collect();
    while let [T::Group(g)] = toks.as_slice() {
        if g.delimiter() != Delimiter::Parenthesis && g.delimiter() != Delimiter::None {
            break;
        }
        toks = g.stream().into_iter().collect();
    }
    if let (Some(T::Ident(m)), Some(T::Group(body))) = (toks.first(), toks.last()) {
        if m == "match" && body.delimiter() == Delimiter::Brace && toks.len() >= 3 {
            let scrutinee: TokenStream = toks[1..toks.len() - 1].iter().cloned().collect();
            if scrutinee.to_string() == xe.to_string() {
                return body.stream();
            }
        }
    }
    quote!(_ => #be)
}

/// What the generator needs to know about one store while writing expressions.
#[derive(Clone)]
pub struct StoreInfo {
    /// The Rust name of the store's `Look` and `Parts` (`{name}Look`).
    pub name: String,
    pub kind: InfoKind,
    /// A struct store's fields' sets, by name.
    pub field_descs: BTreeMap<String, Rc<Desc>>,
    /// Chosen by the compiler (not `Name.build.rust: "path"`): a plain Rust struct or enum, its own
    /// look (`Look = &Self`) and its own parts (`Parts = Self`).
    pub plain: bool,
    /// The Rust module it is written in (the included file that defines it), if any.
    pub module: Option<String>,
}

#[derive(Clone)]
pub enum InfoKind {
    /// Field names, and for each the `extern_tys` index of its store, if it has one.
    Struct(Vec<(String, Option<usize>)>),
    /// Variant names, and each alternative's `extern_tys` index.
    Enum(Vec<(Ident, usize)>),
    /// A list store, with the set of its members (numbers, Bools or texts).
    List(Rc<Desc>),
    /// `Option<T>`: `T | None`.
    Option(Rc<Desc>),
    /// A value or one of some tags, or a choice of values of different Rust types: an enum
    /// with a variant for each kind of value (`Value(T)` when there is one, else `Int32(i32)`,
    /// `Str(String)`, …) and one variant per tag id.
    Choice(Vec<(String, Rc<Desc>)>, Vec<(String, usize)>),
    /// One of some known structs: field-less variants.
    Known(Vec<Ident>),
    /// A map store (`HashMapStore`), or a set store (`HashSetStore`, no value).
    Map(Option<Rc<Desc>>),
}

pub fn infos(b: &BookItems) -> BTreeMap<usize, StoreInfo> {
    let mut out = BTreeMap::new();
    for s in &b.stores {
        let kind = match &s.kind {
            StoreKind::Struct { fields } => InfoKind::Struct(
                fields
                    .iter()
                    .map(|f| (f.name.clone(), f.store.map(|i| b.stores[i].ty)))
                    .collect(),
            ),
            StoreKind::Enum { alts } => InfoKind::Enum(
                alts.iter()
                    .map(|(n, sp, i)| (Ident::new(n, *sp), b.stores[*i].ty))
                    .collect(),
            ),
            StoreKind::List { elem } => InfoKind::List(elem.clone()),
            StoreKind::Option { inner } => InfoKind::Option(inner.clone()),
            StoreKind::Choice { values, tags } => InfoKind::Choice(values.clone(), tags.clone()),
            StoreKind::Map { value, .. } => InfoKind::Map(value.clone()),
            StoreKind::Known { alts } => {
                InfoKind::Known(alts.iter().map(|(n, sp)| Ident::new(n, *sp)).collect())
            }
        };
        out.insert(
            s.ty,
            StoreInfo {
                name: s.name.clone(),
                kind,
                plain: s.ext.is_none(),
                module: s.module.clone(),
                field_descs: match &s.kind {
                    StoreKind::Struct { fields } => fields
                        .iter()
                        .map(|f| (f.name.clone(), f.desc.clone()))
                        .collect(),
                    _ => BTreeMap::new(),
                },
            },
        );
    }
    out
}

fn gs() -> TokenStream {
    quote!(::graph_std)
}

impl Gen<'_> {
    fn store_of(&self, t: TermId) -> Option<&StoreInfo> {
        match &*self.cx.term_desc[t as usize] {
            Desc::Extern(e) => self.stores.get(&e.id),
            _ => None,
        }
    }

    /// For a term kept by a choice's store: (its name, the variant names).
    pub(crate) fn enum_store(&self, t: TermId) -> Option<((String,), Vec<Ident>)> {
        let s = self.store_of(t)?;
        match &s.kind {
            InfoKind::Enum(alts) => Some((
                (s.name.clone(),),
                alts.iter().map(|a| a.0.clone()).collect(),
            )),
            _ => None,
        }
    }

    pub(crate) fn struct_store(&self, t: TermId) -> Option<Vec<(String, Option<usize>)>> {
        match &self.store_of(t)?.kind {
            InfoKind::Struct(fs) => Some(fs.clone()),
            _ => None,
        }
    }

    /// The type a store's values are looked at as, by the store's Rust name: the store itself
    /// for a plain one, its `…Look` for a store of the user's own.
    pub(crate) fn look_ty(&self, name: &str) -> TokenStream {
        let st = self.stores.values().find(|s| s.name == name);
        let id = if st.is_some_and(|s| s.plain) {
            format_ident!("{}", name)
        } else {
            format_ident!("{}Look", name)
        };
        Self::in_mod(st.and_then(|s| s.module.clone()), id)
    }

    /// A name of a generated item, by its path when it is written in a file's module.
    fn in_mod(m: Option<String>, id: Ident) -> TokenStream {
        match m {
            Some(m) => {
                let m = format_ident!("{}", m);
                quote!(#m::#id)
            }
            None => quote!(#id),
        }
    }

    /// Whether the store a term is kept by is a plain Rust type (chosen by the compiler).
    pub(crate) fn plain_store(&self, t: TermId) -> bool {
        self.store_of(t).is_some_and(|s| s.plain)
    }

    /// The plain types some other store asks to be `Store`s: the members of a pool, a map, or
    /// a store named with `Name.build.rust: "path"` (a `VecList` of them asks nothing).
    fn plain_needing_store(&self) -> BTreeSet<String> {
        fn idents(ts: TokenStream, out: &mut BTreeSet<String>) {
            for t in ts {
                match t {
                    proc_macro2::TokenTree::Ident(i) => {
                        out.insert(i.to_string());
                    }
                    proc_macro2::TokenTree::Group(g) => idents(g.stream(), out),
                    _ => {}
                }
            }
        }
        let plain: BTreeSet<String> = self
            .stores
            .values()
            .filter(|s| s.plain)
            .map(|s| s.name.clone())
            .collect();
        // (a file's module is a path to a type, not a store)
        let modules: BTreeSet<String> = self
            .stores
            .values()
            .filter_map(|s| s.module.clone())
            .collect();
        let mut out = BTreeSet::new();
        for e in &self.cx.extern_tys {
            let mut ids = BTreeSet::new();
            idents(e.tokens.clone(), &mut ids);
            let asks = ids.iter().any(|i| {
                !plain.contains(i) && !modules.contains(i) && i != "graph_std" && i != "VecList"
            });
            if asks {
                out.extend(ids.intersection(&plain).cloned());
            }
        }
        out
    }

    /// What a store of a struct lets you look at, as a trait of the definition (Q18): each
    /// number, Bool or text it keeps, by the field's name. The plain type answers from its
    /// fields; a store named with `Name.build.rust: "path"` answers from its look (and its look
    /// answers too). Generated code reads those fields through it.
    fn shape_trait(
        &mut self,
        name: &Ident,
        fields: &[graph_compiler::book::lower::StoredField],
        tys: &[TokenStream],
        user: Option<(Ident, TokenStream)>,
        _module: Option<String>,
    ) -> TokenStream {
        let gs = gs();
        let shape = format_ident!("{}Shape", name);
        let (mut sigs, mut own, mut via_look, mut of_look) = (vec![], vec![], vec![], vec![]);
        for (f, t) in fields.iter().zip(tys) {
            if f.store.is_some() {
                continue;
            }
            let n = Ident::new(&f.name, f.span);
            let text = matches!(self.cx.repr_of(&f.desc, f.span), Ok(Repr::Str));
            if text {
                sigs.push(quote!(fn #n(&self) -> &str;));
                own.push(quote!(fn #n(&self) -> &str { &self.#n }));
                of_look.push(quote!(fn #n(&self) -> &str { self.#n }));
                via_look.push(quote!(fn #n(&self) -> &str { #gs::Store::look(self).#n }));
            } else {
                sigs.push(quote!(fn #n(&self) -> #t;));
                own.push(quote!(fn #n(&self) -> #t { self.#n }));
                of_look.push(quote!(fn #n(&self) -> #t { self.#n }));
                via_look.push(quote!(fn #n(&self) -> #t { #gs::Store::look(self).#n }));
            }
        }
        if sigs.is_empty() {
            return quote!();
        }
        let doc =
            format!("What a store of `{name}` lets you look at: each field it keeps, by its name.");
        let def = quote! {
            #[doc = #doc]
            #[allow(non_snake_case)]
            pub trait #shape {
                #(#sigs)*
            }
        };
        match user {
            None => quote! {
                #def
                impl #shape for #name {
                    #(#own)*
                }
            },
            Some((look, ext)) => quote! {
                #def
                impl #shape for #look<'_> {
                    #(#of_look)*
                }
                impl #shape for #ext {
                    #(#via_look)*
                }
            },
        }
    }

    /// A plain type's `Store` impl, written only when another store asks for one.
    fn plain_store_impl(&self, name: &Ident, needs: &BTreeSet<String>) -> TokenStream {
        if !needs.contains(&name.to_string()) {
            return quote!();
        }
        let gs = gs();
        quote! {
            /// The program keeps it in a store that asks its members to be stores.
            impl #gs::Store for #name {
                type Look<'a> = &'a #name;
                type Parts = #name;
                fn look(&self) -> &#name { self }
                fn make(p: #name) -> Self { p }
                fn from_look(l: &#name) -> Self { l.clone() }
            }
        }
    }

    /// The type a store's values are made from: the store itself for a plain one.
    pub(crate) fn parts_ty(&self, name: &str) -> TokenStream {
        let st = self.stores.values().find(|s| s.name == name);
        let id = if st.is_some_and(|s| s.plain) {
            format_ident!("{}", name)
        } else {
            format_ident!("{}Parts", name)
        };
        Self::in_mod(st.and_then(|s| s.module.clone()), id)
    }

    /// A look at the value of `t`: the name it is bound to inside a match arm, or
    /// `Store::look` of it.
    pub(crate) fn look_of(&mut self, t: TermId, cx: &Ctx) -> G<TokenStream> {
        if let Some((_, i)) = self.alt_bind.iter().find(|(x, _)| *x == t) {
            return Ok(quote!(#i));
        }
        let gs = gs();
        // a choice seen as one alternative, outside a match that binds it
        if let Term::Cast(x) = self.cx.terms[t as usize].clone() {
            if let (Some(((name,), vars)), Some(_)) = (self.enum_store(x), self.struct_store(t)) {
                let Desc::Extern(e) = &*self.cx.term_desc[t as usize].clone() else {
                    unreachable!()
                };
                let InfoKind::Enum(alts) = self.store_of(x).unwrap().kind.clone() else {
                    unreachable!()
                };
                let Some(j) = alts.iter().position(|a| a.1 == e.id) else {
                    return bug("an alternative its choice does not have");
                };
                let (look, v) = (self.look_ty(&name), vars[j].clone());
                let xe = self.expr_ref(x, cx)?;
                return Ok(if self.plain_store(x) {
                    quote!((match #xe { #look::#v(__l) => __l, _ => unreachable!("proven to be this alternative") }))
                } else {
                    quote!((match #gs::Store::look(#xe) { #look::#v(__l) => __l, _ => unreachable!("proven to be this alternative") }))
                });
            }
        }
        let e = self.expr_ref(t, cx)?;
        if self.plain_store(t) {
            return Ok(e);
        }
        Ok(quote!(#gs::Store::look(#e)))
    }

    /// `x.k` of a value kept by a struct's store.
    pub(crate) fn store_field(
        &mut self,
        x: TermId,
        k: &Value,
        r: &Repr,
        cx: &Ctx,
    ) -> G<TokenStream> {
        self.store_field_as(x, k, r, false, cx)
    }

    /// `x.k`, a text, borrowed where the struct keeps it (`&*c.author`) when it is a text
    /// of the struct's own: for a reader that only looks at it (a key looked up).
    pub(crate) fn store_text_ref(&mut self, x: TermId, k: &Value, cx: &Ctx) -> G<TokenStream> {
        self.store_field_as(x, k, &Repr::Str, true, cx)
    }

    fn store_field_as(
        &mut self,
        x: TermId,
        k: &Value,
        r: &Repr,
        borrow: bool,
        cx: &Ctx,
    ) -> G<TokenStream> {
        let fields = self.struct_store(x).unwrap();
        let Value::Kw(key) = k else {
            return bug("a field that is not a name");
        };
        let Some((_, fstore)) = fields.iter().find(|f| f.0 == **key) else {
            return bug("a field the store does not keep");
        };
        if borrow && fstore.is_some() {
            let e = self.store_field_as(x, k, r, false, cx)?;
            return Ok(quote!(&(#e)));
        }
        let look = self.look_of(x, cx)?;
        let f = Ident::new(key, Span::call_site());
        let gs = gs();
        match fstore {
            // a plain store holds the field's value: read it out
            Some(_) if self.store_of(x).is_some_and(|s| s.plain) => Ok(quote!(#look.#f.clone())),
            Some(id) => {
                let ty = self.cx.extern_tys[*id].tokens.clone();
                Ok(quote!(<#ty as #gs::Store>::from_look(#look.#f)))
            }
            // a number, a Bool or a text: through the definition's shape trait
            None => {
                let info = self.store_of(x).cloned().unwrap();
                let shape = Self::in_mod(info.module.clone(), format_ident!("{}Shape", info.name));
                // (a plain type is its own shape: its field is read where it is, which `const`
                // code may do; a trait's method it may not)
                let read = if info.plain {
                    // (a value lent only to read its field, `(&self.trend()).rate`: read where it
                    // is, `self.trend().rate`)
                    let look = unlent(&look).unwrap_or(look);
                    quote!(#look.#f)
                } else {
                    let lk = self.look_ty(&info.name);
                    quote!(<#lk<'_> as #shape>::#f(&#look))
                };
                if *r == Repr::Str && borrow {
                    return Ok(quote!(&*#read));
                }
                if *r == Repr::Str {
                    return Ok(quote!(#read.to_string()));
                }
                // its value, converted only when the evaluator reads it at another Rust type
                // (its set may be narrower)
                if let Some(d) = info.field_descs.get(key.as_ref()) {
                    if self.cx.repr_of(d, self.span).ok().as_ref() == Some(r) {
                        return Ok(read);
                    }
                }
                let ty = self.ty(r);
                Ok(quote!((#read as #ty)))
            }
        }
    }

    /// Whether a value is known when the program is compiled and made by `const` code: a
    /// number, a Bool, a text kept by a plain store, a plain struct of such, or a `List` of
    /// them (in fixed memory).
    pub(crate) fn known_const(&mut self, t: TermId) -> bool {
        let t = self.resolve(t);
        match self.cx.terms[t as usize].clone() {
            Term::Const(Value::Num(_) | Value::F64(_) | Value::F32(_)) => true,
            Term::MkRecord(es) if self.plain_store(t) && self.struct_store(t).is_some() => {
                es.iter().all(|(_, e)| {
                    let e = self.resolve(*e);
                    matches!(&self.cx.terms[e as usize], Term::Const(Value::Str(_)))
                        || self.known_const(e)
                })
            }
            // an alternative made into its choice
            Term::Cast(x) => {
                self.plain_store(t) && self.enum_store(t).is_some() && self.known_const(x)
            }
            Term::MkRecord(es) if self.list_store(t) => {
                let r = self.repr(t);
                r.is_ok_and(|r| self.default_list_repr(&r))
                    && es.iter().all(|(_, e)| {
                        self.known_const(*e) && matches!(self.repr(*e), Ok(Repr::Extern(_)))
                    })
            }
            _ => false,
        }
    }

    /// A choice on the condition being written out both ways (`fixed_cond`): the side taken.
    pub(crate) fn resolve(&self, mut t: TermId) -> TermId {
        loop {
            match self.cx.terms[t as usize] {
                Term::Select(c, a, b) => match self.refuse.fixed_cond {
                    Some((fc, side)) if fc == c => t = if side { a } else { b },
                    _ => return t,
                },
                // a text seen as a text: the side taken, when it is a known text
                Term::Cast(x) if self.refuse.fixed_cond.is_some() => {
                    let y = self.resolve(x);
                    if matches!(self.cx.terms[y as usize], Term::Const(Value::Str(_))) {
                        return y;
                    }
                    return t;
                }
                _ => return t,
            }
        }
    }

    /// The condition of a choice between known texts somewhere in a list's members.
    fn text_choice_in(&self, t: TermId, depth: usize) -> Option<TermId> {
        if depth > 6 {
            return None;
        }
        if let Term::Select(c, a, b) = self.cx.terms[t as usize] {
            let is_text =
                |x: TermId| matches!(self.cx.terms[x as usize], Term::Const(Value::Str(_)));
            if is_text(a) && is_text(b) {
                return Some(c);
            }
        }
        match &self.cx.terms[t as usize] {
            Term::MkRecord(es) => es
                .iter()
                .find_map(|(_, e)| self.text_choice_in(*e, depth + 1)),
            Term::Cast(x) => self.text_choice_in(*x, depth + 1),
            _ => None,
        }
    }

    pub(crate) fn list_store(&self, t: TermId) -> bool {
        matches!(self.store_of(t).map(|s| &s.kind), Some(InfoKind::List(_)))
    }

    /// For a list store's Rust type: the representation of its members.
    pub(crate) fn list_elem_repr(&mut self, r: &Repr) -> Option<Repr> {
        let Repr::Extern(id) = r else { return None };
        let InfoKind::List(d) = self.stores.get(id)?.kind.clone() else {
            return None;
        };
        self.cx.repr_of(&d, self.span).ok()
    }

    /// A list kept by a store, copied into a run-time vector, and back (book section 10: a
    /// value moved to a field of another set is copied from one store to the other).
    pub(crate) fn choice_value_repr(&mut self, r: &Repr) -> Option<Repr> {
        match self.info_of_repr(r)? {
            InfoKind::Option(d) => self.cx.repr_of(&d, self.span).ok(),
            InfoKind::Choice(vs, _) if vs.len() == 1 => self.cx.repr_of(&vs[0].1, self.span).ok(),
            // a choice of several values, read as a number: its one kind of number
            InfoKind::Choice(vs, _) => {
                let mut nums = Vec::new();
                for (_, d) in &vs {
                    let r = self.cx.repr_of(d, self.span).ok()?;
                    if matches!(r, Repr::Int(_) | Repr::F64 | Repr::F32) {
                        nums.push(r);
                    }
                }
                (nums.len() == 1).then(|| nums.remove(0))
            }
            _ => None,
        }
    }

    /// The variant of a choice of values that holds values of the Rust type `r` (or of one
    /// it converts to without loss: an `i32` is kept by the `Int64` variant when that is
    /// the only number), with its Rust type.
    pub(crate) fn choice_variant(
        &mut self,
        vs: &[(String, Rc<Desc>)],
        r: &Repr,
    ) -> Option<(String, Repr)> {
        let mut reprs = Vec::new();
        for (v, d) in vs {
            reprs.push((v.clone(), self.cx.repr_of(d, self.span).ok()?));
        }
        if reprs.len() == 1 {
            return reprs.pop();
        }
        if let Some(x) = reprs.iter().find(|x| x.1 == *r) {
            return Some(x.clone());
        }
        let family = |x: &Repr| match x {
            Repr::Int(_) => 0,
            Repr::F64 | Repr::F32 => 1,
            Repr::Str => 2,
            Repr::Bool => 3,
            Repr::Vector(_) | Repr::Array(..) | Repr::Tuple(_) => 4,
            _ => 5,
        };
        let same: Vec<&(String, Repr)> =
            reprs.iter().filter(|x| family(&x.1) == family(r)).collect();
        (same.len() == 1).then(|| same[0].clone())
    }

    /// Whether a variant of a choice of values (its type `v`) keeps the lists of the type
    /// `d`: a list store whose members have the Rust type of `d`'s members.
    fn variant_keeps(&mut self, v: &Desc, d: &Desc) -> bool {
        let (Desc::Extern(e), Desc::VecT(ps, Some(m))) = (v, d) else {
            return false;
        };
        let Some(InfoKind::List(el)) = self.stores.get(&e.id).map(|s| s.kind.clone()) else {
            return false;
        };
        let (er, mr) = (self.cx.repr_of(&el, self.span), self.cx.repr_of(m, self.span));
        ps.is_empty() && matches!((er, mr), (Ok(a), Ok(b)) if a == b)
    }

    /// Whether values of the set `d` have this kind (a tag test's key: a number, a text, …).
    fn desc_has_kind(&self, d: &Desc, key: TagKey) -> bool {
        graph_compiler::types::tag_set(d).is_none_or(|s| s.contains(&key))
    }

    pub(crate) fn info_of_repr(&self, r: &Repr) -> Option<InfoKind> {
        let Repr::Extern(id) = r else { return None };
        self.stores.get(id).map(|s| s.kind.clone())
    }

    /// A list written out, made by its store: `from_vec` for `List`'s own store (which keeps
    /// any member), `ListStore::from_members` for any other.
    pub(crate) fn make_list_value(
        &mut self,
        t: TermId,
        es: &[(Value, TermId)],
        cx: &Ctx,
    ) -> G<TokenStream> {
        let r = self.repr(t)?;
        let ty = self.ty(&r);
        let Some(el) = self.list_elem_repr(&r) else {
            return bug("a list store with no members' type");
        };
        // known but for one choice between known texts: one known list for each side
        if self.refuse.fixed_cond.is_none() && !self.known_const(t) {
            if let Some(c) = self.text_choice_in(t, 0) {
                self.refuse.fixed_cond = Some((c, true));
                let yes = self.known_const(t);
                self.refuse.fixed_cond = Some((c, false));
                let no = self.known_const(t);
                self.refuse.fixed_cond = None;
                if yes && no {
                    let ce = self.expr_as(c, &Repr::Bool, cx)?;
                    self.refuse.fixed_cond = Some((c, true));
                    let a = self.make_list_value(t, es, cx);
                    self.refuse.fixed_cond = Some((c, false));
                    let b = self.make_list_value(t, es, cx);
                    self.refuse.fixed_cond = None;
                    let (a, b) = (a?, b?);
                    return Ok(quote!((if #ce { #a } else { #b })));
                }
            }
        }
        let mut parts = Vec::new();
        for (_, e) in es {
            parts.push(self.expr_as(*e, &el, cx)?);
        }
        let gs = gs();
        if self.known_const(t) {
            // known: its members stay in fixed memory, nothing is made at run time; the same
            // known list is one constant
            if parts.is_empty() {
                return Ok(quote!(<#ty>::EMPTY));
            }
            let et = self.ty(&el);
            // a member that is a struct of known texts is made by one `const fn` of its
            // type, written once (`known_attr("class", "user")`), as it would be by hand
            let parts: Vec<TokenStream> = parts
                .into_iter()
                .map(|part| match known_texts_struct(&part) {
                    Some((maker, call)) => {
                        let name = maker.0.to_string();
                        if !self.maps.known_makers.contains(&name) {
                            self.maps.known_makers.push(name);
                            self.out.helpers.push(maker.1);
                        }
                        call
                    }
                    None => part,
                })
                .collect();
            let body = quote!(&[#(#parts),*]);
            let key = body.to_string();
            let c = match self.maps.known_lists.iter().find(|k| k.0 == key) {
                Some(k) => k.1.clone(),
                None => {
                    // named for its texts when they are short (`CLASS_USER_MISSING`)
                    let mut texts = Vec::new();
                    fn strs(ts: TokenStream, out: &mut Vec<String>) {
                        for t in ts {
                            match t {
                                proc_macro2::TokenTree::Literal(l) => {
                                    let s = l.to_string();
                                    if let Some(x) =
                                        s.strip_prefix('"').and_then(|x| x.strip_suffix('"'))
                                    {
                                        out.push(x.to_string());
                                    }
                                }
                                proc_macro2::TokenTree::Group(g) => strs(g.stream(), out),
                                _ => {}
                            }
                        }
                    }
                    strs(body.clone(), &mut texts);
                    let words: String = texts
                        .join("_")
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() {
                                c.to_ascii_uppercase()
                            } else {
                                '_'
                            }
                        })
                        .collect();
                    let words: Vec<&str> = words.split('_').filter(|w| !w.is_empty()).collect();
                    let n = self.maps.known_lists.len();
                    let mut name = if !words.is_empty()
                        && words.len() <= 4
                        && !words[0].starts_with(|c: char| c.is_ascii_digit())
                    {
                        words.join("_")
                    } else {
                        format!("KNOWN_{n}")
                    };
                    if self.maps.known_lists.iter().any(|k| k.1 == name) {
                        name = format!("{name}_{n}");
                    }
                    let c = format_ident!("{}", name);
                    self.maps.known_lists.push((key, c.clone()));
                    self.out.helpers.push(quote! {
                        const #c: &[#et] = #body;
                    });
                    c
                }
            };
            return Ok(quote!(<#ty>::from_static(#c)));
        }
        let pool = matches!(&r, Repr::Extern(id)
            if self.cx.extern_tys[*id].tokens.to_string().contains("PoolVec"));
        if self.default_list_repr(&r) {
            Ok(quote!(<#ty>::from_vec(::std::vec![#(#parts),*])))
        } else if pool && parts.is_empty() {
            Ok(quote!(<#ty>::new()))
        } else if pool {
            // the members moved into the pool (the program proved they fit)
            Ok(quote!(<#ty>::from_array([#(#parts),*])))
        } else {
            // an array, not a `Vec`: a pool's members go straight into the pool
            Ok(quote!(<#ty as #gs::ListStore>::from_members([#(#parts),*])))
        }
    }

    /// A struct's value made from its stored fields, through its store (`Store::make`).
    pub(crate) fn make_store_value(
        &mut self,
        t: TermId,
        es: &[(Value, TermId)],
        cx: &Ctx,
    ) -> G<TokenStream> {
        let r = self.repr(t)?;
        let ty = self.ty(&r);
        let Some(info) = self.store_of(t).cloned() else {
            return bug("a struct with no store");
        };
        let parts = self.parts_ty(&info.name);
        let plain = info.plain;
        let mut inits = Vec::new();
        for (k, e) in es {
            let Value::Kw(n) = k else {
                return bug("a field that is not a name");
            };
            let f = Ident::new(n, Span::call_site());
            // a known text is borrowed from fixed memory, not made at each settle
            let e = &self.resolve(*e);
            if let Term::Const(Value::Str(t)) = &self.cx.terms[*e as usize] {
                let t: &str = t;
                if plain {
                    inits.push(quote!(#f: ::std::borrow::Cow::Borrowed(#t)));
                } else {
                    inits.push(quote!(#f: ::core::convert::Into::into(#t)));
                }
                continue;
            }
            // a plain store's field is made at its own type (in `const` code when known)
            let fr = info
                .field_descs
                .get(n.as_ref())
                .and_then(|d| self.cx.repr_of(d, self.span).ok());
            if let Some(fr) = fr.filter(|fr| plain && *fr != Repr::Str) {
                let ex = self.expr_as(*e, &fr, cx)?;
                // (a local of the field's name: the field's shorthand)
                inits.push(if ex.to_string() == f.to_string() { quote!(#f) } else { quote!(#f: #ex) });
                continue;
            }
            let ex = self.expr(*e, cx, false)?;
            // a text worked out as the program runs, owned by the plain store's `Cow`
            if plain && self.repr(*e)? == Repr::Str {
                inits.push(quote!(#f: ::std::borrow::Cow::Owned(#ex)));
                continue;
            }
            inits.push(quote!(#f: ::core::convert::Into::into(#ex)));
        }
        let gs = gs();
        if plain {
            return Ok(quote!(#parts { #(#inits,)* }));
        }
        Ok(quote!(<#ty as #gs::Store>::make(#parts { #(#inits,)* })))
    }

    /// Conversions to and from the stores of a value or some tags.
    pub(crate) fn choice_coerce(
        &mut self,
        e: TokenStream,
        from: &Repr,
        to: &Repr,
    ) -> Option<G<TokenStream>> {
        match (self.info_of_repr(from), self.info_of_repr(to)) {
            // a run-time map into the library's map store, or set store
            (None, Some(InfoKind::Map(value))) if matches!(from, Repr::Map(..)) => {
                let tt = self.ty(to);
                if value.is_none() {
                    Some(Ok(
                        quote!(<#tt>::from_names((#e).iter().map(|(__k, _)| __k.clone()))),
                    ))
                } else {
                    Some(Ok(
                        quote!(<#tt>::from_entries((#e).iter().map(|(__k, __v)| (__k.clone(), __v.clone())))),
                    ))
                }
            }
            // an alternative's value into the store of the choice
            (Some(InfoKind::Struct(_)), Some(InfoKind::Enum(alts))) => {
                let Repr::Extern(fid) = from else { return None };
                let (v, _) = alts.iter().find(|a| a.1 == *fid)?.clone();
                let Repr::Extern(tid) = to else { return None };
                let info = self.stores.get(tid)?.clone();
                let parts = self.parts_ty(&info.name);
                let tt = self.ty(to);
                let gs = gs();
                if info.plain {
                    return Some(Ok(quote!(#parts::#v(#e))));
                }
                Some(Ok(quote!(<#tt as #gs::Store>::make(#parts::#v(#e)))))
            }
            // A nested branch may already be the enum of its record alternatives.
            // Widen it into a choice that also contains scalar alternatives.
            (Some(InfoKind::Enum(alts)), Some(InfoKind::Choice(values, _))) => {
                if let Some((variant, repr)) = self.choice_variant(&values, from) {
                    if &repr == from {
                        let name = self.ty(to);
                        let variant = Ident::new(&variant, Span::call_site());
                        return Some(Ok(quote!(#name::#variant(#e))));
                    }
                }
                let Repr::Extern(id) = from else { return None };
                if !self.stores.get(id)?.plain { return None; }
                let name = self.ty(from);
                let mut arms = Vec::new();
                for (variant, ty) in alts {
                    let repr = Repr::Extern(ty);
                    if !values.iter().any(|(_, desc)| self.cx.repr_of(desc, self.span).is_ok_and(|r| r == repr)) {
                        // Stores may be wider than the value's inferred set. As with a
                        // scalar narrowing cast, the compiler has proved this alternative
                        // cannot reach the conversion.
                        arms.push(quote!(#name::#variant(_) => unreachable!("alternative excluded by the inferred result set"),));
                        continue;
                    }
                    let value = match self.coerce(quote!(__v), &repr, to) {
                        Ok(value) => value,
                        Err(error) => return Some(Err(error)),
                    };
                    arms.push(quote!(#name::#variant(__v) => #value,));
                }
                Some(Ok(quote!(match #e { #(#arms)* })))
            }
            // a Rust function's `Option` into a value or one tag (`Float64 | NotANumber`)
            (Some(InfoKind::Option(_)), Some(InfoKind::Choice(vs, tags)))
                if tags.len() == 1 && vs.len() == 1 =>
            {
                let vr = self.cx.repr_of(&vs[0].1, self.span).ok()?;
                let Repr::Extern(fid) = from else { return None };
                let InfoKind::Option(inner) = self.stores.get(fid)?.kind.clone() else {
                    return None;
                };
                let ir = self.cx.repr_of(&inner, self.span).ok()?;
                let n = self.ty(to);
                let tag = Ident::new(&tags[0].0, Span::call_site());
                let c = match self.coerce(quote!(__x), &ir, &vr) {
                    Ok(c) => c,
                    Err(d) => return Some(Err(d)),
                };
                Some(Ok(
                    quote!(match #e { ::core::option::Option::Some(__x) => #n::Value(#c), ::core::option::Option::None => #n::#tag }),
                ))
            }
            (Some(InfoKind::Option(inner)), None) => {
                let ir = self.cx.repr_of(&inner, self.span).ok()?;
                let back = self.coerce(quote!(__o), &ir, to);
                Some(back.map(|b| quote!({ let __o = (#e).expect("proven not None"); #b })))
            }
            (None, Some(InfoKind::Option(inner))) => {
                if let Repr::Unit(_) = from {
                    return Some(Ok(quote!({ let _ = #e; ::core::option::Option::None })));
                }
                let ir = self.cx.repr_of(&inner, self.span).ok()?;
                let c = self.coerce(e, from, &ir);
                Some(c.map(|c| quote!(::core::option::Option::Some(#c))))
            }
            // one choice of values into a wider one: variant by variant
            (Some(InfoKind::Choice(fv, ft)), Some(InfoKind::Choice(tv, tt))) => {
                let (fname, tname) = (self.ty(from), self.ty(to));
                let mut arms = Vec::new();
                for (v, d) in &fv {
                    let vr = self.cx.repr_of(d, self.span).ok()?;
                    let (w, wr) = self.choice_variant(&tv, &vr)?;
                    let c = match self.coerce(quote!(__v), &vr, &wr) {
                        Ok(c) => c,
                        Err(d) => return Some(Err(d)),
                    };
                    let (v, w) = (Ident::new(v, Span::call_site()), Ident::new(&w, Span::call_site()));
                    arms.push(quote!(#fname::#v(__v) => #tname::#w(#c),));
                }
                for (n, k) in &ft {
                    let (m, _) = tt.iter().find(|t| t.1 == *k)?;
                    let (n, m) = (Ident::new(n, Span::call_site()), Ident::new(m, Span::call_site()));
                    arms.push(quote!(#fname::#n => #tname::#m,));
                }
                Some(Ok(quote!(match #e { #(#arms)* })))
            }
            (Some(InfoKind::Choice(vs, _)), None | Some(InfoKind::List(_) | InfoKind::Struct(_))) if !vs.is_empty() => {
                // the variant of the value proven to be there
                let (v, vr) = self.choice_variant(&vs, to)?;
                let n = self.ty(from);
                let back = self.coerce(quote!(__v), &vr, to);
                let what = format!("proven to be {v}");
                let v = Ident::new(&v, Span::call_site());
                Some(back.map(|b| quote!(match #e { #n::#v(__v) => #b, _ => unreachable!(#what) })))
            }
            (None | Some(InfoKind::List(_) | InfoKind::Struct(_)), Some(InfoKind::Choice(values, tags))) => {
                let n = self.ty(to);
                if let Repr::Unit(k) = from {
                    let (name, _) = tags.iter().find(|t| t.1 == *k)?;
                    let i = Ident::new(name, Span::call_site());
                    return Some(Ok(quote!({ let _ = #e; #n::#i })));
                }
                let (v, vr) = self.choice_variant(&values, from)?;
                let v = Ident::new(&v, Span::call_site());
                let c = self.coerce(e, from, &vr);
                Some(c.map(|c| quote!(#n::#v(#c))))
            }
            _ => None,
        }
    }

    /// A known tag given where a value or one of some tags is kept.
    pub(crate) fn tag_into_store(&mut self, v: &Value, to: &Repr) -> Option<TokenStream> {
        let Value::Tag(k, None) = v else { return None };
        match self.info_of_repr(to)? {
            InfoKind::Option(_) if k.name == "None" => Some(quote!(::core::option::Option::None)),
            InfoKind::Choice(_, tags) => {
                let (name, _) = tags.iter().find(|t| t.1 == k.id)?;
                let (n, i) = (self.ty(to), Ident::new(name, Span::call_site()));
                Some(quote!(#n::#i))
            }
            _ => None,
        }
    }

    /// `x` is the tag `key` (or a kind of value), when `x` is kept by one of these stores.
    pub(crate) fn choice_tag_test(
        &mut self,
        x: TermId,
        key: TagKey,
        cx: &Ctx,
    ) -> Option<G<TokenStream>> {
        let xr = self.repr(x).ok()?;
        let info = self.info_of_repr(&xr)?;
        if !matches!(
            info,
            InfoKind::Option(_) | InfoKind::Choice(..) | InfoKind::Known(_)
        ) {
            return None;
        }
        let xe = match self.expr(x, cx, false) {
            Ok(e) => e,
            Err(d) => return Some(Err(d)),
        };
        let n = self.ty(&xr);
        Some(Ok(match (info, key) {
            (InfoKind::Option(_), TagKey::User(k)) if self.cx.tags[k].name == "None" => {
                quote!((#xe).is_none())
            }
            (InfoKind::Option(_), TagKey::User(_)) => quote!(false),
            (InfoKind::Option(_), _) => quote!((#xe).is_some()),
            (InfoKind::Choice(vs, tags), TagKey::User(k)) => match tags.iter().find(|t| t.1 == k) {
                Some((name, _)) => {
                    let i = Ident::new(name, Span::call_site());
                    quote!(matches!(#xe, #n::#i))
                }
                // `true` or `false`, kept by the variant of Bools
                None if k == self.cx.t_true.id || k == self.cx.t_false.id => {
                    let b = k == self.cx.t_true.id;
                    let bv = vs
                        .iter()
                        .find(|v| self.cx.repr_of(&v.1, self.span).is_ok_and(|r| r == Repr::Bool));
                    match bv {
                        Some((v, _)) => {
                            let i = Ident::new(v, Span::call_site());
                            quote!(matches!(#xe, #n::#i(#b)))
                        }
                        None => quote!(false),
                    }
                }
                None => quote!(false),
            },
            (InfoKind::Choice(vs, _), _) if vs.len() == 1 => {
                let v = Ident::new(&vs[0].0, Span::call_site());
                quote!(matches!(#xe, #n::#v(_)))
            }
            (InfoKind::Choice(vs, _), key) => {
                // the variants whose values are of this kind
                let mut hits = Vec::new();
                for (v, d) in &vs {
                    if self.desc_has_kind(d, key) {
                        hits.push(Ident::new(v, Span::call_site()));
                    }
                }
                if hits.is_empty() {
                    quote!(false)
                } else {
                    quote!(matches!(#xe, #(#n::#hits(_))|*))
                }
            }
            (InfoKind::Known(vars), TagKey::Alt(i)) => {
                let v = vars.get(i)?.clone();
                quote!(matches!(#xe, #n::#v))
            }
            _ => return None,
        }))
    }

    /// `a == b` where one side is kept by a store of a value or some tags.
    pub(crate) fn choice_eq(&mut self, a: TermId, b: TermId, cx: &Ctx) -> Option<G<TokenStream>> {
        let ia = self.repr(a).ok().and_then(|r| self.info_of_repr(&r));
        let ib = self.repr(b).ok().and_then(|r| self.info_of_repr(&r));
        let (x, c) = match (ia, ib) {
            (Some(InfoKind::Option(_) | InfoKind::Choice(..)), _) => (a, b),
            (_, Some(InfoKind::Option(_) | InfoKind::Choice(..))) => (b, a),
            _ => return None,
        };
        if let Term::Const(Value::Tag(k, None)) = self.cx.terms[c as usize].clone() {
            return self.choice_tag_test(x, TagKey::User(k.id), cx);
        }
        let xr = self.repr(x).ok()?;
        let r = (|| {
            let xe = self.expr(x, cx, false)?;
            let ce = self.expr_as(c, &xr, cx)?;
            Ok(quote!((#xe == #ce)))
        })();
        Some(r)
    }

    pub(crate) fn list_coerce(
        &mut self,
        e: TokenStream,
        from: &Repr,
        to: &Repr,
    ) -> Option<G<TokenStream>> {
        if let Some(r) = self.choice_coerce(e.clone(), from, to) {
            return Some(r);
        }
        let gs = gs();
        let rt = rt();
        if let (Some(el), Repr::Vector(want)) = (self.list_elem_repr(from), to) {
            let tt = self.ty(to);
            let inner = match self.coerce(quote!(__x), &el, want) {
                Ok(i) => i,
                Err(d) => return Some(Err(d)),
            };
            let _ = rt;
            // `List`'s own store also keeps texts and structs: read its members as they are
            let walk = if self.default_list_repr(from) {
                quote!(__l.iter().cloned())
            } else {
                quote!(#gs::ListView::iter(#gs::ListStore::view(&__l)))
            };
            return Some(Ok(
                quote!({ let __l = #e; #walk.map(|__x| #inner).collect::<::std::vec::Vec<_>>().into_iter().collect::<#tt>() }),
            ));
        }
        if let (Repr::Tuple(have), Some(el)) = (from, self.list_elem_repr(to)) {
            let tt = self.ty(to);
            let mut parts = Vec::new();
            for (i, h) in have.iter().enumerate() {
                let idx = Literal::usize_unsuffixed(i);
                match self.coerce(quote!(__t.#idx), h, &el) {
                    Ok(p) => parts.push(p),
                    Err(d) => return Some(Err(d)),
                }
            }
            return Some(Ok(
                quote!({ let __t = #e; <#tt>::from_vec(::std::vec![#(#parts),*]) }),
            ));
        }
        if let (Repr::Vector(have), Some(el)) = (from, self.list_elem_repr(to)) {
            let tt = self.ty(to);
            let inner = match self.coerce(quote!(__x.clone()), have, &el) {
                Ok(i) => i,
                Err(d) => return Some(Err(d)),
            };
            return Some(Ok(
                quote!(<#tt>::from_vec(#e.iter().map(|__x| #inner).collect::<::std::vec::Vec<_>>())),
            ));
        }
        None
    }

    /// Whether a list is kept by graph-std's `VecList` (whichever set names it), which keeps
    /// any member and is read as a slice.
    pub(crate) fn default_list_repr(&self, r: &Repr) -> bool {
        matches!(r, Repr::Extern(id) if self.stores.get(id).is_some_and(|s| matches!(s.kind, InfoKind::List(_)))
        && {
            let p = self.cx.extern_tys[*id].tokens.to_string().replace(' ', "");
            p.starts_with("graph_std::VecList") || p.starts_with("::graph_std::VecList")
        })
    }

    /// `xs.sum` of a list kept by a store: walked where it is kept, nothing copied (a pool
    /// stays a pool: no heap).
    pub(crate) fn list_sum(&mut self, x: TermId, r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let (gs, xe, ty) = (gs(), self.expr_ref(x, cx)?, self.ty(r));
        let xr = self.repr(x)?;
        if self.default_list_repr(&xr) {
            // (floats from the last, as `first + rest.sum` adds them)
            if matches!(r, Repr::F64 | Repr::F32) {
                return Ok(quote!((#xe).iter().rev().map(|__v| *__v as #ty).sum::<#ty>()));
            }
            return Ok(quote!((#xe).iter().map(|__v| *__v as #ty).sum::<#ty>()));
        }
        // a pool of at most `N` numbers: summed in the narrowest type that holds any such
        // sum exactly, over the members where they are
        if let (Some(n), Some(Repr::Int(et))) = (self.pool_capacity(&xr), self.list_elem_repr(&xr))
        {
            let (lo, hi) = super::int_bounds(et);
            let (lo, hi) = (lo.saturating_mul(n), hi.saturating_mul(n));
            let st = [IntTy::U32, IntTy::I32, IntTy::U64, IntTy::I64, IntTy::I128]
                .into_iter()
                .find(|t| {
                    let (l, h) = super::int_bounds(*t);
                    l <= lo && hi <= h
                })
                .unwrap_or(IntTy::I128);
            let sty = self.ty(&Repr::Int(st));
            // the sum is exact because no full pool's sum leaves its type: checked by Rust
            let Repr::Extern(id) = xr else { unreachable!() };
            let n_e = match self.names.aliases.get(&id) {
                Some((_, Some(len))) => quote!(#len),
                _ => {
                    let l = Literal::i128_unsuffixed(n);
                    quote!(#l)
                }
            };
            let ety = self.ty(&Repr::Int(et));
            let unsigned = |t: IntTy| matches!(t, IntTy::U8 | IntTy::U16 | IntTy::U32 | IntTy::U64);
            if unsigned(et) && unsigned(st) {
                let w = if matches!(et, IntTy::U64) || matches!(st, IntTy::U64) {
                    quote!(u128)
                } else {
                    quote!(u64)
                };
                self.assert_once(quote!(#n_e as #w * #ety::MAX as #w <= #sty::MAX as #w));
            } else {
                self.assert_once(quote!(
                    #n_e as i128 * #ety::MAX as i128 <= #sty::MAX as i128
                        && #n_e as i128 * #ety::MIN as i128 >= #sty::MIN as i128
                ));
            }
            // widened by `From` where it is lossless (`u16` to `u32`), else by `as`
            let ((eb, es), (sb, ss)) = (crate::int_bits(et), crate::int_bits(st));
            let widen = et == st || (sb > eb && (ss || !es));
            let sum = if widen {
                quote!((#xe).as_slice().iter().copied().map(#sty::from).sum::<#sty>())
            } else {
                quote!((#xe).as_slice().iter().map(|&__v| __v as #sty).sum::<#sty>())
            };
            return Ok(if Repr::Int(st) == *r {
                sum
            } else if matches!(r, Repr::F64) && sb <= 32 {
                quote!(f64::from(#sum))
            } else {
                quote!((#sum as #ty))
            });
        }
        Ok(
            quote!(#gs::ListView::iter(#gs::ListStore::view(#xe)).map(|__v| __v as #ty).sum::<#ty>()),
        )
    }

    /// The number of members a pool (`PoolVec<T, N>`) holds at most.
    pub(crate) fn pool_capacity(&self, r: &Repr) -> Option<i128> {
        let Repr::Extern(id) = r else { return None };
        self.pool_size(*id)
    }

    /// The size of the pool of this `Cx::extern_tys` entry, if it is a `PoolVec<T, N>`.
    pub(crate) fn pool_size(&self, id: usize) -> Option<i128> {
        let p = self.cx.extern_tys[id].tokens.to_string().replace(' ', "");
        if !p.contains("PoolVec<") {
            return None;
        }
        let inner = p.rsplit(',').next()?.trim_end_matches('>');
        inner.parse().ok()
    }

    pub(crate) fn list_len(&mut self, x: TermId, r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let (gs, xe, ty) = (gs(), self.expr_ref(x, cx)?, self.ty(r));
        let xr = self.repr(x)?;
        if self.default_list_repr(&xr) || self.pool_capacity(&xr).is_some() {
            return Ok(quote!(((#xe).len() as #ty)));
        }
        Ok(quote!((#gs::ListView::len(#gs::ListStore::view(#xe)) as #ty)))
    }
    pub(crate) fn list_at(&mut self, x: TermId, k: &Value, r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let Some(i) = k
            .as_num()
            .and_then(|n| num_traits::ToPrimitive::to_usize(&n.to_integer()))
        else {
            return bug("a position that is not a whole number");
        };
        let (gs, xe, ty) = (gs(), self.expr_ref(x, cx)?, self.ty(r));
        let xr = self.repr(x)?;
        if self.default_list_repr(&xr) {
            let el = self.list_elem_repr(&xr).ok_or_else(|| Error::new("E-UNSUPPORTED", self.span, "a list's members"))?;
            // (a `Copy` member is copied, not cloned)
            let read = if self.is_copy(&el) { quote!((#xe).as_slice()[#i]) } else { quote!((#xe).as_slice()[#i].clone()) };
            return self.coerce(read, &el, r);
        }
        Ok(
            quote!((#gs::ListView::get(#gs::ListStore::view(#xe), #i).expect("proven to be there") as #ty)),
        )
    }

    /// The condition of a `Select` that asks which variant of a choice of values (or of a
    /// value and tags) a value is: the value, and that variant's position.
    pub(crate) fn choice_test(&mut self, c: TermId) -> Option<(TermId, usize)> {
        let (x, key) = match &self.cx.terms[c as usize] {
            Term::TagIs(x, key) => (*x, *key),
            Term::Prim(Op::Eq, a) if a.len() == 2 => match (
                &self.cx.terms[a[0] as usize],
                &self.cx.terms[a[1] as usize],
            ) {
                (_, Term::Const(Value::Tag(k, None))) => (a[0], TagKey::User(k.id)),
                (Term::Const(Value::Tag(k, None)), _) => (a[1], TagKey::User(k.id)),
                _ => return None,
            },
            _ => return None,
        };
        let InfoKind::Choice(vs, tags) = self.store_of(x)?.kind.clone() else {
            return None;
        };
        // which of some sets of lists: the variant that keeps lists of that set
        if let TagKey::Alt(_) = key {
            let d = self.cx.alt_descs.get(&c)?.clone();
            let hits: Vec<usize> = (0..vs.len())
                .filter(|i| self.variant_keeps(&vs[*i].1, &d))
                .collect();
            return (hits.len() == 1).then(|| (x, hits[0]));
        }
        if let TagKey::User(k) = key {
            if let Some(i) = tags.iter().position(|t| t.1 == k) {
                return Some((x, vs.len() + i));
            }
            return None;
        }
        if vs.len() == 1 {
            return Some((x, 0));
        }
        let hits: Vec<usize> = (0..vs.len())
            .filter(|i| self.desc_has_kind(&vs[*i].1, key))
            .collect();
        (hits.len() == 1).then(|| (x, hits[0]))
    }

    /// `t`, a cast of `x` (kept by a choice of values) to one of its variants not `Copy`,
    /// borrowed from `x`: the variant is proven to be there.
    pub(crate) fn variant_ref(&mut self, t: TermId, x: TermId, cx: &Ctx) -> G<Option<TokenStream>> {
        let Some(InfoKind::Choice(vs, _)) = self.store_of(x).map(|s| s.kind.clone()) else {
            return Ok(None);
        };
        let tr = self.repr(t)?;
        if self.is_copy(&tr) || vs.len() < 2 {
            return Ok(None);
        }
        let Some((v, vr)) = self.choice_variant(&vs, &tr) else {
            return Ok(None);
        };
        if vr != tr {
            return Ok(None);
        }
        let xr = self.repr(x)?;
        let n = self.ty(&xr);
        let xe = self.expr_ref(x, cx)?;
        let what = format!("proven to be {v}");
        let v = Ident::new(&v, Span::call_site());
        Ok(Some(quote!((match #xe { #n::#v(__v) => __v, _ => unreachable!(#what) }))))
    }

    /// A condition that is "`x` is this variant" and other tests (`&&`): the value, the
    /// variant, and the other tests.
    pub(crate) fn variant_guard(&mut self, c: TermId) -> Option<(TermId, usize, Vec<TermId>)> {
        let mut parts = Vec::new();
        let mut stack = vec![c];
        while let Some(p) = stack.pop() {
            match &self.cx.terms[p as usize] {
                Term::Select(a, b, f) if self.cx.term_const_bool(*f) == Some(false) => {
                    stack.push(*b);
                    stack.push(*a);
                }
                _ => parts.push(p),
            }
        }
        if parts.len() < 2 {
            return None;
        }
        let mut found = None;
        let mut rest = Vec::new();
        for p in parts {
            match self.choice_test(p) {
                Some((x, j)) if found.is_none_or(|f: (TermId, usize)| f == (x, j)) => {
                    found = Some((x, j))
                }
                _ => rest.push(p),
            }
        }
        let (x, j) = found?;
        Some((x, j, rest))
    }

    /// `if x is this variant && tests { a } else { b }` as a `match` on `x`: the variant's arm
    /// with the tests as its guard, and every other value `b`.
    pub(crate) fn variant_guard_match(
        &mut self,
        c: TermId,
        a: TermId,
        b: TermId,
        r: &Repr,
        cx: &Ctx,
    ) -> G<TokenStream> {
        let (x, j, rest) = self.variant_guard(c).unwrap();
        let InfoKind::Choice(vs, tags) = self.store_of(x).unwrap().kind.clone() else {
            unreachable!()
        };
        let xr = self.repr(x)?;
        let ty = self.ty(&xr);
        let xe = self.expr_ref(x, cx)?;
        let be = self.expr_as(b, r, cx)?;
        if j >= vs.len() {
            let v = Ident::new(&tags[j - vs.len()].0, Span::call_site());
            let mut guard = Vec::new();
            for t in &rest {
                guard.push(self.expr_as(*t, &Repr::Bool, cx)?);
            }
            let ae = self.expr_as(a, r, cx)?;
            let rest = rest_arms(&be, &xe);
            return Ok(quote!((match #xe { #ty::#v if #(#guard)&&* => #ae, #rest })));
        }
        let vr = diag(self.cx.repr_of(&vs[j].1, self.span))?;
        let bind = self.bind_name(&vr);
        let read = if self.is_copy(&vr) {
            quote!(*#bind)
        } else {
            quote!(#bind.clone())
        };
        self.locals.choice_bind.push((x, read, vr));
        self.locals.choice_known.push((x, j));
        let parts = (|| {
            let mut guard = Vec::new();
            for t in &rest {
                guard.push(self.expr_as(*t, &Repr::Bool, cx)?);
            }
            let ae = self.expr_as(a, r, cx)?;
            Ok((guard, ae))
        })();
        self.locals.choice_known.pop();
        self.locals.choice_bind.pop();
        let (guard, ae) = parts?;
        let mut used = BTreeSet::new();
        super::tidy::idents_in(quote!(#(#guard)* #ae), &mut used, true);
        let pat = if used.contains(&bind.to_string()) {
            quote!(#bind)
        } else {
            quote!(_)
        };
        let vv = Ident::new(&vs[j].0, Span::call_site());
        let rest = rest_arms(&be, &xe);
        Ok(quote!((match #xe { #ty::#vv(#pat) if #(#guard)&&* => #ae, #rest })))
    }

    /// The name a variant's value is bound to in a `match` arm (`i`, `x`, `text`, `items`).
    fn bind_name(&self, vr: &Repr) -> Ident {
        match vr {
            Repr::Int(_) => format_ident!("__i"),
            Repr::F64 | Repr::F32 => format_ident!("__x"),
            Repr::Str => format_ident!("__text"),
            Repr::Bool => format_ident!("__b"),
            Repr::Extern(id)
                if matches!(self.stores.get(id), Some(s) if matches!(s.kind, InfoKind::List(_))) =>
            {
                format_ident!("__items")
            }
            _ => format_ident!("__v"),
        }
    }

    /// A test of which variant `x` is, inside an arm that knows: its answer.
    pub(crate) fn known_variant_test(&mut self, c: TermId) -> Option<bool> {
        if self.locals.choice_known.is_empty() {
            return None;
        }
        let (x, j) = self.choice_test(c)?;
        let (_, k) = self.locals.choice_known.iter().rev().find(|b| b.0 == x)?;
        Some(j == *k)
    }

    /// `x` is the `j`th variant of its choice of values.
    pub(crate) fn variant_test(&mut self, x: TermId, j: usize, cx: &Ctx) -> G<TokenStream> {
        let InfoKind::Choice(vs, _) = self.store_of(x).unwrap().kind.clone() else {
            unreachable!()
        };
        let xr = self.repr(x)?;
        let n = self.ty(&xr);
        let xe = self.expr_ref(x, cx)?;
        let v = Ident::new(&vs[j].0, Span::call_site());
        Ok(quote!(matches!(#xe, #n::#v(_))))
    }

    /// A test that is an `||` of "`x` is this variant" (each perhaps `&&` a test of the
    /// variant's value), over one choice of values: the value, and each variant with its
    /// test. Written as a `match` on `x`.
    pub(crate) fn variant_or(&mut self, t: TermId) -> Option<(TermId, Vec<(usize, Option<TermId>)>)> {
        let mut parts = Vec::new();
        let mut stack = vec![t];
        while let Some(p) = stack.pop() {
            match &self.cx.terms[p as usize] {
                Term::Select(a, k, b) if self.cx.term_const_bool(*k) == Some(true) => {
                    stack.push(*b);
                    stack.push(*a);
                }
                _ => parts.push(p),
            }
        }
        if parts.len() < 2 {
            return None;
        }
        let mut x0 = None;
        let mut out: Vec<(usize, Option<TermId>)> = Vec::new();
        for p in parts {
            let (test, cond) = match &self.cx.terms[p as usize] {
                Term::Select(a, b, f) if self.cx.term_const_bool(*f) == Some(false) => {
                    (*a, Some(*b))
                }
                _ => (p, None),
            };
            let (x, j) = self.choice_test(test)?;
            if x0.is_some_and(|y| y != x) || out.iter().any(|o| o.0 == j) {
                return None;
            }
            x0 = Some(x);
            out.push((j, cond));
        }
        Some((x0?, out))
    }

    pub(crate) fn variant_or_match(&mut self, t: TermId, cx: &Ctx) -> G<TokenStream> {
        let (x, cases) = self.variant_or(t).unwrap();
        let InfoKind::Choice(vs, tags) = self.store_of(x).unwrap().kind.clone() else {
            unreachable!()
        };
        let xr = self.repr(x)?;
        let ty = self.ty(&xr);
        let xe = self.expr_ref(x, cx)?;
        let mut out = Vec::new();
        for (j, cond) in &cases {
            if *j >= vs.len() {
                let v = Ident::new(&tags[j - vs.len()].0, Span::call_site());
                out.push(quote!(#ty::#v => true,));
                continue;
            }
            let v = Ident::new(&vs[*j].0, Span::call_site());
            let Some(c) = cond else {
                out.push(quote!(#ty::#v(_) => true,));
                continue;
            };
            let arm = self.variant_arm(x, &vs[*j], *c, &Repr::Bool, cx)?;
            out.push(quote!(#ty::#v #arm,));
        }
        if cases.len() < vs.len() + tags.len() {
            out.push(quote!(_ => false,));
        }
        Ok(quote!((match #xe { #(#out)* })))
    }

    /// `(binding) => body` of a variant of a choice of values: its value bound where the body
    /// reads `x`, nothing bound when it does not.
    fn variant_arm(
        &mut self,
        x: TermId,
        v: &(String, Rc<Desc>),
        body: TermId,
        r: &Repr,
        cx: &Ctx,
    ) -> G<TokenStream> {
        let vr = diag(self.cx.repr_of(&v.1, self.span))?;
        let bind = self.bind_name(&vr);
        let read = if self.is_copy(&vr) {
            quote!(*#bind)
        } else {
            quote!(#bind.clone())
        };
        self.locals.choice_bind.push((x, read, vr));
        let e = self.expr_as(body, r, cx);
        self.locals.choice_bind.pop();
        let e = e?;
        let mut used = BTreeSet::new();
        super::tidy::idents_in(e.clone(), &mut used, true);
        Ok(if used.contains(&bind.to_string()) {
            quote!((#bind) => #e)
        } else {
            quote!((_) => #e)
        })
    }

    /// A chain of `select(tag_is(x, k), a, b)` over a choice of values as one Rust `match` on
    /// it: each arm a variant, its value bound and read wherever the arm reads `x`.
    pub(crate) fn choice_match(
        &mut self,
        c: TermId,
        a: TermId,
        b: TermId,
        r: &Repr,
        cx: &Ctx,
    ) -> G<TokenStream> {
        let (x, i) = self.choice_test(c).unwrap();
        let mut arms = vec![(i, a)];
        let mut rest = b;
        while let Term::Select(c2, a2, b2) = self.cx.terms[rest as usize].clone() {
            if cx.plan.slots.contains(&rest) {
                break;
            }
            match self.choice_test(c2) {
                Some((y, j)) if y == x && !arms.iter().any(|z| z.0 == j) => {
                    arms.push((j, a2));
                    rest = b2;
                }
                _ => break,
            }
        }
        let InfoKind::Choice(vs, tags) = self.store_of(x).unwrap().kind.clone() else {
            unreachable!()
        };
        // every arm the value itself: the value
        let strip = |g: &Self, mut t: TermId| {
            while let Term::Cast(y) = g.cx.terms[t as usize] {
                t = y;
            }
            t
        };
        if arms.iter().all(|(_, t)| strip(self, *t) == x) && strip(self, rest) == x {
            return self.expr_as(x, r, cx);
        }
        let n = vs.len() + tags.len();
        // a test that is only which variant it is: `matches!` of those it holds for
        let all_known = arms.iter().all(|(_, t)| self.cx.term_const_bool(*t).is_some())
            && self.cx.term_const_bool(rest).is_some()
            && *r == Repr::Bool;
        if all_known {
            let covered: Vec<usize> = arms.iter().map(|a| a.0).collect();
            let rest_true = self.cx.term_const_bool(rest) == Some(true);
            let mut pats = Vec::new();
            let xr = self.repr(x)?;
            let ty = self.ty(&xr);
            for j in 0..n {
                let holds = match arms.iter().find(|a| a.0 == j) {
                    Some((_, t)) => self.cx.term_const_bool(*t) == Some(true),
                    None => rest_true && !covered.contains(&j),
                };
                if !holds {
                    continue;
                }
                if j < vs.len() {
                    let v = Ident::new(&vs[j].0, Span::call_site());
                    pats.push(quote!(#ty::#v(_)));
                } else {
                    let v = Ident::new(&tags[j - vs.len()].0, Span::call_site());
                    pats.push(quote!(#ty::#v));
                }
            }
            let xe = self.expr_ref(x, cx)?;
            if pats.is_empty() {
                return Ok(quote!(false));
            }
            return Ok(quote!(matches!(#xe, #(#pats)|*)));
        }
        let left: Vec<usize> = (0..n).filter(|j| !arms.iter().any(|z| z.0 == *j)).collect();
        let last = if left.len() == 1 { Some(left[0]) } else { None };
        let xr = self.repr(x)?;
        let ty = self.ty(&xr);
        let xe = self.expr_ref(x, cx)?;
        let mut out = Vec::new();
        let all: Vec<(Option<usize>, TermId)> = arms
            .iter()
            .map(|(j, t)| (Some(*j), *t))
            .chain(std::iter::once((last, rest)))
            .collect();
        for (j, body) in all {
            match j {
                Some(j) if j < vs.len() => {
                    self.locals.choice_known.push((x, j));
                    let arm = self.variant_arm(x, &vs[j], body, r, cx);
                    self.locals.choice_known.pop();
                    let arm = arm?;
                    let v = Ident::new(&vs[j].0, Span::call_site());
                    out.push(quote!(#ty::#v #arm,));
                }
                Some(j) => {
                    self.locals.choice_known.push((x, j));
                    let e = self.expr_as(body, r, cx);
                    self.locals.choice_known.pop();
                    let e = e?;
                    let v = Ident::new(&tags[j - vs.len()].0, Span::call_site());
                    out.push(quote!(#ty::#v => #e,));
                }
                None => {
                    let e = self.expr_as(body, r, cx)?;
                    out.push(quote!(_ => #e,));
                }
            }
        }
        Ok(quote!((match #xe { #(#out)* })))
    }

    /// The condition of a `Select` that asks which alternative a value is.
    pub(crate) fn alt_test(&self, c: TermId) -> Option<(TermId, usize)> {
        match &self.cx.terms[c as usize] {
            Term::TagIs(x, TagKey::Alt(i)) if self.enum_store(*x).is_some() => Some((*x, *i)),
            // a test made of such questions about one value that holds for exactly one of its
            // alternatives (`k: OnKey` after an arm for `OnClick`): that alternative's arm
            Term::Select(..) => {
                let x = self.alt_subject(c)?;
                let (_, vars) = self.enum_store(x)?;
                let mut one = None;
                for i in 0..vars.len() {
                    if self.alt_truth(c, x, i)? {
                        if one.is_some() {
                            return None;
                        }
                        one = Some(i);
                    }
                }
                Some((x, one?))
            }
            _ => None,
        }
    }

    /// The value the first question of which alternative it is in `c` asks about.
    fn alt_subject(&self, c: TermId) -> Option<TermId> {
        match &self.cx.terms[c as usize] {
            Term::TagIs(y, TagKey::Alt(_)) => Some(*y),
            Term::Select(p, q, r) => self
                .alt_subject(*p)
                .or_else(|| self.alt_subject(*q))
                .or_else(|| self.alt_subject(*r)),
            _ => None,
        }
    }

    /// Whether the test `c` holds of `x` when it is alternative `i`; `None` when the test
    /// asks anything else.
    fn alt_truth(&self, c: TermId, x: TermId, i: usize) -> Option<bool> {
        match &self.cx.terms[c as usize] {
            Term::TagIs(y, TagKey::Alt(j)) if *y == x => Some(i == *j),
            Term::Const(v) => self.cx.as_bool(v),
            Term::Select(p, q, r) => {
                if self.alt_truth(*p, x, i)? {
                    self.alt_truth(*q, x, i)
                } else {
                    self.alt_truth(*r, x, i)
                }
            }
            _ => None,
        }
    }

    /// A chain of `select(tag_is(x, i), a, b)` as one Rust `match` on the look at `x`, each
    /// arm worked out with the alternative bound.
    pub(crate) fn alt_match(
        &mut self,
        _t: TermId,
        c: TermId,
        a: TermId,
        b: TermId,
        r: &Repr,
        cx: &Ctx,
    ) -> G<TokenStream> {
        let (x, i) = self.alt_test(c).unwrap();
        let mut arms = vec![(i, a)];
        let mut rest = b;
        while let Term::Select(c2, a2, b2) = self.cx.terms[rest as usize].clone() {
            if cx.plan.slots.contains(&rest) {
                break;
            }
            match self.alt_test(c2) {
                Some((y, j)) if y == x && !arms.iter().any(|z| z.0 == j) => {
                    arms.push((j, a2));
                    rest = b2;
                }
                _ => break,
            }
        }
        let ((name,), vars) = self.enum_store(x).unwrap();
        let InfoKind::Enum(alts) = self.store_of(x).unwrap().kind.clone() else {
            unreachable!()
        };
        let left: Vec<usize> = (0..alts.len())
            .filter(|j| !arms.iter().any(|z| z.0 == *j))
            .collect();
        let last = if left.len() == 1 { Some(left[0]) } else { None };
        // each arm the same field of its alternative: that field of the choice, a method
        if let Some(m) = self.alt_field(x, &arms, last.map(|l| (l, rest)), &alts) {
            let xe = self.expr(x, cx, false)?;
            let m = Ident::new(&m, Span::call_site());
            let e = quote!(#xe.#m());
            let fr = self.repr(_t)?;
            return self.coerce(e, &fr, r);
        }
        let look = self.look_ty(&name);
        // a `Copy` value is matched as itself
        let xe = if self.repr(x).is_ok_and(|r| self.is_copy(&r)) {
            self.expr(x, cx, false)?
        } else {
            self.expr_ref(x, cx)?
        };
        let mut out = Vec::new();
        let all: Vec<(Option<usize>, TermId)> = arms
            .iter()
            .map(|(j, t)| (Some(*j), *t))
            .chain(std::iter::once((last, rest)))
            .collect();
        for (j, body) in all {
            match j {
                Some(j) => {
                    let bind = format_ident!("__alt{}", j);
                    let ad = Rc::new(Desc::Extern(self.cx.extern_tys[alts[j].1].clone()));
                    let cast = self.cx.find_term(Term::Cast(x), &ad);
                    if let Some(ct) = cast {
                        self.alt_bind.push((ct, bind.clone()));
                    }
                    let e = self.expr_as(body, r, cx);
                    if cast.is_some() {
                        self.alt_bind.pop();
                    }
                    let e = e?;
                    let v = vars[j].clone();
                    out.push(quote!(#look::#v(#bind) => #e,));
                }
                None => {
                    let e = self.expr_as(body, r, cx)?;
                    out.push(quote!(_ => { #e }));
                }
            }
        }
        let gs = gs();
        if self.plain_store(x) {
            return Ok(quote!((match #xe { #(#out)* })));
        }
        Ok(quote!((match #gs::Store::look(#xe) { #(#out)* })))
    }

    /// The field every arm of a match on which alternative `x` is works out, when each arm
    /// is that field of its alternative (the same term, read from the alternative's stored
    /// fields) and the choice has it as a method of its own.
    fn alt_field(
        &mut self,
        x: TermId,
        arms: &[(usize, TermId)],
        last: Option<(usize, TermId)>,
        alts: &[(Ident, usize)],
    ) -> Option<String> {
        let Ok(Repr::Extern(own)) = self.repr(x) else {
            return None;
        };
        let own_fns = self.store_fns.get(&own)?;
        let all: Vec<(usize, TermId)> = arms.iter().copied().chain(last).collect();
        if all.len() != alts.len() {
            return None;
        }
        'field: for (fname, f) in own_fns {
            if !matches!(f, FieldFn::Method(..)) {
                continue;
            }
            for (j, body) in &all {
                let aty = alts[*j].1;
                let Some(ts) = self.store_terms.get(&aty) else {
                    continue 'field;
                };
                let Some((_, mt, names)) = ts.iter().find(|t| &t.0 == fname) else {
                    continue 'field;
                };
                let ad = Rc::new(Desc::Extern(self.cx.extern_tys[aty].clone()));
                let Some(view) = self.cx.find_term(Term::Cast(x), &ad) else {
                    continue 'field;
                };
                if !self.same_shape(*body, *mt, view, names, 0) {
                    continue 'field;
                }
            }
            return Some(fname.clone());
        }
        None
    }

    /// Whether `a` is `m` with each input `k` of `m` read as the field `names[k]` of `view`.
    fn same_shape(
        &self,
        a: TermId,
        m: TermId,
        view: TermId,
        names: &[String],
        depth: usize,
    ) -> bool {
        if depth > 64 {
            return false;
        }
        let (ta, tm) = (&self.cx.terms[a as usize], &self.cx.terms[m as usize]);
        if let Term::Port(k) = tm {
            return match ta {
                Term::Field(v, Value::Kw(n)) => {
                    *v == view && names.get(*k).is_some_and(|x| **x == **n)
                }
                Term::Cast(y) => self.same_shape(*y, m, view, names, depth + 1),
                _ => false,
            };
        }
        let (ka, km) = (ta.children(), tm.children());
        if ka.len() != km.len() || tm.with_children(&ka) != *ta {
            return false;
        }
        ka.iter()
            .zip(&km)
            .all(|(x, y)| self.same_shape(*x, *y, view, names, depth + 1))
    }

    /// The fields of a plain store's struct worked out from its stored fields: a known one is
    /// an associated `const` (`Inc::KIND`), a computed one a method (`Inc::result`), `const`
    /// where its body is.
    fn store_field_fns(&mut self, b: &BookItems, si: usize) -> G<TokenStream> {
        let Some((_, ge)) = b.store_fields.iter().find(|(i, _)| *i == si) else {
            return Ok(quote!());
        };
        let st = &b.stores[si];
        let StoreKind::Struct { fields } = &st.kind else {
            return Ok(quote!());
        };
        // every input is a stored field of the struct
        if !ge
            .ports
            .iter()
            .all(|p| fields.iter().any(|f| f.name == p.name))
        {
            return Ok(quote!());
        }
        let copy = self.is_copy(&Repr::Extern(st.ty));
        let saved = std::mem::replace(
            &mut self.port_fields,
            ge.ports
                .iter()
                .map(|p| Ident::new(&p.name, p.span))
                .collect(),
        );
        let (mut consts, mut items) = (Vec::new(), Vec::new());
        let mut fns = Vec::new();
        for o in &ge.outputs {
            if graph_compiler::rust_keyword(&o.name)
                || o.name.contains('_') && o.name.starts_with('_')
            {
                continue;
            }
            let Ok(r) = self.cx.repr_of(&o.desc, ge.span) else {
                continue;
            };
            let mut k = o.term;
            while let Term::Cast(x) = self.cx.terms[k as usize] {
                k = x;
            }
            let doc = format!(" `{}`, worked out from the stored fields.", o.name);
            if let Term::Const(v) = self.cx.terms[k as usize].clone() {
                // known: a constant of the struct
                let c = format_ident!("{}", super::upper_snake(&o.name), span = ge.span);
                let (ty, e) = match (&v, &r) {
                    (Value::Str(t), _) => {
                        let t: &str = t;
                        (quote!(&'static str), quote!(#t))
                    }
                    (_, Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Bool) => {
                        (self.ty(&r), self.const_expr(&v, &r)?)
                    }
                    _ => continue,
                };
                let doc = format!(" `{}`, known: a constant, not a field.", o.name);
                consts.push(quote!(#[doc = #doc] pub const #c: #ty = #e;));
                fns.push((o.name.clone(), FieldFn::Const(c, ty)));
                continue;
            }
            if !self.is_copy(&r) {
                continue;
            }
            let roots = vec![o.term];
            let p = plan(self.cx, &roots, &BTreeSet::new());
            if p.slots.iter().any(|t| *t != o.term) {
                continue;
            }
            let cx = Ctx {
                plan: &p,
                tpl: None,
                leaves: &[],
                ports: &ge.ports,
                locals: false,
            };
            let Ok(tr) = self.repr(o.term) else { continue };
            let Ok(body) = self
                .expr(o.term, &cx, true)
                .and_then(|e| self.coerce(e, &tr, &r))
            else {
                continue;
            };
            let body = super::unparen(body);
            let names: Vec<String> = ge.ports.iter().map(|p| p.name.clone()).collect();
            self.store_terms
                .entry(st.ty)
                .or_default()
                .push((o.name.clone(), o.term, names));
            let ty = self.ty(&r);
            let m = Ident::new(&o.name, ge.span);
            let constness = Self::const_body(&body);
            let kw = if constness { quote!(const) } else { quote!() };
            let recv = if copy { quote!(self) } else { quote!(&self) };
            items.push(quote! {
                #[doc = #doc]
                pub #kw fn #m(#recv) -> #ty {
                    #body
                }
            });
            fns.push((o.name.clone(), FieldFn::Method(m, ty, constness)));
        }
        self.port_fields = saved;
        self.store_fns.insert(st.ty, fns);
        if items.is_empty() && consts.is_empty() {
            return Ok(quote!());
        }
        let name = Ident::new(&st.name, st.span);
        Ok(quote! {
            impl #name {
                #(#consts)*
                #(#items)*
            }
        })
    }

    /// The fields every alternative of a choice works out, as the choice's own: each
    /// alternative's constant, or its method, by a `match`.
    fn choice_field_fns(
        &mut self,
        name: &Ident,
        vars: &[Ident],
        alts: &[(String, Span, usize)],
        tys: &[usize],
        own: usize,
        public: bool,
    ) -> TokenStream {
        let Some(first) = tys.first().and_then(|t| self.store_fns.get(t)).cloned() else {
            return quote!();
        };
        let copy = tys.iter().all(|t| self.is_copy(&Repr::Extern(*t)));
        let recv = if copy { quote!(self) } else { quote!(&self) };
        let mut items = Vec::new();
        let mut fns = Vec::new();
        for (fname, f0) in &first {
            let per: Option<Vec<FieldFn>> = tys
                .iter()
                .map(|t| {
                    self.store_fns
                        .get(t)
                        .and_then(|fs| fs.iter().find(|(n, _)| n == fname))
                        .map(|(_, f)| f.clone())
                })
                .collect();
            let Some(per) = per else { continue };
            let ty0 = f0.ty().to_string();
            if per.iter().any(|f| f.ty().to_string() != ty0) {
                continue;
            }
            let ty = f0.ty();
            let alt_tys: Vec<TokenStream> = alts
                .iter()
                .map(|(n, sp, _)| Ident::new(n, *sp).into_token_stream())
                .collect();
            let arms: Vec<TokenStream> = per
                .iter()
                .zip(vars)
                .zip(&alt_tys)
                .map(|((f, v), at)| match f {
                    FieldFn::Const(c, _) => quote!(#name::#v(_) => #at::#c,),
                    FieldFn::Method(m, _, _) => quote!(#name::#v(s) => s.#m(),),
                })
                .collect();
            let constness = per.iter().all(|f| match f {
                FieldFn::Const(..) => true,
                FieldFn::Method(_, _, c) => *c,
            });
            let kw = if constness { quote!(const) } else { quote!() };
            let m = Ident::new(fname, name.span());
            let doc = format!(" `{fname}` of the alternative it is.");
            let vis = if public { quote!(pub) } else { quote!() };
            items.push(quote! {
                #[doc = #doc]
                #vis #kw fn #m(#recv) -> #ty {
                    match self { #(#arms)* }
                }
            });
            fns.push((fname.clone(), FieldFn::Method(m, ty.clone(), constness)));
        }
        self.store_fns.insert(own, fns);
        if items.is_empty() {
            return quote!();
        }
        quote! {
            impl #name {
                #(#items)*
            }
        }
    }

    /// The Rust type of a stored field.
    fn field_ty(&mut self, d: &Rc<Desc>, span: Span) -> G<TokenStream> {
        let r = diag(self.cx.repr_of(d, span))?;
        match r {
            Repr::Int(_) | Repr::Ratio(_) | Repr::BigRatio | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Extern(_) => Ok(self.ty(&r)),
            other => Err(Error::new("E-UNSUPPORTED", span, format!("not built yet: a stored field kept as {other:?} (only numbers, Bools and values of a store are kept by stores so far)"))),
        }
    }

    /// The stores' Rust items and the known values of a store.
    pub(crate) fn store_items(&mut self, b: &BookItems) -> G<Vec<(ItemKey, TokenStream)>> {
        let gs = gs();
        let mut out = Keyed {
            cur: ItemKey::Value(String::new()),
            items: Vec::new(),
        };
        let needs_store = self.plain_needing_store();
        self.copy_stores.clear();
        for (si, s) in b.stores.iter().enumerate() {
            // a store is written when something written names it (or its path)
            let mut defines = vec![
                s.name.clone(),
                format!("{}Look", s.name),
                format!("{}Parts", s.name),
                format!("{}Shape", s.name),
            ];
            if let Some(e) = &s.ext {
                defines.push(e.to_string());
            }
            // written in the module of the file that defines it
            if let Some(m) = &s.module {
                defines.push(format!("mod:{m}"));
            }
            out.cur = ItemKey::Defines(defines);
            let name = Ident::new(&s.name, s.span);
            let look = format_ident!("{}Look", s.name, span = s.span);
            let parts = format_ident!("{}Parts", s.name, span = s.span);
            let store_ty: TokenStream = s.ext.clone().unwrap_or_else(|| quote!(#name));
            if matches!(s.kind, StoreKind::List { .. }) {
                // the library's store, or one named with `extern`: a `ListStore` already.
                // `List`'s own store also keeps lists of texts (`String`, not a `Store`), which
                // generated code only reads as a whole.
                let ty = s.ext.clone().unwrap();
                // the program's name for the store, and its pool's size
                if let Some((alias, len)) = self.names.aliases.get(&s.ty).cloned() {
                    let doc = format!(" `{}`, as the program names it.", s.name);
                    let (aty, len_item) = match (len, self.pool_size(s.ty)) {
                        (Some(len), Some(n)) => {
                            let n = Literal::usize_unsuffixed(n as usize);
                            let ldoc = format!(" The most members `{}` holds.", s.name);
                            (
                                with_last_literal(ty.clone(), quote!(#len)),
                                quote!(#[doc = #ldoc] pub const #len: usize = #n;),
                            )
                        }
                        _ => (ty.clone(), quote!()),
                    };
                    out.push(quote! {
                        #[doc = #doc]
                        pub type #alias = #aty;
                        #len_item
                    });
                }
                // (graph-std's own list stores are list stores: nothing to check)
                let path = ty.to_string().replace(' ', "");
                if path.starts_with("graph_std::") || path.starts_with("::graph_std::") {
                    continue;
                }
                out.push(quote! {
                    const _: () = {
                        fn is_list_store<S: #gs::ListStore>() {}
                        let _ = is_list_store::<#ty> as fn();
                    };
                });
                continue;
            }
            match &s.kind {
                StoreKind::Struct { fields } => {
                    let mut names = Vec::new();
                    let mut tys = Vec::new();
                    // each field's look, how it is looked at, and how it is copied back in; a
                    // text is looked at as a `&str` (a `String` is not a graph-std `Store`)
                    let (mut look_tys, mut looks, mut backs) = (Vec::new(), Vec::new(), Vec::new());
                    let mut lists = false;
                    let mut texts = false;
                    for f in fields {
                        let n = Ident::new(&f.name, f.span);
                        let text = matches!(self.cx.repr_of(&f.desc, f.span), Ok(Repr::Str));
                        // a Rust type the program only names may not be `Copy`
                        if let Ok(Repr::Extern(id)) = self.cx.repr_of(&f.desc, f.span) {
                            if !self.stores.contains_key(&id) {
                                texts = true;
                            }
                        }
                        // a field kept by a list store owns memory too: not `Copy`, and read
                        // out of a known value without dropping it (as a text is)
                        if f.store.is_some_and(|i| {
                            !matches!(
                                b.stores[i].kind,
                                StoreKind::Struct { .. }
                                    | StoreKind::Enum { .. }
                                    | StoreKind::Known { .. }
                            )
                        }) {
                            texts = true;
                            lists = true;
                        }
                        // a text is kept as a `Cow<'static, str>`: a known one is borrowed from
                        // fixed memory, so the store's values can be built in `const` code
                        let t = if text {
                            quote!(::std::borrow::Cow<'static, str>)
                        } else {
                            self.field_ty(&f.desc, f.span)?
                        };
                        if text {
                            texts = true;
                            look_tys.push(quote!(&'a str));
                            looks.push(quote!(::core::convert::AsRef::<str>::as_ref(&self.#n)));
                            backs.push(quote!(::std::borrow::Cow::Owned(l.#n.to_string())));
                        } else {
                            look_tys.push(quote!(<#t as #gs::Store>::Look<'a>));
                            looks.push(quote!(#gs::Store::look(&self.#n)));
                            backs.push(quote!(<#t as #gs::Store>::from_look(l.#n)));
                        }
                        names.push(n);
                        tys.push(t);
                    }
                    let life = if fields.is_empty() {
                        quote!(pub __look: ::core::marker::PhantomData<&'a ()>,)
                    } else {
                        quote!()
                    };
                    let life_init = if fields.is_empty() {
                        quote!(__look: ::core::marker::PhantomData,)
                    } else {
                        quote!()
                    };
                    let copy = if texts { quote!() } else { quote!(Copy,) };
                    // (only where a program's field is not named as Rust names fields)
                    let allow_snake = if fields.iter().all(|f| {
                        f.name
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    }) {
                        quote!()
                    } else {
                        quote!(#[allow(non_snake_case)])
                    };
                    let look_eq = if self.no_float(&Repr::Extern(s.ty), 0) {
                        quote!(Eq, Hash,)
                    } else {
                        quote!()
                    };
                    if s.ext.is_none() {
                        // chosen by the compiler: a plain struct, looked at in place, and a known
                        // value of it a plain `const`
                        let _ = (&looks, &backs, &life_init, lists);
                        // asked to be a store: its look made from the definition, a field at a
                        // time (a text as a `&str`, a number as itself, anything else by
                        // reference)
                        let store = if needs_store.contains(&name.to_string()) {
                            let (mut lt, mut lk, mut bk) = (Vec::new(), Vec::new(), Vec::new());
                            for (f, t) in fields.iter().zip(&tys) {
                                let n = Ident::new(&f.name, f.span);
                                let r = self.cx.repr_of(&f.desc, f.span).ok();
                                match r {
                                    Some(Repr::Str) => {
                                        lt.push(quote!(&'a str));
                                        lk.push(quote!(&self.#n));
                                        bk.push(
                                            quote!(::std::borrow::Cow::Owned(l.#n.to_string())),
                                        );
                                    }
                                    Some(ref r) if self.is_copy(r) => {
                                        lt.push(quote!(#t));
                                        lk.push(quote!(self.#n));
                                        bk.push(quote!(l.#n));
                                    }
                                    _ => {
                                        lt.push(quote!(&'a #t));
                                        lk.push(quote!(&self.#n));
                                        bk.push(quote!(l.#n.clone()));
                                    }
                                }
                            }
                            quote! {
                                /// A look at a value of this set, whichever store keeps it.
                                #[derive(Clone, Copy, Debug, PartialEq, #look_eq)]
                                #allow_snake
                                pub struct #look<'a> { #(pub #names: #lt,)* #life }
                                /// The program keeps it in a store that asks its members to be
                                /// stores.
                                impl #gs::Store for #name {
                                    type Look<'a> = #look<'a>;
                                    type Parts = #name;
                                    fn look(&self) -> #look<'_> {
                                        #look { #(#names: #lk,)* #life_init }
                                    }
                                    fn make(p: #name) -> Self {
                                        p
                                    }
                                    fn from_look(l: #look<'_>) -> Self {
                                        #name { #(#names: #bk,)* }
                                    }
                                }
                            }
                        } else {
                            quote!()
                        };
                        if !texts {
                            self.copy_stores.insert(s.ty);
                        }
                        let default = if self.has_default(&Repr::Extern(s.ty), 0) {
                            quote!(Default,)
                        } else {
                            quote!()
                        };
                        // its shape trait when Rust is given the type by name (a store of
                        // Rust's own may then answer it too)
                        let named = b.exported.iter().any(|e| {
                            e.path.is_none()
                                && graph_compiler::book::lower::upper_camel(&e.name.name) == s.name
                        });
                        let shape = if named {
                            self.shape_trait(&name, fields, &tys, None, s.module.clone())
                        } else {
                            quote!()
                        };
                        let eq = if self.no_float(&Repr::Extern(s.ty), 0) {
                            quote!(Eq, Hash,)
                        } else {
                            quote!()
                        };
                        let field_fns = self.store_field_fns(b, si)?;
                        out.push(quote! {
                            #[derive(Clone, #copy #default Debug, PartialEq, #eq)]
                            #allow_snake
                            pub struct #name { #(pub #names: #tys,)* }
                            #field_fns
                            #store
                            #shape
                        });
                        continue;
                    }
                    // a list's look (a view) is not compared
                    let look_eq = if lists { quote!() } else { quote!(PartialEq,) };
                    let _ = &allow_snake;
                    let shape = self.shape_trait(
                        &name,
                        fields,
                        &tys,
                        Some((look.clone(), store_ty.clone())),
                        s.module.clone(),
                    );
                    out.push(shape);
                    out.push(quote! {
                        /// A look at a value of this set, whichever store keeps it (graph-std `Store`).
                        #[derive(Clone, Copy, Debug, #look_eq)]
                        #allow_snake
                        pub struct #look<'a> { #(pub #names: #look_tys,)* #life }
                        /// What it takes to make a value of this set.
                        #[derive(Clone, #copy Debug, PartialEq)]
                        #allow_snake
                        pub struct #parts { #(pub #names: #tys,)* }
                    });
                    if s.ext.is_none() {
                        // a known value is built in `const` code. With a text among its parts,
                        // `Parts` has a destructor that `const` code may not run, so the parts
                        // are read out of it without dropping it (each read once, moved)
                        let known = if texts {
                            quote! {
                                impl<K: #gs::Known<Data = #parts>> #gs::FromKnown<K> for #name {
                                    const VALUE: Self = {
                                        let __d = ::core::mem::ManuallyDrop::new(K::DATA);
                                        let __p = &__d as *const ::core::mem::ManuallyDrop<#parts> as *const #parts;
                                        unsafe { #name { #(#names: ::core::ptr::read(&(*__p).#names),)* } }
                                    };
                                }
                            }
                        } else {
                            quote! {
                                impl<K: #gs::Known<Data = #parts>> #gs::FromKnown<K> for #name {
                                    const VALUE: Self = #name { #(#names: K::DATA.#names,)* };
                                }
                            }
                        };
                        out.push(quote! {
                            /// The default store: its given fields that are not known to one value.
                            #[derive(Clone, #copy Debug, PartialEq)]
                            #allow_snake
                            pub struct #name { #(pub #names: #tys,)* }
                            impl #gs::Store for #name {
                                type Look<'a> = #look<'a>;
                                type Parts = #parts;
                                fn look(&self) -> #look<'_> { #look { #(#names: #looks,)* #life_init } }
                                fn make(p: #parts) -> Self { #name { #(#names: p.#names,)* } }
                                fn from_look(l: #look<'_>) -> Self { #name { #(#names: #backs,)* } }
                            }
                            #known
                        });
                    }
                }
                StoreKind::List { .. } => unreachable!(),
                StoreKind::Option { .. } | StoreKind::Map { .. } => continue,
                StoreKind::Choice { values, tags } => {
                    let mut vars = Vec::new();
                    // `Copy`, `Eq` and `Hash` when every value's Rust type has them
                    let (mut copy, mut eq) = (true, true);
                    for (n, v) in values {
                        let r = diag(self.cx.repr_of(v, s.span))?;
                        copy &= self.is_copy(&r);
                        eq &= self.no_float(&r, 0);
                        let t = self.ty(&r);
                        let i = Ident::new(n, s.span);
                        vars.push(quote!(#i(#t)));
                    }
                    for (n, _) in tags {
                        let i = Ident::new(n, s.span);
                        vars.push(quote!(#i));
                    }
                    // (a value or tags keeps the API it had: read by reference; tags alone
                    // are given and read by value, codegen loop 6)
                    if copy && values.len() != 1 {
                        self.copy_stores.insert(s.ty);
                    }
                    let copy = if copy { quote!(Copy,) } else { quote!() };
                    let eq = if eq { quote!(Eq, Hash,) } else { quote!() };
                    let doc = if values.len() > 1 {
                        " One of several kinds of value (book section 12)."
                    } else {
                        " A value or one of some tags (book section 12)."
                    };
                    out.push(quote! {
                        #[doc = #doc]
                        #[derive(Clone, #copy Debug, PartialEq, #eq)]
                        pub enum #name { #(#vars,)* }
                    });
                }
                StoreKind::Known { alts } => {
                    let vars: Vec<Ident> = alts.iter().map(|(n, sp)| Ident::new(n, *sp)).collect();
                    // (codegen loop 6) a tag is `Copy`: given and read by value
                    self.copy_stores.insert(s.ty);
                    out.push(quote! {
                        /// One of some known values: which one it is (book section 6).
                        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                        pub enum #name { #(#vars,)* }
                    });
                }
                StoreKind::Enum { alts } => {
                    let vars: Vec<Ident> =
                        alts.iter().map(|(n, sp, _)| Ident::new(n, *sp)).collect();
                    let tys: Vec<TokenStream> = alts
                        .iter()
                        .map(|(_, _, i)| self.cx.extern_tys[b.stores[*i].ty].tokens.clone())
                        .collect();
                    // `Copy` and comparable looks only when every alternative's store is plain
                    let mut plain = |i: usize| -> bool {
                        match &b.stores[i].kind {
                            StoreKind::Struct { fields } => fields.iter().all(|f| {
                                f.store.is_none()
                                    && match self.cx.repr_of(&f.desc, f.span) {
                                        Ok(Repr::Str) => false,
                                        // a Rust type the program only names may not be `Copy`
                                        Ok(Repr::Extern(id)) => self.stores.contains_key(&id),
                                        _ => true,
                                    }
                            }),
                            _ => false,
                        }
                    };
                    let all_plain = alts.iter().all(|(_, _, i)| plain(*i));
                    let copy = if all_plain { quote!(Copy,) } else { quote!() };
                    if s.ext.is_none() {
                        // chosen by the compiler: a plain enum of its alternatives
                        let store = self.plain_store_impl(&name, &needs_store);
                        if all_plain {
                            self.copy_stores.insert(s.ty);
                        }
                        let eq = if self.no_float(&Repr::Extern(s.ty), 0) {
                            quote!(Eq, Hash,)
                        } else {
                            quote!()
                        };
                        let atys: Vec<usize> =
                            alts.iter().map(|(_, _, i)| b.stores[*i].ty).collect();
                        // (codegen loop 6, README "Conventions" 6) the choice's fields are
                        // its API when the program exports it by name; else each is private,
                        // written only when the expansion reads it
                        let named = b.exported.iter().any(|e| {
                            e.path.is_none() && graph_compiler::book::lower::upper_camel(&e.name.name) == s.name
                        });
                        let field_fns = self.choice_field_fns(&name, &vars, alts, &atys, s.ty, named);
                        out.push(quote! {
                            #[derive(Clone, #copy Debug, PartialEq, #eq)]
                            pub enum #name { #(#vars(#tys),)* }
                            #field_fns
                            #store
                        });
                        continue;
                    }
                    let look_eq = if all_plain {
                        quote!(PartialEq,)
                    } else {
                        quote!()
                    };
                    out.push(quote! {
                        /// A look at a value of this choice: which alternative, and a look at it.
                        #[derive(Clone, Copy, Debug, #look_eq)]
                        pub enum #look<'a> { #(#vars(<#tys as #gs::Store>::Look<'a>),)* }
                        /// What it takes to make a value of this choice.
                        #[derive(Clone, #copy Debug, PartialEq)]
                        pub enum #parts { #(#vars(#tys),)* }
                    });
                    if s.ext.is_none() {
                        out.push(quote! {
                            /// The default store of a choice: an `enum` of its alternatives' stores.
                            #[derive(Clone, #copy Debug, PartialEq)]
                            pub enum #name { #(#vars(#tys),)* }
                            impl #gs::Store for #name {
                                type Look<'a> = #look<'a>;
                                type Parts = #parts;
                                fn look(&self) -> #look<'_> { match self { #(#name::#vars(x) => #look::#vars(#gs::Store::look(x)),)* } }
                                fn make(p: #parts) -> Self { match p { #(#parts::#vars(x) => #name::#vars(x),)* } }
                                fn from_look(l: #look<'_>) -> Self { match l { #(#look::#vars(x) => #name::#vars(<#tys as #gs::Store>::from_look(x)),)* } }
                            }
                        });
                    }
                }
            }
            if s.ext.is_some() {
                // the type named with `extern` must be a store of this set
                out.push(quote! {
                    const _: () = {
                        fn is_store<S: for<'a> #gs::Store<Look<'a> = #look<'a>, Parts = #parts>>() {}
                        let _ = is_store::<#store_ty> as fn();
                    };
                });
            }
        }
        for k in &b.known_sets {
            out.cur = ItemKey::Value(k.name.clone());
            let name = Ident::new(&k.name, k.span);
            let marker = format_ident!("__known_{}", k.name);
            let (et, lits): (TokenStream, Vec<TokenStream>) = if matches!(*k.elem, Desc::Str) {
                (
                    quote!(&'static str),
                    k.members
                        .iter()
                        .map(|m| match m {
                            Value::Str(s) => {
                                let s: &str = s;
                                quote!(#s)
                            }
                            _ => quote!(),
                        })
                        .collect(),
                )
            } else {
                let r = diag(self.cx.repr_of(&k.elem, k.span))?;
                let mut ls = Vec::new();
                for m in &k.members {
                    ls.push(self.const_expr(m, &r)?);
                }
                (self.ty(&r), ls)
            };
            out.push(quote! {
                #[doc(hidden)]
                #[allow(non_camel_case_types)]
                pub struct #marker;
                impl #gs::Known for #marker {
                    type Data = &'static [#et];
                    const DATA: &'static [#et] = &[#(#lits),*];
                }
                /// A known set made from a list, kept by the library's set store in fixed memory.
                #[allow(non_upper_case_globals)]
                pub const #name: #gs::HashSetStore<#et> = const { <#gs::HashSetStore<#et> as #gs::FromKnown<#marker>>::VALUE };
            });
        }
        for k in &b.knowns {
            out.cur = ItemKey::Value(k.name.clone());
            let s = &b.stores[k.store];
            if let StoreKind::List { elem } = &s.kind {
                let ty = s.ext.clone().unwrap();
                let r = diag(self.cx.repr_of(elem, k.span))?;
                let et = self.ty(&r);
                let mut lits = Vec::new();
                for v in &k.fields {
                    lits.push(self.const_expr(v, &r)?);
                }
                let name = Ident::new(&k.name, k.span);
                let marker = format_ident!("__known_{}", k.name);
                out.push(quote! {
                    #[doc(hidden)]
                    #[allow(non_camel_case_types)]
                    pub struct #marker;
                    impl #gs::Known for #marker {
                        type Data = &'static [#et];
                        const DATA: &'static [#et] = &[#(#lits),*];
                    }
                    /// A known list, built by its store in `const` code.
                    #[allow(non_upper_case_globals)]
                    pub const #name: #ty = const { <#ty as #gs::FromKnown<#marker>>::VALUE };
                });
                continue;
            }
            let StoreKind::Struct { fields } = &s.kind else {
                continue;
            };
            let name = Ident::new(&k.name, k.span);
            let marker = format_ident!("__known_{}", k.name);
            let parts = format_ident!("{}Parts", s.name);
            let store_ty: TokenStream = self.cx.extern_tys[s.ty].tokens.clone();
            let mut inits = Vec::new();
            for (f, v) in fields.iter().zip(&k.fields) {
                let r = diag(self.cx.repr_of(&f.desc, f.span))?;
                let e = match v {
                    Value::Str(t) => {
                        let t: &str = t;
                        quote!(::std::borrow::Cow::Borrowed(#t))
                    }
                    _ => self.const_expr(v, &r)?,
                };
                let n = Ident::new(&f.name, f.span);
                inits.push(quote!(#n: #e));
            }
            if s.ext.is_none() {
                // a plain struct: the value itself, a `const`
                out.push(quote! {
                    #[allow(non_upper_case_globals)]
                    pub const #name: #store_ty = #store_ty { #(#inits,)* };
                });
                continue;
            }
            out.push(quote! {
                #[doc(hidden)]
                #[allow(non_camel_case_types)]
                pub struct #marker;
                impl #gs::Known for #marker {
                    type Data = #parts;
                    const DATA: #parts = #parts { #(#inits,)* };
                }
                /// A known value, built by its store in `const` code.
                #[allow(non_upper_case_globals)]
                pub const #name: #store_ty = const { <#store_ty as #gs::FromKnown<#marker>>::VALUE };
            });
        }
        Ok(out.items)
    }
}

/// What a generated item is, for writing only what Rust sees and what that needs: a
/// constant or a struct Rust runs, by its name in the program (written when visible), or a
/// type, by the Rust names (or path) it defines (written when visible or named by something
/// written).
/// A type path with its last literal argument replaced (`PoolVec<u16, 8>` → `PoolVec<u16,
/// N>`).
fn with_last_literal(ts: TokenStream, by: TokenStream) -> TokenStream {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let Some(k) = v.iter().rposition(|t| matches!(t, TokenTree::Literal(_))) else {
        return v.into_iter().collect();
    };
    let mut out: TokenStream = v[..k].iter().cloned().collect();
    out.extend(by);
    out.extend(v[k + 1..].iter().cloned());
    out
}

#[derive(Clone, Debug)]
pub enum ItemKey {
    Value(String),
    Defines(Vec<String>),
}

/// Items pushed under the current key.
struct Keyed {
    cur: ItemKey,
    items: Vec<(ItemKey, TokenStream)>,
}

impl Keyed {
    fn push(&mut self, t: TokenStream) {
        self.items.push((self.cur.clone(), t));
    }
}

/// A program compiled and written as Rust items, or a `compile_error!` that says why not.
pub fn expand(source: graph_compiler::Source<'_>, tooling: super::Tooling) -> TokenStream {
    // a program on events is one `App` too (book: State, "In Rust")
    // a program on events is one `App` (book: State, "In Rust"); what it exports besides is
    // written as for any program
    let app = source.program().and_then(|p| {
        // (a program's text says what Rust sees: `x.build.visible: true;`)
        let exports = !graph_compiler::book::settings::visible_in_text(&p).is_empty();
        super::events::app(&p).map(|a| (a, exports))
    });
    let r = match app {
        Ok((Some(app), false)) => Ok(app),
        Ok((app, _)) => source.lower().and_then(|mut c| super::generate(&mut c, tooling)).map(|items| quote::quote!(#items #app)),
        Err(e) => Err(e),
    };
    match r {
        Ok(t) => with_number_features(t),
        Err(d) => {
            let msg = format!("{}: {}", d.code, d.text());
            quote::quote_spanned!(d.at => ::core::compile_error!(#msg);)
        }
    }
}

/// The features of graph-std that Rust code names (NUMBERS_PROPOSAL 4.2, "pay for what you
/// use"): `rational` for a `Ratio`, `bigrational` for a `BigRational` or `BigInt`. A program
/// of whole numbers, texts and `F64`s needs none, and depends on no number crate.
pub fn std_features(rust: &str) -> Vec<&'static str> {
    let names = |w: &str| {
        rust.match_indices(w).any(|(i, _)| {
            let before = rust[..i].trim_end();
            before.ends_with("graph_std ::") || before.ends_with("graph_std::")
        })
    };
    let mut out = if names("BigRational") || names("BigInt") {
        vec!["bigrational"]
    } else if names("Ratio") {
        vec!["rational"]
    } else {
        Vec::new()
    };
    if names("rayon") {
        out.push("parallel");
    }
    out
}

/// Generated code that names graph-std's exact numbers names the feature that has them too,
/// so that a crate without it is told which to switch on (`graph_std::RationalFeature`).
fn with_number_features(t: TokenStream) -> TokenStream {
    let text = t.to_string();
    let mut out = t;
    for f in std_features(&text) {
        let (marker, doc) = match f {
            "bigrational" => (quote::quote!(::graph_std::BigRationalFeature), " graph-std's `rational`/`bigrational` feature must be on (the `graph` crate's too)."),
            "parallel" => (quote::quote!(::graph_std::ParallelFeature), " graph-std's `parallel` feature must be on (the `graph` crate's too): a walk runs at once."),
            _ => (quote::quote!(::graph_std::RationalFeature), " graph-std's `rational`/`bigrational` feature must be on (the `graph` crate's too)."),
        };
        out = quote::quote! {
            #out
            #[doc = #doc]
            const _: #marker = #marker;
        };
    }
    out
}

/// Go-to-definition for a program in the book's notation (book section 12: "go-to-definition
/// from the Rust item lands on the statement"). A dead function mirrors the program's scopes:
/// each name made is a `let` at its own span, each use a read at the use's span, so Rust
/// tooling finds the statement. A library set with a Rust form (`Int32`) is a use of that
/// Rust type, and the path of an `extern` line a use of the Rust item.
pub fn nav(b: &BookItems) -> TokenStream {
    use graph_syntax::book as ast;
    let mut n = BookNav {
        scopes: vec![Vec::new()],
        out: Vec::new(),
        rust_fns: Default::default(),
        rust_tys: Default::default(),
        outer: Vec::new(),
        library: library_names().into_iter().map(|x| x.0).collect(),
    };
    let mut top = Vec::new();
    for it in &b.program.items {
        match it {
            ast::Item::Statement(st) => {
                if let ast::Left::Pattern(p) = &st.left {
                    for nm in p.names() {
                        if !top.iter().any(|x: &String| *x == nm.name) {
                            top.push(nm.name.to_string());
                            n.decl(&nm.name, nm.span);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    for it in &b.program.items {
        match it {
            ast::Item::ExternRustFn(e) => {
                let p = e
                    .path
                    .as_ref()
                    .map(|p| p.tokens.clone())
                    .unwrap_or_else(|| Ident::new(&e.name.name, e.name.span).into_token_stream());
                n.rust_fns.insert(e.name.name.to_string(), p.clone());
                let q = nav::respan_last(&p, e.name.span);
                n.outer.push(quote!(let _ = &#q;));
                for x in e.inputs.iter().chain(std::iter::once(&e.output)) {
                    n.expr(x);
                }
            }
            ast::Item::ExternType(e) if !top.iter().any(|x: &String| *x == e.name.name) => {
                let p = e
                    .path
                    .as_ref()
                    .map(|p| p.tokens.clone())
                    .unwrap_or_else(|| Ident::new(&e.name.name, e.name.span).into_token_stream());
                n.rust_tys.insert(e.name.name.to_string(), p);
            }
            _ => {}
        }
    }
    // what says Rust sees a name names the definition: go-to-definition from it lands on the
    // statement
    for e in &b.exported {
        n.usage(&e.name.name, e.name.span);
    }
    for (name, path) in &b.externs {
        if let Some(p) = path {
            let q = nav::respan_last(&p.tokens, p.span);
            n.outer
                .push(quote!(let _: ::core::option::Option<#q> = ::core::option::Option::None;));
        }
        n.usage(&name.name, name.span);
    }
    for it in &b.program.items {
        if let ast::Item::Statement(st) = it {
            n.statement(st, false);
        }
    }
    // each binder and use once (a statement met by several paths is written once)
    let mut seen = BTreeSet::new();
    let out: Vec<TokenStream> = n
        .out
        .into_iter()
        .filter(|t| seen.insert(format!("{t:?}")))
        .collect();
    // Only for Rust tooling: rust-analyzer sets `cfg(rust_analyzer)`, so a build (and
    // `cargo graph expand`) has none of it. In a module of its own, so that the program's
    // names as locals do not meet the Rust items of the same names; the Rust items named
    // with `extern` are read where the program's own items are in scope (a path such as
    // `graph_std::PoolVec<Event, 2>` names a generated `Event`).
    let outer = n.outer;
    quote! {
        #[cfg(rust_analyzer)]
        #[allow(warnings, clippy::all)]
        mod __graph_navigation {
            fn __graph_navigation() {
                #(#out)*
            }
        }
        #[cfg(rust_analyzer)]
        #[allow(warnings, clippy::all)]
        fn __graph_rust_items() {
            #(#outer)*
        }
    }
}

struct BookNav {
    scopes: Vec<Vec<String>>,
    out: Vec<TokenStream>,
    /// Names of Rust functions and of Rust types with no definition (`extern`), with paths.
    rust_fns: std::collections::HashMap<String, TokenStream>,
    rust_tys: std::collections::HashMap<String, TokenStream>,
    /// The library's names: a use lands on `graph::library`.
    library: Vec<String>,
    /// Reads of Rust items named with `extern`, made outside the module of the locals.
    outer: Vec<TokenStream>,
}

impl BookNav {
    fn known(&self, n: &str) -> bool {
        self.scopes.iter().any(|s| s.iter().any(|x| x == n))
            || graph_compiler::book::opfields::is_library_tag(n)
    }
    fn decl(&mut self, n: &str, span: Span) {
        self.scopes.last_mut().unwrap().push(n.to_string());
        if let Some(i) = nav::ident(n, span) {
            self.out.push(quote!(let #i = ();));
        }
    }
    fn usage(&mut self, n: &str, span: Span) {
        // the library's tags (`None`, `Missing`, …) have no item to go to
        if graph_compiler::book::opfields::is_library_tag(n)
            && !self.scopes.iter().any(|s| s.iter().any(|x| x == n))
        {
            return;
        }
        if self.known(n) {
            if let Some(i) = nav::ident(n, span) {
                self.out.push(quote!(let _ = &#i;));
            }
        } else if let Some(p) = self.rust_fns.get(n) {
            let p = nav::respan_last(p, span);
            self.outer.push(quote!(let _ = &#p;));
        } else if let Some(p) = self.rust_tys.get(n) {
            let p = nav::respan_last(p, span);
            self.outer
                .push(quote!(let _: ::core::option::Option<#p> = ::core::option::Option::None;));
        } else if let Some(p) = nav::prelude_type(n) {
            // a library set with a Rust form (`Int32`, `F64`) is a use of that Rust type
            let p = nav::respan_last(&p, span);
            self.out
                .push(quote!(let _: ::core::option::Option<#p> = ::core::option::Option::None;));
        } else if self.library.iter().any(|x| x == n) {
            let i = Ident::new(n, span);
            self.out.push(quote!(let _: ::core::option::Option<::graph::library::#i> = ::core::option::Option::None;));
        }
    }
    fn block(&mut self, f: impl FnOnce(&mut Self)) {
        let saved = std::mem::take(&mut self.out);
        self.scopes.push(Vec::new());
        f(self);
        self.scopes.pop();
        let inner = std::mem::replace(&mut self.out, saved);
        self.out.push(quote!({ #(#inner)* }));
    }
    /// A statement whose names are already made in this scope: its right, and the sets in its
    /// left pattern.
    fn statement(&mut self, st: &graph_syntax::book::Statement, _local: bool) {
        use graph_syntax::book as ast;
        match &st.left {
            ast::Left::Pattern(p) => self.pattern_sets(p),
            ast::Left::Condition(e) => self.expr(e),
        }
        self.expr(&st.right);
    }
    fn pattern_sets(&mut self, p: &graph_syntax::book::Pattern) {
        use graph_syntax::book::PatternKind as P;
        match &p.kind {
            P::Name(_) | P::Any => {}
            P::Within { pattern, set } => {
                self.pattern_sets(pattern);
                self.expr(set);
            }
            P::List { items, rest } => {
                items.iter().for_each(|x| self.pattern_sets(x));
                if let Some(r) = rest {
                    self.pattern_sets(r);
                }
            }
            P::Struct { fields } => fields.iter().for_each(|f| self.pattern_sets(&f.pattern)),
            P::Seq { parts } => parts.iter().for_each(|x| self.pattern_sets(x.inner())),
            P::Test(e) => self.expr(e),
        }
    }
    /// A pattern of a `match` arm or a `for`: a name already meaning a set at the top is a
    /// test against it; any other name is new.
    fn arm_pattern(&mut self, p: &graph_syntax::book::Pattern, top: bool) {
        use graph_syntax::book::PatternKind as P;
        match &p.kind {
            P::Name(nm) => {
                if top && self.known(&nm.name) {
                    self.usage(&nm.name, nm.span)
                } else {
                    self.decl(&nm.name, nm.span)
                }
            }
            P::Any => {}
            P::Within { pattern, set } => {
                self.expr(set);
                self.arm_pattern(pattern, false);
            }
            P::List { items, rest } => {
                items.iter().for_each(|x| self.arm_pattern(x, false));
                if let Some(r) = rest {
                    self.arm_pattern(r, false);
                }
            }
            P::Struct { fields } => fields
                .iter()
                .for_each(|f| self.arm_pattern(&f.pattern, false)),
            P::Seq { parts } => parts.iter().for_each(|x| self.arm_pattern(x.inner(), false)),
            P::Test(e) => self.expr(e),
        }
    }
    fn expr(&mut self, e: &graph_syntax::book::Expr) {
        use graph_syntax::book::ExprKind as K;
        match &e.kind {
            K::Name(n) => self.usage(&n.name, n.span),
            K::Field { base, .. } => self.expr(base),
            K::Index { base, index } => {
                self.expr(base);
                self.expr(index);
            }
            K::Slice { base, from, to } => {
                self.expr(base);
                from.iter().chain(to.iter()).for_each(|x| self.expr(x));
            }
            K::Range { from, to } => {
                self.expr(from);
                to.iter().for_each(|x| self.expr(x));
            }
            K::Neg(x) | K::Not(x) | K::In(x) => self.expr(x),
            K::Bound { value, .. } => self.expr(value),
            K::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            K::List { items, rest } => {
                items.iter().for_each(|x| self.expr(x));
                rest.iter().for_each(|x| self.expr(x));
            }
            K::Concat { parts, .. } => parts.iter().for_each(|x| self.expr(x.inner())),
            K::Repeat { group, count } => {
                self.expr(group);
                self.expr(count);
            }
            K::Struct { entries } => self.block(|n| {
                use graph_syntax::book as ast;
                for en in entries {
                    if let ast::Entry::Statement(st) = en {
                        if let ast::Left::Pattern(p) = &st.left {
                            for nm in p.names() {
                                n.decl(&nm.name, nm.span);
                            }
                        }
                    }
                }
                for en in entries {
                    match en {
                        ast::Entry::Statement(st) => n.statement(st, true),
                        ast::Entry::Copy { from, .. } => n.expr(from),
                        ast::Entry::Rule(r) => n.block(|n| {
                            n.arm_pattern(&r.key, true);
                            n.expr(&r.value);
                        }),
                    }
                }
            }),
            K::ListFor(f) | K::StructFor(f) => self.block(|n| {
                use graph_syntax::book as ast;
                for ast::Clause { pattern, list, .. } in &f.clauses {
                    n.expr(list);
                    n.arm_pattern(pattern, true);
                }
                n.expr(&f.body);
            }),
            K::Match { subject, arms } => {
                self.expr(subject);
                for a in arms {
                    self.block(|n| {
                        n.arm_pattern(&a.pattern, true);
                        n.expr(&a.result);
                    });
                }
            }
            _ => {}
        }
    }
}

/// The doc comments of a program's names (section 2, "Doc comments"), by name: those of its
/// own statements and of the files it includes, as the text a Rust doc comment has. An
/// example in the language (a fenced block with no info string) is marked `graph`, so that
/// rustdoc shows it and does not take it for Rust to test.
pub fn program_docs(p: &graph_syntax::book::Program) -> BTreeMap<String, String> {
    use graph_syntax::book as ast;
    fn walk(items: &[ast::Item], out: &mut BTreeMap<String, String>) {
        for it in items {
            let (name, doc) = match it {
                ast::Item::Statement(st) => match (st.left.as_name(), &st.doc) {
                    (Some(n), Some(d)) => (n.name.clone(), d),
                    _ => continue,
                },
                ast::Item::Scope(sc) => {
                    walk(&sc.items, out);
                    continue;
                }
                _ => continue,
            };
            let d = rust_doc(doc);
            out.entry(name.to_string())
                .and_modify(|x| {
                    x.push_str("\n\n");
                    x.push_str(&d);
                })
                .or_insert(d);
        }
    }
    let mut out = BTreeMap::new();
    walk(&p.items, &mut out);
    out
}

/// A doc text as a Rust doc comment says it: each line after a space, and a fence with no
/// info string (or `ignore`, `refused`) marked `graph`.
fn rust_doc(doc: &str) -> String {
    // (codegen loop 6) only a fence that opens a block: the one that closes it has no info
    // string
    let mut open = false;
    doc.lines()
        .map(|l| {
            let t = l.trim_start();
            let fence = if t.starts_with("```") { "```" } else if t.starts_with("~~~") { "~~~" } else { "" };
            let info = t.get(3..).unwrap_or("").trim();
            let opens = !fence.is_empty() && !open;
            if !fence.is_empty() {
                open = !open;
            }
            if opens && matches!(info, "" | "ignore" | "refused") {
                format!(" {fence}graph")
            } else {
                format!(" {l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `docs` put on the items of an expansion that a program's names became: a `pub struct`,
/// `enum`, `type`, `const` or `fn` (in any module) whose name is the program's name or that
/// name in UpperCamelCase (`pace` is `struct Pace`). Each item gets the doc of its name
/// once; the items it does not name are as they were.
pub fn add_docs(ts: TokenStream, docs: &BTreeMap<String, String>) -> TokenStream {
    use proc_macro2::{Group, TokenTree};
    if docs.is_empty() {
        return ts;
    }
    let mut by_rust: BTreeMap<String, &String> = BTreeMap::new();
    for (n, d) in docs {
        by_rust.entry(n.clone()).or_insert(d);
        by_rust
            .entry(graph_compiler::book::lower::upper_camel(n))
            .or_insert(d);
    }
    fn go(ts: TokenStream, by_rust: &BTreeMap<String, &String>, done: &mut BTreeSet<String>) -> TokenStream {
        let toks: Vec<TokenTree> = ts.into_iter().collect();
        let mut out: Vec<TokenTree> = Vec::with_capacity(toks.len());
        let word = |t: Option<&TokenTree>, w: &str| matches!(t, Some(TokenTree::Ident(i)) if i == w);
        let mut i = 0;
        while i < toks.len() {
            // `pub struct Name`, `pub const fn name`, …
            if word(toks.get(i), "pub") {
                let mut k = i + 1;
                if word(toks.get(k), "const") && word(toks.get(k + 1), "fn") {
                    k += 1;
                }
                let kind_ok = ["struct", "enum", "type", "const", "fn", "trait"].iter().any(|w| word(toks.get(k), w));
                if kind_ok {
                    if let Some(TokenTree::Ident(name)) = toks.get(k + 1) {
                        let n = name.to_string();
                        if let Some(d) = by_rust.get(&n) {
                            if done.insert(n) {
                                // before the item's attributes, as a `///` is written
                                let mut at = out.len();
                                while at >= 2
                                    && matches!(&out[at - 1], TokenTree::Group(g) if g.delimiter() == proc_macro2::Delimiter::Bracket)
                                    && matches!(&out[at - 2], TokenTree::Punct(p) if p.as_char() == '#')
                                {
                                    at -= 2;
                                }
                                // (codegen loop 6) the program's doc is the item's: the
                                // expansion's own words for it go
                                let mut j = at;
                                while j + 1 < out.len() {
                                    let is_doc = matches!(&out[j + 1], TokenTree::Group(g)
                                        if g.delimiter() == proc_macro2::Delimiter::Bracket
                                            && matches!(g.stream().into_iter().next(), Some(TokenTree::Ident(d)) if d == "doc"));
                                    if is_doc {
                                        out.drain(j..j + 2);
                                    } else {
                                        j += 2;
                                    }
                                }
                                let d: &str = d;
                                let doc: Vec<TokenTree> = quote!(#[doc = #d]).into_iter().collect();
                                out.splice(at..at, doc);
                            }
                        }
                    }
                }
            }
            match &toks[i] {
                // into modules (an included file's items), not into the bodies of items
                TokenTree::Group(g)
                    if g.delimiter() == proc_macro2::Delimiter::Brace
                        && i >= 2
                        && word(toks.get(i - 2), "mod") =>
                {
                    let mut ng = Group::new(g.delimiter(), go(g.stream(), by_rust, done));
                    ng.set_span(g.span());
                    out.push(TokenTree::Group(ng));
                }
                t => out.push(t.clone()),
            }
            i += 1;
        }
        out.into_iter().collect()
    }
    go(ts, &by_rust, &mut BTreeSet::new())
}

/// The library's names, each with the text of its statements.
pub fn library_names() -> Vec<(String, String)> {
    use graph_syntax::book as ast;
    let src = graph_compiler::book::library::LIBRARY_SOURCE;
    let lines: Vec<&str> = src.lines().collect();
    let mut out: Vec<(String, String)> = Vec::new();
    let Ok(p) = graph_compiler::book::library::library_program() else {
        return out;
    };
    for it in &p.items {
        if let ast::Item::Statement(st) = it {
            let Some(n) = st.left.as_name() else { continue };
            let (a, b) = (st.span.start().line, st.span.end().line);
            let text = lines
                .get(a.saturating_sub(1)..b.min(lines.len()))
                .map(|l| l.join("\n"))
                .unwrap_or_default();
            match out.iter_mut().find(|x| x.0 == n.name) {
                Some(x) => {
                    x.1.push('\n');
                    x.1.push_str(&text);
                }
                None => out.push((n.name.to_string(), text)),
            }
        }
    }
    out
}

/// `graph::library`: one item per library name, documented with its statements.
pub fn library_anchors() -> TokenStream {
    let mut out = Vec::new();
    let docs = graph_compiler::book::library::library_program()
        .map(|p| program_docs(&p))
        .unwrap_or_default();
    for (n, text) in library_names() {
        let Some(i) = nav::ident(&n, Span::call_site()) else {
            continue;
        };
        // its doc comment, then its statements
        let doc = match docs.get(&n) {
            Some(d) => format!("{d}\n\n```text\n{text}\n```"),
            None => format!("```text\n{text}\n```"),
        };
        out.push(quote! {
            #[doc = #doc]
            #[allow(non_camel_case_types)]
            pub struct #i;
        });
    }
    quote!(#(#out)*)
}

/// The largest float at or below the exact number `c`, and whether it is `c` itself.
fn float_floor(c: &graph_compiler::value::Rat, single: bool) -> (f64, bool) {
    use graph_compiler::value::{f64_to_rat, rat_to_f64};
    let exact = |f: f64| -> Option<graph_compiler::value::Rat> {
        if single {
            f64_to_rat(f as f32 as f64)
        } else {
            f64_to_rat(f)
        }
    };
    // the next float of the kind compared (a `Float32` is widened exactly)
    let up = |f: f64| -> f64 {
        if single {
            (f as f32).next_up() as f64
        } else {
            f.next_up()
        }
    };
    let down = |f: f64| -> f64 {
        if single {
            (f as f32).next_down() as f64
        } else {
            f.next_down()
        }
    };
    let mut f = if single {
        graph_compiler::value::rat_to_f32(c) as f64
    } else {
        rat_to_f64(c)
    };
    if f.is_infinite() {
        let max = if single { f32::MAX as f64 } else { f64::MAX };
        return if f > 0.0 {
            (max, false)
        } else {
            (f64::NEG_INFINITY, false)
        };
    }
    // step down while above `c`, then up while the next float is still at or below it
    while exact(f).is_some_and(|e| e > *c) {
        f = down(f);
    }
    loop {
        let n = up(f);
        if n.is_finite() && exact(n).is_some_and(|e| e <= *c) {
            f = n;
        } else {
            break;
        }
    }
    let is = exact(f).is_some_and(|e| e == *c);
    (f, is)
}

/// `x op c` (or `c op x` with `const_left`) for a float `x` and an exact `c`, exactly.
pub(crate) fn exact_float_compare(
    op: Op,
    x: TokenStream,
    c: &graph_compiler::value::Rat,
    const_left: bool,
    single: bool,
) -> TokenStream {
    let (lo, is) = float_floor(c, single);
    let lit = if lo == f64::NEG_INFINITY {
        if single {
            quote!(f32::NEG_INFINITY)
        } else {
            quote!(f64::NEG_INFINITY)
        }
    } else if single {
        let f = lo as f32;
        quote!(#f)
    } else {
        quote!(#lo)
    };
    match (op, const_left) {
        // x <= c  <=>  x <= lo
        (Op::Le, false) => quote!((#x <= #lit)),
        // x < c   <=>  x < lo when lo is c, else x <= lo
        (Op::Lt, false) => {
            if is {
                quote!((#x < #lit))
            } else {
                quote!((#x <= #lit))
            }
        }
        // c <= x  <=>  x >= lo when lo is c, else x > lo
        (Op::Le, true) => {
            if is {
                quote!((#x >= #lit))
            } else {
                quote!((#x > #lit))
            }
        }
        // c < x   <=>  x > lo
        (Op::Lt, true) => quote!((#x > #lit)),
        // x == c: only when c is a float
        (_, _) => {
            if is {
                quote!((#x == #lit))
            } else {
                quote!({ let _ = #x; false })
            }
        }
    }
}

/// A struct written out whose every field is a known text (`Attr { name: Cow::Borrowed("class"),
/// value: Cow::Borrowed("user") }`): the `const fn` that makes one from its texts (its name
/// and its item), and this one made with it (`known_attr("class", "user")`).
fn known_texts_struct(part: &TokenStream) -> Option<((proc_macro2::Ident, TokenStream), TokenStream)> {
    let syn::Expr::Struct(lit) = syn::parse2::<syn::Expr>(part.clone()).ok()? else {
        return None;
    };
    if lit.rest.is_some() || lit.fields.is_empty() {
        return None;
    }
    let (mut names, mut texts, mut borrowed) = (Vec::new(), Vec::new(), None);
    for f in &lit.fields {
        let syn::Member::Named(name) = &f.member else { return None };
        let syn::Expr::Call(call) = &f.expr else { return None };
        let syn::Expr::Path(func) = &*call.func else { return None };
        if func.path.segments.last()?.ident != "Borrowed" || call.args.len() != 1 {
            return None;
        }
        let syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(text), .. }) = &call.args[0] else {
            return None;
        };
        names.push(name.clone());
        texts.push(text.clone());
        borrowed.get_or_insert_with(|| func.clone());
    }
    let (ty, borrowed) = (&lit.path, borrowed?);
    let maker = format_ident!("known_{}", ty.segments.last()?.ident.to_string().to_lowercase());
    let item = quote! {
        const fn #maker(#(#names: &'static str),*) -> #ty {
            #ty { #(#names: #borrowed(#names)),* }
        }
    };
    Some(((maker.clone(), item), quote!(#maker(#(#texts),*))))
}

// ---------------------------------------------------------------- positions and `or`

impl Gen<'_> {
    /// `xs[i]` where `i` may be past either end (book, Data structures: "Lists"): an
    /// `Option` of the member, written as a Rust programmer writes it for what is known of
    /// `i`: `first()`, `last()`, `get(k)`, `iter().rev().nth(k - 1)`, `get(i as usize)` for a
    /// position at least 0, and `graph_std::at` for one that may count from either end.
    pub(crate) fn list_at_or_none(&mut self, xs: TermId, i: TermId, r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let xr = self.repr(xs)?;
        let el = match self.list_elem_repr(&xr) {
            Some(el) if self.default_list_repr(&xr) => el,
            Some(_) => {
                return Err(Error::new(
                    "E-UNSUPPORTED",
                    self.span,
                    "not built yet: a position that may be past the end, in a list kept by a store of your own",
                ))
            }
            None => match &xr {
                Repr::Vector(e) => (**e).clone(),
                Repr::Array(e, _) => (**e).clone(),
                other => return Err(Error::new("E-UNSUPPORTED", self.span, format!("not built yet: a position of {other:?}"))),
            },
        };
        let Some(InfoKind::Option(inner)) = self.info_of_repr(r) else {
            return Err(Error::new("E-UNSUPPORTED", self.span, "not built yet: a member or `None` kept other than as an `Option`"));
        };
        let ir = diag(self.cx.repr_of(&inner, self.span))?;
        let xe = self.expr_ref(xs, cx)?;
        let s = if self.list_store(xs) { quote!((#xe).as_slice()) } else { quote!((#xe)) };
        let known = match &self.cx.terms[i as usize] {
            Term::Const(Value::Num(k)) if graph_compiler::value::is_whole(k) => {
                num_traits::ToPrimitive::to_i64(k.numer())
            }
            _ => None,
        };
        let found = match known {
            Some(0) => quote!(#s.first()),
            Some(-1) => quote!(#s.last()),
            Some(k) if k > 0 => {
                let k = k as usize;
                quote!(#s.get(#k))
            }
            Some(k) => {
                let back = (-(k + 1)) as usize;
                quote!(#s.iter().rev().nth(#back))
            }
            None => {
                let ie = self.expr(i, cx, false)?;
                let from0 = matches!(&*self.cx.term_desc[i as usize], Desc::Range { lo: Some(lo), .. } if !num_traits::Signed::is_negative(lo));
                if from0 {
                    quote!(#s.get(#ie as usize))
                } else {
                    quote!(::graph_std::at(#s, (#ie) as i64))
                }
            }
        };
        let plain = self.coerce(quote!(__x), &el, &ir)?;
        if plain.to_string() == quote!(__x).to_string() {
            return Ok(if matches!(el, Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Bool) {
                quote!(#found.copied())
            } else {
                quote!(#found.cloned())
            });
        }
        let some = self.coerce(quote!(__x.clone()), &el, &ir)?;
        Ok(quote!(#found.map(|__x| #some)))
    }

    /// The value an `or` reads when `c` asks whether it is `None` and `v` is that value where
    /// it is not: `match left { None => right, v => v }`, kept as an `Option`.
    pub(crate) fn otherwise_of(&mut self, c: TermId, v: TermId) -> Option<TermId> {
        let is_none = |cx: &Cx, t: TermId| {
            matches!(&cx.terms[t as usize], Term::Const(Value::Tag(d, None)) if d.name == "None")
        };
        let x = match self.cx.terms[c as usize].clone() {
            Term::TagIs(x, TagKey::User(k)) if self.cx.tags[k].name == "None" => x,
            Term::Prim(Op::Eq, a) if a.len() == 2 && is_none(&self.cx, a[1]) => a[0],
            Term::Prim(Op::Eq, a) if a.len() == 2 && is_none(&self.cx, a[0]) => a[1],
            _ => return None,
        };
        let xr = self.repr(x).ok()?;
        if !matches!(self.info_of_repr(&xr), Some(InfoKind::Option(_))) {
            return None;
        }
        let mut w = v;
        while let Term::Cast(y) = self.cx.terms[w as usize] {
            if y == x {
                return Some(x);
            }
            w = y;
        }
        (w == x).then_some(x)
    }

    /// `x or d` with `x` an `Option`: `x.unwrap_or(d)`, or `unwrap_or_else` when `d` is
    /// worked out (it is worked out only where it is read).
    pub(crate) fn unwrap_or(&mut self, x: TermId, d: TermId, r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let xr = self.repr(x)?;
        let Some(InfoKind::Option(inner)) = self.info_of_repr(&xr) else {
            return Err(Error::new("E-UNSUPPORTED", self.span, "`or` of a value not kept as an `Option`"));
        };
        let ir = diag(self.cx.repr_of(&inner, self.span))?;
        // an `Option` of a value that is `Copy` is read where it is
        let mut xe = self.expr(x, cx, false)?;
        if self.is_copy(&ir) {
            let text = xe.to_string();
            if let Some(t) = text.strip_suffix(". clone ()") {
                if let Ok(t) = t.parse() {
                    xe = t;
                }
            }
        }
        let de = self.expr_as(d, r, cx)?;
        let some = self.coerce(quote!(__x), &ir, r)?;
        let cheap = matches!(self.cx.terms[d as usize], Term::Const(_));
        if some.to_string() == quote!(__x).to_string() {
            return Ok(if cheap {
                quote!(#xe.unwrap_or(#de))
            } else {
                quote!(#xe.unwrap_or_else(|| #de))
            });
        }
        Ok(quote!(match #xe { ::core::option::Option::Some(__x) => #some, ::core::option::Option::None => #de }))
    }
}

/// `(&x)` where `x` is a path of fields and calls (`self.trend()`): `x`, whose field is read as
/// well where it is (`None` for anything else).
fn unlent(e: &TokenStream) -> Option<TokenStream> {
    use proc_macro2::{Delimiter, TokenTree};
    let ts: Vec<TokenTree> = e.clone().into_iter().collect();
    let [TokenTree::Group(g)] = ts.as_slice() else { return None };
    if g.delimiter() != Delimiter::Parenthesis {
        return None;
    }
    let inner: Vec<TokenTree> = g.stream().into_iter().collect();
    let (TokenTree::Punct(amp), rest) = inner.split_first()? else { return None };
    if amp.as_char() != '&' || rest.is_empty() {
        return None;
    }
    let chain = rest.iter().all(|t| match t {
        TokenTree::Ident(i) => i != "mut",
        TokenTree::Punct(p) => matches!(p.as_char(), '.' | ':'),
        TokenTree::Group(g) => g.delimiter() != Delimiter::Brace,
        TokenTree::Literal(_) => false,
    });
    chain.then(|| rest.iter().cloned().collect())
}
