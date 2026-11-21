//! Code for a program in the book's notation (book sections 10 and 12): the stores of its
//! sets, known values built in `const` code, and reading values kept by a store.
//!
//! What a store is and what generated code does with it is `crates/graph-std/DESIGN.md`:
//! for each struct set an `XLook<'a>` and `XParts` made from the definition, the default
//! `struct X` of its stored fields (unless `extern X = path;` names another store), `impl
//! Store`, and `impl FromKnown`; for a choice the same as enums. Generated code reads a value
//! of a store only through `Store::look`.

use super::*;
use graph_compiler::book::lower::{BookItems, StoreKind};

/// What the generator needs to know about one store while writing expressions.
#[derive(Clone)]
pub struct StoreInfo {
    /// The Rust name of the store's `Look` and `Parts` (`{name}Look`).
    pub name: String,
    pub kind: InfoKind,
}

#[derive(Clone)]
pub enum InfoKind {
    /// Field names, and for each the `extern_tys` index of its store, if it has one.
    Struct(Vec<(String, Option<usize>)>),
    /// Variant names, and each alternative's `extern_tys` index.
    Enum(Vec<(Ident, usize)>),
    /// A list store, with the set of its members (numbers, Bools or texts).
    List(Rc<Desc>),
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
        };
        out.insert(
            s.ty,
            StoreInfo {
                name: s.name.clone(),
                kind,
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
                let (look, v) = (format_ident!("{}Look", name), vars[j].clone());
                let xe = self.expr(x, cx, false)?;
                return Ok(
                    quote!((match #gs::Store::look(&#xe) { #look::#v(__l) => __l, _ => unreachable!("proven to be this alternative") })),
                );
            }
        }
        let e = self.expr(t, cx, false)?;
        Ok(quote!(#gs::Store::look(&#e)))
    }

    /// `x.k` of a value kept by a struct's store.
    pub(crate) fn store_field(
        &mut self,
        x: TermId,
        k: &Value,
        r: &Repr,
        cx: &Ctx,
    ) -> G<TokenStream> {
        let fields = self.struct_store(x).unwrap();
        let Value::Kw(key) = k else {
            return bug("a field that is not a name");
        };
        let Some((_, fstore)) = fields.iter().find(|f| f.0 == **key) else {
            return bug("a field the store does not keep");
        };
        let look = self.look_of(x, cx)?;
        let f = Ident::new(key, Span::call_site());
        let gs = gs();
        match fstore {
            Some(id) => {
                let ty = self.cx.extern_tys[*id].tokens.clone();
                Ok(quote!(<#ty as #gs::Store>::from_look(#look.#f)))
            }
            None => {
                // a number or Bool: its look is the value; the evaluator's set may be narrower
                let ty = self.ty(r);
                Ok(quote!((#look.#f as #ty)))
            }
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
    pub(crate) fn list_coerce(
        &mut self,
        e: TokenStream,
        from: &Repr,
        to: &Repr,
    ) -> Option<G<TokenStream>> {
        let gs = gs();
        let rt = rt();
        if let (Some(el), Repr::Vector(want)) = (self.list_elem_repr(from), to) {
            let tt = self.ty(to);
            let inner = match self.coerce(quote!(__x), &el, want) {
                Ok(i) => i,
                Err(d) => return Some(Err(d)),
            };
            let _ = rt;
            return Some(Ok(
                quote!({ let __l = #e; #gs::ListView::iter(#gs::ListStore::view(&__l)).map(|__x| #inner).collect::<::std::vec::Vec<_>>().into_iter().collect::<#tt>() }),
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

    /// `xs.len` and `xs[i]` of a list kept by a store: its view's quick answers.
    pub(crate) fn list_len(&mut self, x: TermId, r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let (gs, xe, ty) = (gs(), self.expr(x, cx, false)?, self.ty(r));
        Ok(quote!((#gs::ListView::len(#gs::ListStore::view(&#xe)) as #ty)))
    }
    pub(crate) fn list_at(&mut self, x: TermId, k: &Value, r: &Repr, cx: &Ctx) -> G<TokenStream> {
        let Some(i) = k
            .as_num()
            .and_then(|n| num_traits::ToPrimitive::to_usize(&n.to_integer()))
        else {
            return bug("a position that is not a whole number");
        };
        let (gs, xe, ty) = (gs(), self.expr(x, cx, false)?, self.ty(r));
        Ok(
            quote!((#gs::ListView::get(#gs::ListStore::view(&#xe), #i).expect("proven to be there") as #ty)),
        )
    }

    /// The condition of a `Select` that asks which alternative a value is.
    pub(crate) fn alt_test(&self, c: TermId) -> Option<(TermId, usize)> {
        match &self.cx.terms[c as usize] {
            Term::TagIs(x, TagKey::Alt(i)) if self.enum_store(*x).is_some() => Some((*x, *i)),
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
        let look = format_ident!("{}Look", name);
        let xe = self.expr(x, cx, false)?;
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
                    let cast = self.cx.intern.get(&(Term::Cast(x), ad)).copied();
                    if let Some(ct) = cast {
                        self.alt_bind.push((ct, bind.clone()));
                    }
                    let e = self.expr_as(body, r, cx);
                    if cast.is_some() {
                        self.alt_bind.pop();
                    }
                    let e = e?;
                    let v = vars[j].clone();
                    out.push(quote!(#look::#v(#bind) => { let _ = &#bind; #e }));
                }
                None => {
                    let e = self.expr_as(body, r, cx)?;
                    out.push(quote!(_ => { #e }));
                }
            }
        }
        let gs = gs();
        Ok(quote!((match #gs::Store::look(&#xe) { #(#out)* })))
    }

    /// The Rust type of a stored field.
    fn field_ty(&mut self, d: &Rc<Desc>, span: Span) -> G<TokenStream> {
        let r = diag(self.cx.repr_of(d, span))?;
        match r {
            Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Extern(_) => Ok(self.ty(&r)),
            other => Err(Diag { code: "E-UNSUPPORTED", msg: format!("not built yet: a stored field kept as {other:?} (only numbers, Bools and values of a store are kept by stores so far)"), span }),
        }
    }

    /// The stores' Rust items and the known values of a store.
    pub(crate) fn store_items(&mut self, b: &BookItems) -> G<TokenStream> {
        let gs = gs();
        let mut out = Vec::new();
        for s in &b.stores {
            let name = Ident::new(&s.name, s.span);
            let look = format_ident!("{}Look", s.name, span = s.span);
            let parts = format_ident!("{}Parts", s.name, span = s.span);
            let store_ty: TokenStream = s.ext.clone().unwrap_or_else(|| quote!(#name));
            if matches!(s.kind, StoreKind::List { .. }) {
                // the library's store, or one named with `extern`: a `ListStore` already.
                // `List`'s own store also keeps lists of texts (`String`, not a `Store`), which
                // generated code only reads as a whole.
                if s.name == "List" {
                    continue;
                }
                let ty = s.ext.clone().unwrap();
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
                    for f in fields {
                        names.push(Ident::new(&f.name, f.span));
                        tys.push(self.field_ty(&f.desc, f.span)?);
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
                    out.push(quote! {
                        /// A look at a value of this set, whichever store keeps it (graph-std `Store`).
                        #[derive(Clone, Copy, Debug, PartialEq)]
                        #[allow(non_snake_case)]
                        pub struct #look<'a> { #(pub #names: <#tys as #gs::Store>::Look<'a>,)* #life }
                        /// What it takes to make a value of this set.
                        #[derive(Clone, Copy, Debug, PartialEq)]
                        #[allow(non_snake_case)]
                        pub struct #parts { #(pub #names: #tys,)* }
                    });
                    if s.ext.is_none() {
                        out.push(quote! {
                            /// The default store: its given fields that are not known to one value.
                            #[derive(Clone, Copy, Debug, PartialEq)]
                            #[allow(non_snake_case)]
                            pub struct #name { #(pub #names: #tys,)* }
                            impl #gs::Store for #name {
                                type Look<'a> = #look<'a>;
                                type Parts = #parts;
                                fn look(&self) -> #look<'_> { #look { #(#names: #gs::Store::look(&self.#names),)* #life_init } }
                                fn make(p: #parts) -> Self { #name { #(#names: p.#names,)* } }
                                fn from_look(l: #look<'_>) -> Self { #name { #(#names: <#tys as #gs::Store>::from_look(l.#names),)* } }
                            }
                            impl<K: #gs::Known<Data = #parts>> #gs::FromKnown<K> for #name {
                                const VALUE: Self = #name { #(#names: K::DATA.#names,)* };
                            }
                        });
                    }
                }
                StoreKind::List { .. } => unreachable!(),
                StoreKind::Enum { alts } => {
                    let vars: Vec<Ident> =
                        alts.iter().map(|(n, sp, _)| Ident::new(n, *sp)).collect();
                    let tys: Vec<TokenStream> = alts
                        .iter()
                        .map(|(_, _, i)| {
                            b.stores[*i].ext.clone().unwrap_or_else(|| {
                                Ident::new(&b.stores[*i].name, b.stores[*i].span)
                                    .into_token_stream()
                            })
                        })
                        .collect();
                    out.push(quote! {
                        /// A look at a value of this choice: which alternative, and a look at it.
                        #[derive(Clone, Copy, Debug, PartialEq)]
                        pub enum #look<'a> { #(#vars(<#tys as #gs::Store>::Look<'a>),)* }
                        /// What it takes to make a value of this choice.
                        #[derive(Clone, Copy, Debug, PartialEq)]
                        pub enum #parts { #(#vars(#tys),)* }
                    });
                    if s.ext.is_none() {
                        out.push(quote! {
                            /// The default store of a choice: an `enum` of its alternatives' stores.
                            #[derive(Clone, Copy, Debug, PartialEq)]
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
        for k in &b.knowns {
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
            let store_ty: TokenStream = s
                .ext
                .clone()
                .unwrap_or_else(|| Ident::new(&s.name, s.span).into_token_stream());
            let mut inits = Vec::new();
            for (f, v) in fields.iter().zip(&k.fields) {
                let r = diag(self.cx.repr_of(&f.desc, f.span))?;
                let e = self.const_expr(v, &r)?;
                let n = Ident::new(&f.name, f.span);
                inits.push(quote!(#n: #e));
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
        Ok(quote!(#(#out)*))
    }
}

/// The macro `graph_book!`: the book's notation in, Rust items or a `compile_error!` out.
pub fn book_expand(ts: TokenStream, manifest_dir: Option<std::path::PathBuf>) -> TokenStream {
    let r = graph_compiler::book::lower::compile_tokens(ts, manifest_dir)
        .and_then(|mut c| generate(&mut c));
    match r {
        Ok(t) => t,
        Err(d) => {
            let msg = format!("{}: {}", d.code, d.msg);
            quote::quote_spanned!(d.span => ::core::compile_error!(#msg);)
        }
    }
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
        library: library_names().into_iter().map(|x| x.0).collect(),
    };
    let mut top = Vec::new();
    for it in &b.program.items {
        match it {
            ast::Item::Statement(st) => {
                if let ast::Left::Pattern(p) = &st.left {
                    for nm in p.names() {
                        if !top.iter().any(|x: &String| *x == nm.name) {
                            top.push(nm.name.clone());
                            n.decl(&nm.name, nm.span);
                        }
                    }
                }
            }
            ast::Item::Tag(t) => n.decl(&t.name.name, t.name.span),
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
                n.rust_fns.insert(e.name.name.clone(), p.clone());
                let q = nav::respan_last(&p, e.name.span);
                n.out.push(quote!(let _ = &#q;));
                for x in e.inputs.iter().chain(std::iter::once(&e.output)) {
                    n.expr(x);
                }
            }
            ast::Item::ExternType(e) if !top.contains(&e.name.name) => {
                let p = e
                    .path
                    .as_ref()
                    .map(|p| p.tokens.clone())
                    .unwrap_or_else(|| Ident::new(&e.name.name, e.name.span).into_token_stream());
                n.rust_tys.insert(e.name.name.clone(), p);
            }
            _ => {}
        }
    }
    for (name, path) in &b.externs {
        if let Some(p) = path {
            let q = nav::respan_last(&p.tokens, p.span);
            n.out
                .push(quote!(let _: ::core::option::Option<#q> = ::core::option::Option::None;));
        }
        n.usage(&name.name, name.span);
    }
    for it in &b.program.items {
        if let ast::Item::Statement(st) = it {
            n.statement(st, false);
        }
    }
    let out = n.out;
    // in a module of its own, so that the program's names as locals do not meet the Rust
    // items of the same names
    quote! {
        #[allow(warnings, clippy::all)]
        mod __graph_navigation {
            fn __graph_navigation() {
                #(#out)*
            }
        }
    }
}

struct BookNav {
    scopes: Vec<Vec<String>>,
    out: Vec<TokenStream>,
    /// Names of Rust functions and of Rust types with no definition (`extern`), with paths.
    rust_fns: std::collections::HashMap<String, TokenStream>,
    rust_tys: std::collections::HashMap<String, TokenStream>,
    /// The library's names: a use lands on `graph_std::library`.
    library: Vec<String>,
}

impl BookNav {
    fn known(&self, n: &str) -> bool {
        self.scopes.iter().any(|s| s.iter().any(|x| x == n))
    }
    fn decl(&mut self, n: &str, span: Span) {
        self.scopes.last_mut().unwrap().push(n.to_string());
        if let Some(i) = nav::ident(n, span) {
            self.out.push(quote!(let #i = ();));
        }
    }
    fn usage(&mut self, n: &str, span: Span) {
        if self.known(n) {
            if let Some(i) = nav::ident(n, span) {
                self.out.push(quote!(let _ = &#i;));
            }
        } else if let Some(p) = self.rust_fns.get(n) {
            let p = nav::respan_last(p, span);
            self.out.push(quote!(let _ = &#p;));
        } else if let Some(p) = self.rust_tys.get(n) {
            let p = nav::respan_last(p, span);
            self.out
                .push(quote!(let _: ::core::option::Option<#p> = ::core::option::Option::None;));
        } else if self.library.iter().any(|x| x == n) {
            let i = Ident::new(n, span);
            self.out.push(quote!(let _: ::core::option::Option<::graph_std::library::#i> = ::core::option::Option::None;));
        } else if let Some(p) = nav::prelude_type(n) {
            let p = nav::respan_last(&p, span);
            self.out
                .push(quote!(let _: ::core::option::Option<#p> = ::core::option::Option::None;));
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
                    }
                }
            }),
            K::ListFor(f) | K::StructFor(f) => self.block(|n| {
                use graph_syntax::book as ast;
                for c in &f.clauses {
                    match c {
                        ast::Clause::Walk { pattern, list, .. } => {
                            n.expr(list);
                            n.arm_pattern(pattern, true);
                        }
                        ast::Clause::Condition(st) => n.statement(st, true),
                    }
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

/// The library's names, each with the text of its statements.
pub fn library_names() -> Vec<(String, String)> {
    use graph_syntax::book as ast;
    let src = graph_compiler::book::library::LIBRARY_SOURCE;
    let lines: Vec<&str> = src.lines().collect();
    let mut out: Vec<(String, String)> = Vec::new();
    let Ok(p) = ast::parse_program_str(src) else {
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
                None => out.push((n.name.clone(), text)),
            }
        }
    }
    out
}

/// `graph_std::library`: one item per library name, documented with its statements.
pub fn library_anchors() -> TokenStream {
    let mut out = Vec::new();
    for (n, text) in library_names() {
        let Some(i) = nav::ident(&n, Span::call_site()) else {
            continue;
        };
        let doc = format!("```text\n{text}\n```");
        out.push(quote! {
            #[doc = #doc]
            #[allow(non_camel_case_types)]
            pub struct #i;
        });
    }
    quote!(#(#out)*)
}
