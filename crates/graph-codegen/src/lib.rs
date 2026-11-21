//! Graph description to Rust tokens (spec sections 15 and 16): the generated types, the
//! graph struct with its slots, setters, `settle` and getters, and the template functions.

use graph_compiler::graph::{guard_is_true, is_trivial, plan, Guard, IntTy, Plan, Repr};
use graph_compiler::*;
use num_traits::Signed;
use proc_macro2::{Ident, Literal, Span, TokenStream};
use quote::{format_ident, quote, ToTokens};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

mod book;
mod nav;

pub use book::{book_expand, library_anchors};

type G<T> = Result<T, Diag>;

fn diag<T>(r: R<T>) -> G<T> {
    r.map_err(|s| match s {
        Stop::Diag(d) => d,
    })
}

fn bug<T>(msg: impl Into<String>) -> G<T> {
    Err(Diag {
        code: "E-UNSUPPORTED",
        msg: format!("not supported by this implementation: {}", msg.into()),
        span: Span::call_site(),
    })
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
}

struct Gen<'c> {
    cx: &'c mut Cx,
    helpers: Vec<TokenStream>,
    same_fns: BTreeMap<Repr, Ident>,
    id_fns: BTreeMap<Repr, Ident>,
    tpl_done: BTreeSet<usize>,
    /// Conditions already computed in the function being generated, and the statements
    /// that compute the ones met since the last statement was emitted.
    clauses: BTreeMap<Vec<(TermId, bool)>, Ident>,
    guards_seen: BTreeMap<Vec<Vec<(TermId, bool)>>, Ident>,
    clause_lets: Vec<TokenStream>,
    /// Source ports of the export being generated: key and value representations.
    src_reprs: BTreeMap<usize, (Repr, Repr)>,
    /// Names of the Rust types generated for tags.
    emitted: BTreeSet<String>,
    span: Span,
    /// Where the source declares the things that get Rust names.
    src: nav::SourceSpans,
    uid: String,
    /// The stores of a program in the book's notation, by their `Cx::extern_tys` index.
    stores: BTreeMap<usize, book::StoreInfo>,
    /// Inside the arm of a match on which alternative a value is: the term of the value
    /// seen as that alternative, and the name its look is bound to.
    alt_bind: Vec<(TermId, Ident)>,
}

fn reprs_vec(el: &Repr) -> Repr {
    Repr::Vector(Box::new(el.clone()))
}

fn int_lit(v: &Rat, ty: IntTy) -> TokenStream {
    let n = v.to_integer();
    let t: TokenStream = ty.name().parse().unwrap();
    if n.is_negative() {
        // written as an offset from zero so that the type's minimum is expressible
        let m: TokenStream = format!("{}{}", -(&n + 1), ty.name()).parse().unwrap();
        quote!((-#m - 1 as #t))
    } else {
        let m: TokenStream = format!("{}{}", n, ty.name()).parse().unwrap();
        quote!(#m)
    }
}

impl<'c> Gen<'c> {
    fn repr(&mut self, t: TermId) -> G<Repr> {
        let d = self.cx.term_desc[t as usize].clone();
        let r = diag(self.cx.repr_of(&d, self.span));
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
        Ident::new(&self.cx.tags[k].name, self.cx.tags[k].span)
    }

    /// The Rust type of a tag or named set: the one bound to it with `#[rust(path)]`,
    /// or else the generated one, named at its declaration.
    fn type_path(&self, name: &str, span: Span) -> TokenStream {
        match self.cx.rust_types.get(name) {
            Some(p) => p.clone(),
            None => Ident::new(name, span).into_token_stream(),
        }
    }

    fn record_path(&self, i: usize) -> TokenStream {
        let name = &self.cx.records[i].name;
        self.type_path(name, self.src.binder(name))
    }

    /// The fields of a declared type's struct, in the order of their names.
    fn record_fields(&mut self, i: usize) -> G<Vec<(Ident, Repr)>> {
        let fields = self.cx.records[i].fields.clone();
        let mut out = Vec::new();
        for (n, d) in fields {
            out.push((
                Ident::new(&n, Span::call_site()),
                diag(self.cx.repr_of(&d, self.span))?,
            ));
        }
        Ok(out)
    }

    fn tag_path(&self, k: usize) -> TokenStream {
        self.type_path(&self.cx.tags[k].name, self.cx.tags[k].span)
    }

    fn ty(&self, r: &Repr) -> TokenStream {
        let rt = rt();
        match r {
            Repr::Int(t) => t.name().parse().unwrap(),
            Repr::F64 => quote!(f64),
            Repr::F32 => quote!(f32),
            Repr::Bool => quote!(bool),
            Repr::Str => quote!(::std::string::String),
            Repr::Site => quote!(#rt::Site),
            Repr::Unit(k) => {
                if self.cx.tags[*k].user {
                    let i = self.tag_path(*k);
                    quote!(#i)
                } else {
                    quote!(())
                }
            }
            Repr::Tag(k) => {
                let i = self.tag_path(*k);
                quote!(#i)
            }
            Repr::Mismatch => quote!(#rt::Mismatch),
            Repr::Missing(k) => {
                let k = self.ty(k);
                quote!(#rt::Missing<#k>)
            }
            Repr::Record(i) => self.record_path(*i),
            Repr::Tuple(rs) => {
                let ts: Vec<_> = rs.iter().map(|x| self.ty(x)).collect();
                quote!((#(#ts,)*))
            }
            Repr::Vector(e) => {
                let e = self.ty(e);
                quote!(#rt::Vector<#e>)
            }
            Repr::Map(k, v) => {
                let (k, v) = (self.ty(k), self.ty(v));
                quote!(#rt::Map<#k, #v>)
            }
            Repr::Option(e) => {
                let e = self.ty(e);
                quote!(::core::option::Option<#e>)
            }
            Repr::Result(a, b) => {
                let (a, b) = (self.ty(a), self.ty(b));
                quote!(::core::result::Result<#a, #b>)
            }
            Repr::Sourced(e) => {
                let e = self.ty(e);
                quote!(#rt::Sourced<#e>)
            }
            Repr::Enum(i) => {
                let n = self.type_path(&self.cx.named_unions[*i].0, Span::call_site());
                quote!(#n)
            }
            Repr::Alts(i) => {
                let n = self.type_path(&self.cx.alt_enums[*i].name, self.cx.alt_enums[*i].span);
                quote!(#n)
            }
            Repr::Extern(i) => self.cx.extern_tys[*i].tokens.clone(),
            Repr::Never => quote!(::core::convert::Infallible),
        }
    }

    fn is_copy(r: &Repr) -> bool {
        matches!(r, Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Bool)
    }

    /// Whether Eq, Hash and Ord can be derived for a type built from this representation.
    fn plain(&mut self, r: &Repr) -> bool {
        match r {
            Repr::Int(_)
            | Repr::Bool
            | Repr::Str
            | Repr::Site
            | Repr::Unit(_)
            | Repr::Mismatch
            | Repr::Alts(_) => true,
            Repr::Missing(k) => self.plain(k),
            Repr::Tuple(rs) => rs.iter().all(|x| self.plain(x)),
            Repr::Record(i) => {
                let fields = self.cx.records[*i].fields.clone();
                fields.iter().all(|f| {
                    self.cx
                        .repr_of(&f.1, self.span)
                        .is_ok_and(|r| self.plain(&r))
                })
            }
            Repr::Option(e) => self.plain(e),
            Repr::Result(a, b) => self.plain(a) && self.plain(b),
            Repr::Tag(k) => match self.cx.tag_fields(*k, self.span) {
                Ok(fs) => fs.iter().all(|f| self.plain(&f.1)),
                Err(_) => false,
            },
            Repr::Enum(i) => {
                let d = self.cx.named_unions[*i].1.clone();
                match &*d {
                    Desc::Union(ms) => {
                        ms.clone()
                            .iter()
                            .all(|m| match self.cx.repr_of(m, self.span) {
                                Ok(r) => self.plain(&r),
                                Err(_) => false,
                            })
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn enum_variants(&mut self, i: usize) -> G<Vec<(Ident, Repr)>> {
        let d = self.cx.named_unions[i].1.clone();
        let Desc::Union(ms) = &*d else {
            return bug("enum of a non-union");
        };
        let mut out = Vec::new();
        for m in ms {
            let Desc::Tag(k, _) = &**m else {
                return bug("enum member is not a tag");
            };
            out.push((
                Ident::new(&k.name, k.span),
                diag(self.cx.repr_of(m, self.span))?,
            ));
        }
        Ok(out)
    }

    // ------------------------------------------------------------ sameness and identity

    fn same_fn(&mut self, r: &Repr) -> G<Ident> {
        if let Some(i) = self.same_fns.get(r) {
            return Ok(i.clone());
        }
        let name = format_ident!("__same_{}_{}", self.uid, self.same_fns.len());
        self.same_fns.insert(r.clone(), name.clone());
        let t = self.ty(r);
        let body = match r {
            Repr::F64 | Repr::F32 => quote!(a.to_bits() == b.to_bits()),
            Repr::Missing(k) => {
                let f = self.same_fn(k)?;
                quote!(#f(&a.key, &b.key))
            }
            Repr::Tuple(rs) => {
                let mut parts = vec![quote!(true)];
                for (i, x) in rs.iter().enumerate() {
                    let (f, idx) = (self.same_fn(x)?, Literal::usize_unsuffixed(i));
                    parts.push(quote!(#f(&a.#idx, &b.#idx)));
                }
                quote!(#(#parts)&&*)
            }
            Repr::Record(i) => {
                let mut parts = vec![quote!(true)];
                for (n, x) in self.record_fields(*i)? {
                    let f = self.same_fn(&x)?;
                    parts.push(quote!(#f(&a.#n, &b.#n)));
                }
                quote!(#(#parts)&&*)
            }
            Repr::Vector(_) | Repr::Map(..) => {
                let f = self.id_fn(r)?;
                quote!(#f(a) == #f(b))
            }
            Repr::Option(e) => {
                let f = self.same_fn(e)?;
                quote!(match (a, b) { (Some(x), Some(y)) => #f(x, y), (None, None) => true, _ => false })
            }
            Repr::Result(x, y) => {
                let (f, g) = (self.same_fn(x)?, self.same_fn(y)?);
                quote!(match (a, b) { (Ok(x), Ok(y)) => #f(x, y), (Err(x), Err(y)) => #g(x, y), _ => false })
            }
            Repr::Sourced(e) => {
                let (f, rt) = (self.same_fn(e)?, rt());
                quote!(match (a, b) { (#rt::Sourced::Ready(x), #rt::Sourced::Ready(y)) => #f(x, y), (#rt::Sourced::Pending, #rt::Sourced::Pending) => true, _ => false })
            }
            Repr::Tag(k) => {
                let fields = diag(self.cx.tag_fields(*k, self.span))?;
                let mut parts = vec![quote!(true)];
                for (i, (n, fr)) in fields.iter().enumerate() {
                    let f = self.same_fn(fr)?;
                    let acc = match n {
                        Some(n) => {
                            let n = format_ident!("{}", n);
                            quote!(#n)
                        }
                        None => {
                            let idx = Literal::usize_unsuffixed(i);
                            quote!(#idx)
                        }
                    };
                    parts.push(quote!(#f(&a.#acc, &b.#acc)));
                }
                quote!(#(#parts)&&*)
            }
            Repr::Enum(i) => {
                let mut arms = Vec::new();
                for (v, vr) in self.enum_variants(*i)? {
                    let f = self.same_fn(&vr)?;
                    arms.push(quote!((#t::#v(x), #t::#v(y)) => #f(x, y),));
                }
                quote!(match (a, b) { #(#arms)* _ => false })
            }
            Repr::Never => quote!(match *a {}),
            _ => quote!(a == b),
        };
        self.helpers.push(quote! {
            #[allow(non_snake_case, unused_variables, clippy::all)]
            fn #name(a: &#t, b: &#t) -> bool { #body }
        });
        Ok(name)
    }

    fn id_fn(&mut self, r: &Repr) -> G<Ident> {
        if let Some(i) = self.id_fns.get(r) {
            return Ok(i.clone());
        }
        let name = format_ident!("__id_{}_{}", self.uid, self.id_fns.len());
        self.id_fns.insert(r.clone(), name.clone());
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
            Repr::Missing(k) => {
                let f = self.id_fn(k)?;
                quote!(#rt::mix(17, #f(&a.key)))
            }
            Repr::Tuple(rs) => {
                let mut acc = quote!(7u128);
                for (i, x) in rs.iter().enumerate() {
                    let (f, idx) = (self.id_fn(x)?, Literal::usize_unsuffixed(i));
                    acc = quote!(#rt::mix(#acc, #f(&a.#idx)));
                }
                acc
            }
            Repr::Record(i) => {
                let mut acc = quote!(7u128);
                for (n, x) in self.record_fields(*i)? {
                    let f = self.id_fn(&x)?;
                    acc = quote!(#rt::mix(#acc, #f(&a.#n)));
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
            Repr::Option(e) => {
                let f = self.id_fn(e)?;
                quote!(match a { Some(x) => #rt::mix(11, #f(x)), None => 12 })
            }
            Repr::Result(x, y) => {
                let (f, g) = (self.id_fn(x)?, self.id_fn(y)?);
                quote!(match a { Ok(x) => #rt::mix(13, #f(x)), Err(x) => #rt::mix(14, #g(x)) })
            }
            Repr::Sourced(e) => {
                let f = self.id_fn(e)?;
                quote!(match a { #rt::Sourced::Ready(x) => #rt::mix(15, #f(x)), #rt::Sourced::Pending => 16 })
            }
            Repr::Tag(k) => {
                let fields = diag(self.cx.tag_fields(*k, self.span))?;
                let seed = Literal::u128_suffixed(100 + *k as u128);
                let mut acc = quote!(#seed);
                for (i, (n, fr)) in fields.iter().enumerate() {
                    let f = self.id_fn(fr)?;
                    let field = match n {
                        Some(n) => {
                            let n = format_ident!("{}", n);
                            quote!(#n)
                        }
                        None => {
                            let idx = Literal::usize_unsuffixed(i);
                            quote!(#idx)
                        }
                    };
                    acc = quote!(#rt::mix(#acc, #f(&a.#field)));
                }
                acc
            }
            Repr::Enum(i) => {
                let mut arms = Vec::new();
                for (n, (v, vr)) in self.enum_variants(*i)?.into_iter().enumerate() {
                    let f = self.id_fn(&vr)?;
                    let seed = Literal::u128_suffixed(1000 + n as u128);
                    arms.push(quote!(#t::#v(x) => #rt::mix(#seed, #f(x)),));
                }
                quote!(match a { #(#arms)* })
            }
            Repr::Never => quote!(match *a {}),
            _ => quote!(#rt::id_of(a)),
        };
        self.helpers.push(quote! {
            #[allow(non_snake_case, unused_variables, clippy::all)]
            fn #name(a: &#t) -> u128 { #body }
        });
        Ok(name)
    }

    // ------------------------------------------------------------ coercions

    fn coerce(&mut self, e: TokenStream, from: &Repr, to: &Repr) -> G<TokenStream> {
        if from == to || matches!(from, Repr::Never) {
            return Ok(e);
        }
        if let Some(r) = self.list_coerce(e.clone(), from, to) {
            return r;
        }
        let rt = rt();
        let tt = self.ty(to);
        match (from, to) {
            (Repr::Int(_), Repr::Int(_)) => Ok(quote!((#e as #tt))),
            (Repr::Alts(a), Repr::Alts(b)) => {
                // the same values under the names of another set
                let ft = self.ty(from);
                let mut arms = Vec::new();
                for (n, v) in &self.cx.alt_enums[*a].alts {
                    if let Some((m, _)) = self.cx.alt_enums[*b].alts.iter().find(|x| &x.1 == v) {
                        let (n, m) = (format_ident!("{}", n), format_ident!("{}", m));
                        arms.push(quote!(#ft::#n => #tt::#m,));
                    }
                }
                Ok(
                    quote!(match #e { #(#arms)* #[allow(unreachable_patterns)] _ => unreachable!("proven to be in the narrower set") }),
                )
            }
            (Repr::Missing(a), Repr::Missing(b)) => {
                let inner = self.coerce(quote!(__m.key), a, b)?;
                Ok(quote!({ let __m = #e; #rt::Missing { key: #inner } }))
            }
            // a declared type's struct and the bare tuple of its fields
            (Repr::Tuple(a), Repr::Record(i)) => {
                let (name, fields) = (self.record_path(*i), self.record_fields(*i)?);
                if fields.len() != a.len() {
                    return bug("a tuple of the wrong size for its type");
                }
                let mut parts = Vec::new();
                for (j, ((n, fr), x)) in fields.iter().zip(a).enumerate() {
                    let idx = Literal::usize_unsuffixed(j);
                    let v = self.coerce(quote!(__t.#idx), x, fr)?;
                    parts.push(quote!(#n: #v));
                }
                Ok(quote!({ let __t = #e; #name { #(#parts,)* } }))
            }
            (Repr::Record(i), Repr::Tuple(b)) => {
                let fields = self.record_fields(*i)?;
                if fields.len() != b.len() {
                    return bug("a tuple of the wrong size for its type");
                }
                let mut parts = Vec::new();
                for ((n, fr), y) in fields.iter().zip(b) {
                    parts.push(self.coerce(quote!(__r.#n.clone()), fr, y)?);
                }
                Ok(quote!({ let __r = #e; (#(#parts,)*) }))
            }
            (Repr::Tuple(a), Repr::Tuple(b)) if a.len() == b.len() => {
                let mut parts = Vec::new();
                for (i, (x, y)) in a.iter().zip(b).enumerate() {
                    let idx = Literal::usize_unsuffixed(i);
                    parts.push(self.coerce(quote!(__t.#idx), x, y)?);
                }
                Ok(quote!({ let __t = #e; (#(#parts,)*) }))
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
            (Repr::Option(a), Repr::Option(b)) => {
                let inner = self.coerce(quote!(__x), a, b)?;
                Ok(quote!(#e.map(|__x| #inner)))
            }
            (Repr::Unit(k), Repr::Option(_)) if *k == self.cx.t_none.id => {
                Ok(quote!({ let _ = #e; ::core::option::Option::None }))
            }
            (Repr::Option(a), Repr::Unit(k)) if *k == self.cx.t_none.id => {
                let _ = a;
                Ok(quote!({ let _ = #e; }))
            }
            (Repr::Option(a), _) => {
                let inner = self.coerce(quote!(__o), a, to)?;
                Ok(quote!({ let __o = #e.expect("proven Some"); #inner }))
            }
            (Repr::Result(a, b), Repr::Result(c, d)) => {
                let (x, y) = (
                    self.coerce(quote!(__x), a, c)?,
                    self.coerce(quote!(__x), b, d)?,
                );
                Ok(quote!(match #e { Ok(__x) => Ok(#x), Err(__x) => Err(#y) }))
            }
            (_, Repr::Result(c, d)) => {
                if self.cx.is_failure_repr(from) {
                    let inner = self.coerce(e, from, d)?;
                    Ok(quote!(::core::result::Result::Err(#inner)))
                } else {
                    let inner = self.coerce(e, from, c)?;
                    Ok(quote!(::core::result::Result::Ok(#inner)))
                }
            }
            (Repr::Result(a, b), _) => {
                if self.cx.is_failure_repr(to) {
                    let inner = self.coerce(quote!(__r), b, to)?;
                    Ok(quote!({ let __r = #e.err().expect("proven a failure"); #inner }))
                } else {
                    let inner = self.coerce(quote!(__r), a, to)?;
                    Ok(quote!({ let __r = #e.ok().expect("proven not a failure"); #inner }))
                }
            }
            (Repr::Sourced(a), Repr::Sourced(b)) => {
                let inner = self.coerce(quote!(__x), a, b)?;
                Ok(
                    quote!(match #e { #rt::Sourced::Ready(__x) => #rt::Sourced::Ready(#inner), #rt::Sourced::Pending => #rt::Sourced::Pending }),
                )
            }
            (Repr::Unit(k), Repr::Sourced(_)) if *k == self.cx.t_pending.id => {
                Ok(quote!({ let _ = #e; #rt::Sourced::Pending }))
            }
            (_, Repr::Sourced(b)) => {
                let inner = self.coerce(e, from, b)?;
                Ok(quote!(#rt::Sourced::Ready(#inner)))
            }
            (Repr::Sourced(_), Repr::Unit(k)) if *k == self.cx.t_pending.id => {
                Ok(quote!({ let _ = #e; }))
            }
            (Repr::Sourced(a), _) => {
                let inner = self.coerce(quote!(__s), a, to)?;
                Ok(quote!({ let __s = #e.ready().expect("proven provided"); #inner }))
            }
            (Repr::Unit(k) | Repr::Tag(k), Repr::Enum(_)) => {
                let v = self.tag_ident(*k);
                Ok(quote!(#tt::#v(#e)))
            }
            (Repr::Enum(_), Repr::Unit(k) | Repr::Tag(k)) => {
                let v = self.tag_ident(*k);
                let ft = self.ty(from);
                Ok(
                    quote!(match #e { #ft::#v(__x) => __x, _ => unreachable!("proven to be this tag") }),
                )
            }
            (Repr::Enum(a), Repr::Enum(_)) => {
                let ft = self.ty(from);
                let mut arms = Vec::new();
                for (v, _) in self.enum_variants(*a)? {
                    arms.push(quote!(#ft::#v(__x) => #tt::#v(__x),));
                }
                Ok(quote!(match #e { #(#arms)* }))
            }
            _ => bug(format!("a conversion from {from:?} to {to:?}")),
        }
    }

    // ------------------------------------------------------------ expressions

    fn site_tokens(&self, i: u32) -> TokenStream {
        let rt = rt();
        let (line, column) = match self.cx.sites.get(i as usize) {
            Some(s) => {
                let st = s.start();
                (st.line as u32, st.column as u32)
            }
            None => (0, 0),
        };
        quote!(#rt::Site { line: #line, column: #column })
    }

    fn const_expr(&mut self, v: &Value, r: &Repr) -> G<TokenStream> {
        Ok(match (v, r) {
            // an exact number that is not whole is never written as an integer (it would be
            // cut to one); comparisons round it by their operator instead
            (Value::Num(n), Repr::Int(_)) if !is_whole(n) => {
                return bug(format!("the exact number {n} as an integer"))
            }
            (Value::Num(n), Repr::Int(t)) => int_lit(n, *t),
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
            (Value::Str(s), _) => {
                let s: &str = s;
                quote!(::std::string::String::from(#s))
            }
            (Value::Site(i), _) => self.site_tokens(*i),
            (_, Repr::Alts(i)) => {
                let e = &self.cx.alt_enums[*i];
                let Some((n, _)) = e.alts.iter().find(|a| &a.1 == v) else {
                    return bug("a value outside its closed set");
                };
                let (t, n) = (self.type_path(&e.name, e.span), format_ident!("{}", n));
                quote!(#t::#n)
            }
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
            (_, Repr::Never) => quote!(unreachable!("this value is never needed")),
            // the empty list (a `for` that keeps nothing for some member)
            (Value::Map(m), Repr::Vector(_)) if m.is_empty() => {
                let rt = rt();
                quote!(#rt::Vector::new())
            }
            _ => return bug(format!("the constant `{v}` at run time")),
        })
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

    fn slot_read(&self, t: TermId, cx: &Ctx) -> TokenStream {
        let v = format_ident!("s{}", t);
        if cx.tpl.is_some() {
            quote!(#v.clone().expect("slot evaluated"))
        } else {
            quote!(self.#v.clone().expect("slot evaluated"))
        }
    }

    /// An expression of type `&T` for the value of `t`, read in place where it is kept (an
    /// input, a slot, a parameter) rather than copied: for `view`, `look` and the like.
    fn expr_ref(&mut self, t: TermId, cx: &Ctx) -> G<TokenStream> {
        if cx.leaves.contains(&t) {
            let e = self.expr(t, cx, false)?;
            return Ok(quote!((&#e)));
        }
        if cx.plan.slots.contains(&t) {
            let v = format_ident!("s{}", t);
            return Ok(if cx.tpl.is_some() {
                quote!(#v.as_ref().expect("slot evaluated"))
            } else {
                quote!(self.#v.as_ref().expect("slot evaluated"))
            });
        }
        match self.cx.terms[t as usize].clone() {
            Term::Port(i) if cx.tpl.is_none() => {
                let p = format_ident!("p_{}", cx.ports[i].name);
                Ok(quote!((&self.#p)))
            }
            Term::Param(_, i) => {
                let p = format_ident!("p{}", i);
                Ok(quote!((&#p)))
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
        } else {
            quote!(&mut self.store)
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
        let e = self.expr(t, cx, false)?;
        let from = self.repr(t)?;
        self.coerce(e, &from, to)
    }

    fn tag_test(&mut self, e: TokenStream, r: &Repr, key: TagKey) -> G<TokenStream> {
        let rt = rt();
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
            Repr::Option(inner) => {
                if id == Some(self.cx.t_none.id) {
                    quote!(#e.is_none())
                } else if id == Some(self.cx.t_some.id) {
                    quote!(#e.is_some())
                } else {
                    let i = self.tag_test(quote!(__x.clone()), inner, key)?;
                    quote!(match &#e { Some(__x) => #i, None => false })
                }
            }
            Repr::Result(a, b) => {
                let hits_err = match (&**b, id) {
                    (Repr::Mismatch, Some(i)) => i == self.cx.t_mismatch.id,
                    (Repr::Missing(_), Some(i)) => i == self.cx.t_missing.id,
                    (Repr::Unit(k) | Repr::Tag(k), Some(i)) => *k == i,
                    _ => false,
                };
                if hits_err {
                    quote!(#e.is_err())
                } else {
                    let i = self.tag_test(quote!(__x.clone()), a, key)?;
                    quote!(match &#e { Ok(__x) => #i, Err(_) => false })
                }
            }
            Repr::Sourced(inner) => {
                if id == Some(self.cx.t_pending.id) {
                    quote!(#e.is_pending())
                } else {
                    let i = self.tag_test(quote!(__x.clone()), inner, key)?;
                    quote!(match &#e { #rt::Sourced::Ready(__x) => #i, #rt::Sourced::Pending => false })
                }
            }
            Repr::Enum(_) => {
                let (t, v) = (self.ty(r), self.tag_ident(id.unwrap_or(0)));
                quote!(matches!(#e, #t::#v(_)))
            }
            Repr::Unit(k) | Repr::Tag(k) => {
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
        if let Some(j) = cx.leaves.iter().position(|x| *x == t) {
            let c = format_ident!("c{}", j);
            return Ok(quote!(#c.clone()));
        }
        if !root && cx.plan.slots.contains(&t) {
            return Ok(self.slot_read(t, cx));
        }
        let rt = rt();
        let r = self.repr(t)?;
        let term = self.cx.terms[t as usize].clone();
        match term {
            Term::Port(i) => {
                let p = format_ident!("p_{}", cx.ports[i].name);
                Ok(quote!(self.#p.clone()))
            }
            Term::Param(_, i) => {
                let p = format_ident!("p{}", i);
                Ok(quote!(#p.clone()))
            }
            Term::Sym(_) => bug("a proof symbol in the residual program"),
            Term::Const(v) => self.const_expr(&v, &r),
            Term::Select(c, a, b) if self.alt_test(c).is_some() => {
                self.alt_match(t, c, a, b, &r, cx)
            }
            Term::Select(c, a, b) => {
                let ce = self.expr_as(c, &Repr::Bool, cx)?;
                // `c and a`, `c or b` written as Rust writes them
                if r == Repr::Bool {
                    match (self.cx.term_const_bool(a), self.cx.term_const_bool(b)) {
                        (_, Some(false)) => {
                            let ae = self.expr_as(a, &r, cx)?;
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
                let look = format_ident!("{}Look", path.0);
                let v = alts[i].clone();
                Ok(quote!(
                    matches!(::graph_std::Store::look(#xe), #look::#v(_))
                ))
            }
            Term::TagIs(x, TagKey::Alt(i)) => {
                let (xe, xr) = (self.expr(x, cx, false)?, self.repr(x)?);
                let vals = graph_compiler::types::alt_values(&self.cx.term_desc[x as usize])
                    .unwrap_or_default();
                let (Some(v), Repr::Alts(en)) = (vals.get(i), &xr) else {
                    return bug("an alternative of a value that is not a closed set");
                };
                let e = &self.cx.alt_enums[*en];
                let Some((n, _)) = e.alts.iter().find(|a| &a.1 == v) else {
                    return bug("a value outside its closed set");
                };
                let (t, n) = (self.type_path(&e.name, e.span), format_ident!("{}", n));
                Ok(quote!(matches!(#xe, #t::#n)))
            }
            Term::TagIs(x, key) => {
                let (xe, xr) = (self.expr(x, cx, false)?, self.repr(x)?);
                self.tag_test(xe, &xr, key)
            }
            Term::KeyIn(m, k) => {
                let (me, mr) = (self.expr(m, cx, false)?, self.repr(m)?);
                match &mr {
                    Repr::Map(kr, _) => {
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
            Term::MkTag(k, p) => {
                let def = self.cx.tags[k].clone();
                if k == self.cx.t_some.id {
                    let Repr::Option(inner) = &r else {
                        return bug("Some of a non-option");
                    };
                    let pe = self.expr_as(p, inner, cx)?;
                    return Ok(quote!(::core::option::Option::Some(#pe)));
                }
                if k == self.cx.t_mismatch.id {
                    let pe = self.expr_as(p, &Repr::Site, cx)?;
                    return Ok(quote!(#rt::Mismatch { site: #pe }));
                }
                if k == self.cx.t_missing.id {
                    let Repr::Missing(kr) = &r else {
                        return bug("Missing of another shape");
                    };
                    let pe = self.expr_as(p, kr, cx)?;
                    return Ok(quote!(#rt::Missing { key: #pe }));
                }
                let name = self.type_path(&def.name, def.span);
                let fields = diag(self.cx.tag_fields(k, self.span))?;
                if fields.len() == 1 && fields[0].0.is_none() {
                    let pe = self.expr_as(p, &fields[0].1, cx)?;
                    return Ok(quote!(#name(#pe)));
                }
                let target = Repr::Tuple(fields.iter().map(|f| f.1.clone()).collect());
                let pe = self.expr_as(p, &target, cx)?;
                let inits: Vec<_> = fields
                    .iter()
                    .enumerate()
                    .map(|(i, (n, _))| {
                        let (n, idx) = (
                            format_ident!("{}", n.as_ref().unwrap()),
                            Literal::usize_unsuffixed(i),
                        );
                        quote!(#n: __p.#idx)
                    })
                    .collect();
                Ok(quote!({ let __p = #pe; #name { #(#inits),* } }))
            }
            Term::Payload(x) => {
                let (xe, xr) = (self.expr(x, cx, false)?, self.repr(x)?);
                let own = match &xr {
                    Repr::Option(inner) => (quote!(#xe.expect("proven Some")), (**inner).clone()),
                    Repr::Mismatch => (quote!(#xe.site), Repr::Site),
                    Repr::Missing(kr) => (quote!(#xe.key), (**kr).clone()),
                    Repr::Tag(k) => {
                        let fields = diag(self.cx.tag_fields(*k, self.span))?;
                        if fields.len() == 1 && fields[0].0.is_none() {
                            (quote!(#xe.0), fields[0].1.clone())
                        } else {
                            let parts: Vec<_> = fields
                                .iter()
                                .map(|(n, _)| {
                                    let n = format_ident!("{}", n.as_ref().unwrap());
                                    quote!(__v.#n.clone())
                                })
                                .collect();
                            (
                                quote!({ let __v = #xe; (#(#parts,)*) }),
                                Repr::Tuple(fields.iter().map(|f| f.1.clone()).collect()),
                            )
                        }
                    }
                    other => return bug(format!("the payload of {other:?}")),
                };
                self.coerce(own.0, &own.1, &r)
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
            Term::Prim(Op::Len, args) if self.list_store(args[0]) => self.list_len(args[0], &r, cx),
            Term::Prim(Op::List(graph_compiler::value::ListOp::Sum), args)
                if self.list_store(args[0]) =>
            {
                self.list_sum(args[0], &r, cx)
            }
            Term::Field(x, k) if self.struct_store(x).is_some() => self.store_field(x, &k, &r, cx),
            Term::Field(x, k) => {
                let (xe, xr) = (self.expr(x, cx, false)?, self.repr(x)?);
                let xd = self.cx.term_desc[x as usize].clone();
                let idx = match &*xd {
                    Desc::VecT(..) => k
                        .as_num()
                        .map(|n| n.to_integer().try_into().unwrap_or(0usize)),
                    Desc::MapT(mt) => mt.entries.keys().position(|kk| kk == &k),
                    _ => None,
                };
                if let Repr::Record(i) = &xr {
                    let Value::Kw(key) = &k else {
                        return bug("a field of a struct that is not a name");
                    };
                    let Some((n, fr)) = self.record_fields(*i)?.into_iter().find(|f| f.0 == **key)
                    else {
                        return bug("a field its type does not have");
                    };
                    return self.coerce(quote!(#xe.#n.clone()), &fr, &r);
                }
                let (Some(idx), Repr::Tuple(rs)) = (idx, &xr) else {
                    return bug("a field of a non-record");
                };
                let lit = Literal::usize_unsuffixed(idx);
                self.coerce(quote!(#xe.#lit), &rs[idx], &r)
            }
            Term::Cast(x) if self.enum_store(x).is_some() && self.struct_store(t).is_some() => {
                let look = self.look_of(t, cx)?;
                let ty = self.ty(&r);
                Ok(quote!(<#ty as ::graph_std::Store>::from_look(#look)))
            }
            Term::Cast(x) => self.expr_as(x, &r, cx),
            Term::Extern(i, args) => {
                let path: TokenStream = self.cx.extern_fns[i].tokens.clone();
                let mut parts = Vec::new();
                for (j, a) in args.iter().enumerate() {
                    let d = self.cx.extern_fns[i].inputs[j].clone();
                    let pr = diag(self.cx.repr_of(&d, self.span))?;
                    let ae = self.expr_as(*a, &pr, cx)?;
                    parts.push(if Self::is_copy(&pr) { ae } else { quote!(&#ae) });
                }
                let rd = self.cx.extern_fns[i].result.clone();
                let rr = diag(self.cx.repr_of(&rd, self.span))?;
                self.coerce(quote!(#path(#(#parts),*)), &rr, &r)
            }
            Term::Call(tpl, args) => {
                self.template(tpl)?;
                let f = format_ident!("__tpl_{}_{}", self.uid, tpl);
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
                    // a call from inside the template itself: pass its captured values on
                    for j in 0..self.cx.templates[tpl].captured.len() {
                        let c = format_ident!("c{}", j);
                        parts.push(quote!(#c.clone()));
                    }
                }
                parts.extend(self.src_args(tpl, cx));
                let st = self.store(cx);
                let rr = diag(
                    self.cx
                        .repr_of(&self.cx.templates[tpl].result.clone(), self.span),
                )?;
                self.coerce(quote!(#f(#st, #(#parts),*)?), &rr, &r)
            }
            Term::Each(kind, tpl, args) => {
                self.template(tpl)?;
                let f = format_ident!("__tpl_{}_{}", self.uid, tpl);
                let params = self.cx.templates[tpl].params.clone();
                let elem_r = diag(self.cx.repr_of(params.last().unwrap(), self.span))?;
                let over_map = matches!(kind, EachKind::MapValues | EachKind::FoldEntries);
                let coll = if over_map {
                    self.expr(args[0], cx, false)?
                } else {
                    self.expr_as(args[0], &Repr::Vector(Box::new(elem_r.clone())), cx)?
                };
                let n_fixed = if matches!(kind, EachKind::Fold | EachKind::FoldEntries) {
                    2
                } else {
                    1
                };
                let mut caps = Vec::new();
                let mut cap_names = Vec::new();
                for (j, a) in args[n_fixed..].iter().enumerate() {
                    let n = format_ident!("__cap{}", j);
                    let e = self.expr(*a, cx, false)?;
                    caps.push(quote!(let #n = #e;));
                    cap_names.push(quote!(#n.clone()));
                }
                cap_names.extend(self.src_args(tpl, cx));
                let st = self.store(cx);
                let body_r = diag(
                    self.cx
                        .repr_of(&self.cx.templates[tpl].result.clone(), self.span),
                )?;
                let vt = self.ty(&r);
                match kind {
                    EachKind::Map => {
                        let Repr::Vector(out_el) = &r else {
                            return bug("map to a non-vector");
                        };
                        let conv = self.coerce(quote!(__y), &body_r, out_el)?;
                        Ok(quote!({
                            let __coll = #coll;
                            #(#caps)*
                            let mut __out: #vt = #rt::Vector::new();
                            for __x in __coll.iter() {
                                let __y = #f(#st, __x.clone(), #(#cap_names),*)?;
                                __out = __out.push(#conv);
                            }
                            __out
                        }))
                    }
                    EachKind::FlatMap => {
                        let Repr::Vector(out_el) = &r else {
                            return bug("flat map to a non-vector");
                        };
                        let Repr::Vector(body_el) = &body_r else {
                            return bug("flat map of a non-vector");
                        };
                        let conv = self.coerce(quote!(__z.clone()), body_el, out_el)?;
                        Ok(quote!({
                            let __coll = #coll;
                            #(#caps)*
                            let mut __out: #vt = #rt::Vector::new();
                            for __x in __coll.iter() {
                                let __y = #f(#st, __x.clone(), #(#cap_names),*)?;
                                for __z in __y.iter() {
                                    __out = __out.push(#conv);
                                }
                            }
                            __out
                        }))
                    }
                    EachKind::Filter => {
                        let Repr::Vector(out_el) = &r else {
                            return bug("filter to a non-vector");
                        };
                        let conv = self.coerce(quote!(__x.clone()), &elem_r, out_el)?;
                        Ok(quote!({
                            let __coll = #coll;
                            #(#caps)*
                            let mut __out: #vt = #rt::Vector::new();
                            for __x in __coll.iter() {
                                if #f(#st, __x.clone(), #(#cap_names),*)? {
                                    __out = __out.push(#conv);
                                }
                            }
                            __out
                        }))
                    }
                    EachKind::All => Ok(quote!({
                        let __coll = #coll;
                        #(#caps)*
                        let mut __ok = true;
                        for __x in __coll.iter() {
                            if !#f(#st, __x.clone(), #(#cap_names),*)? {
                                __ok = false;
                                break;
                            }
                        }
                        __ok
                    })),
                    EachKind::MapValues => {
                        let Repr::Map(_, out_el) = &r else {
                            return bug("map_values to a non-map");
                        };
                        let conv = self.coerce(quote!(__y), &body_r, out_el)?;
                        Ok(quote!({
                            let __coll = #coll;
                            #(#caps)*
                            let mut __out: #vt = #rt::Map::new();
                            for (__k, __x) in __coll.iter() {
                                let __y = #f(#st, __x.clone(), #(#cap_names),*)?;
                                __out = __out.insert(__k.clone(), #conv);
                            }
                            __out
                        }))
                    }
                    EachKind::FoldEntries => {
                        let acc_r = diag(self.cx.repr_of(&params[0], self.span))?;
                        let init = self.expr_as(args[1], &acc_r, cx)?;
                        let back = self.coerce(quote!(__y), &body_r, &acc_r)?;
                        let out = self.coerce(quote!(__acc), &acc_r, &r)?;
                        Ok(quote!({
                            let __coll = #coll;
                            #(#caps)*
                            let mut __acc = #init;
                            for (__k, __x) in __coll.iter() {
                                let __y = #f(#st, __acc, __k.clone(), __x.clone(), #(#cap_names),*)?;
                                __acc = #back;
                            }
                            #out
                        }))
                    }
                    EachKind::Fold => {
                        let acc_r = diag(self.cx.repr_of(&params[0], self.span))?;
                        let init = self.expr_as(args[1], &acc_r, cx)?;
                        let back = self.coerce(quote!(__y), &body_r, &acc_r)?;
                        let out = self.coerce(quote!(__acc), &acc_r, &r)?;
                        Ok(quote!({
                            let __coll = #coll;
                            #(#caps)*
                            let mut __acc = #init;
                            for __x in __coll.iter() {
                                let __y = #f(#st, __acc, __x.clone(), #(#cap_names),*)?;
                                __acc = #back;
                            }
                            #out
                        }))
                    }
                }
            }
            Term::SourceGet(i, k) if cx.tpl.is_some() => {
                // inside a template the source is a parameter, and the read is logged
                let Some((kr, vr)) = self.src_reprs.get(&i).cloned() else {
                    return bug("a source read outside its export");
                };
                let ke = self.expr_as(k, &kr, cx)?;
                let s = format_ident!("src{}", i);
                self.coerce(
                    quote!({ let __k = #ke; #s.note(&__k); #s.get(&__k) }),
                    &Repr::Sourced(Box::new(vr)),
                    &r,
                )
            }
            Term::SourceGet(i, k) => {
                let p = format_ident!("p_{}", cx.ports[i].name);
                let (kd, vd) = cx.ports[i].source.clone().unwrap();
                let (kr, vr) = (
                    diag(self.cx.repr_of(&kd, self.span))?,
                    diag(self.cx.repr_of(&vd, self.span))?,
                );
                let ke = self.expr_as(k, &kr, cx)?;
                let kslot = format_ident!("k{}", t);
                self.coerce(quote!({ let __k = #ke; let __v = self.#p.get(&__k); self.#kslot = Some(__k); __v }), &Repr::Sourced(Box::new(vr)), &r)
            }
            Term::Trap(x) => {
                let xe = self.expr(x, cx, false)?;
                Ok(
                    quote!(return ::core::result::Result::Err(#rt::Trap { failure: ::std::format!("{:?}", #xe) })),
                )
            }
            Term::Prim(op, args) => self.prim(op, &args, &r, cx),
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
        match op {
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Quot | Op::Rem | Op::Min | Op::Max => {
                if float {
                    let (x, y) = (self.expr(a[0], cx, false)?, self.expr(a[1], cx, false)?);
                    return Ok(match op {
                        Op::Add => quote!((#x + #y)),
                        Op::Sub => quote!((#x - #y)),
                        Op::Mul => quote!((#x * #y)),
                        Op::Div => quote!((#x / #y)),
                        Op::Rem => quote!((#x % #y)),
                        Op::Min => quote!(#x.min(#y)),
                        Op::Max => quote!(#x.max(#y)),
                        _ => return bug("quot on floats"),
                    });
                }
                if op == Op::Div {
                    return bug("exact division at run time");
                }
                let mut cty = Self::compute_ty(&[r, &reprs[0], &reprs[1]]);
                // a quotient can be one step beyond its operands' type (`i32::MIN / -1` is
                // 2^31): computed one size wider; a remainder fits, but `MIN % -1` panics in
                // Rust, so it is the wrapping one (whose answer, 0, is the exact one)
                if matches!(op, Op::Quot | Op::Rem) {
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
                    Op::Rem => quote!((#x).wrapping_rem(#y)),
                    Op::Min => quote!(#x.min(#y)),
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
                let x = self.expr_as(a[0], &Repr::Bool, cx)?;
                Ok(quote!((!#x)))
            }
            Op::IsWhole => Ok(quote!(true)),
            Op::ToF64 | Op::ToF32 => {
                let x = self.expr(a[0], cx, false)?;
                Ok(quote!((#x as #tt)))
            }
            Op::FloatToInt => {
                let x = self.expr(a[0], cx, false)?;
                let site = self.site_tokens(u32::MAX);
                self.coerce(
                    quote!(#rt::float_to_int(#x as f64, #site)),
                    &Repr::Result(Box::new(Repr::Int(IntTy::I64)), Box::new(Repr::Mismatch)),
                    r,
                )
            }
            Op::Wrap { bits, signed } => {
                let x = self.expr(a[0], cx, false)?;
                let target = Repr::Int(IntTy::from_sized(bits, signed));
                let wt = self.ty(&target);
                self.coerce(quote!((#x as #wt)), &target, r)
            }
            Op::Saturate { bits, signed } => {
                let x = self.expr_as(a[0], &Repr::Int(IntTy::I128), cx)?;
                let target = Repr::Int(IntTy::from_sized(bits, signed));
                let wt = self.ty(&target);
                self.coerce(
                    quote!((#x.clamp(#wt::MIN as i128, #wt::MAX as i128) as #wt)),
                    &target,
                    r,
                )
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
                    let el = match &reprs[0] {
                        Repr::Vector(e) => (**e).clone(),
                        other => return bug(format!("a list function on {other:?}")),
                    };
                    let v = self.expr_as(a[0], &Repr::Vector(Box::new(el.clone())), cx)?;
                    let x = self.expr_as(a[1], &el, cx)?;
                    return Ok(quote!({ let __x = #x; #v.iter().any(|__m| *__m == __x) }));
                }
                // each list input as a run-time vector, with the type of its elements
                let mut xs = Vec::new();
                for (i, t) in a.iter().enumerate() {
                    let el = match &reprs[i] {
                        Repr::Vector(e) => (**e).clone(),
                        Repr::Tuple(rs) if !rs.is_empty() && rs.iter().all(|x| x == &rs[0]) => {
                            rs[0].clone()
                        }
                        other => return bug(format!("a list function on {other:?}")),
                    };
                    xs.push((
                        self.expr_as(*t, &Repr::Vector(Box::new(el.clone())), cx)?,
                        el,
                    ));
                }
                let (x, el) = &xs[0];
                let by = |el: &Repr| {
                    if matches!(el, Repr::F64 | Repr::F32) {
                        quote!(|a, b| a.total_cmp(b))
                    } else {
                        quote!(|a, b| a.cmp(b))
                    }
                };
                Ok(match op {
                    L::Contains => return bug("contains handled above"),
                    // a map from `[name, value]` pairs, and whether no name has two values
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
                    L::Sum => quote!(#x.iter().map(|v| *v as #tt).sum::<#tt>()),
                    L::Sort => {
                        let cmp = by(el);
                        self.coerce(quote!({ let mut __v = #x.to_vec(); __v.sort_by(#cmp); #rt::Vector::from(__v) }), &reprs_vec(el), r)?
                    }
                    L::SortBy => {
                        let (k, kel) = &xs[1];
                        let cmp = if matches!(kel, Repr::F64 | Repr::F32) {
                            quote!(__k[*a].total_cmp(&__k[*b]))
                        } else {
                            quote!(__k[*a].cmp(&__k[*b]))
                        };
                        self.coerce(
                            quote!({
                                let (__x, __k) = (#x.to_vec(), #k.to_vec());
                                let mut __i: ::std::vec::Vec<usize> = (0..__x.len().min(__k.len())).collect();
                                __i.sort_by(|a, b| #cmp);
                                #rt::Vector::from(__i.into_iter().map(|i| __x[i].clone()).collect::<::std::vec::Vec<_>>())
                            }),
                            &reprs_vec(el),
                            r,
                        )?
                    }
                    L::Collect => match (el, r) {
                        (Repr::Result(..), Repr::Result(..)) => {
                            quote!(#x.iter().cloned().collect::<::core::result::Result<::std::vec::Vec<_>, _>>().map(#rt::Vector::from))
                        }
                        other => {
                            return bug(format!(
                                "`list::collect` from {:?} to {:?}",
                                other.0, other.1
                            ))
                        }
                    },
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
                            Term::Const(Value::Str(k)) if i > 0 && !matches!(op, T::Lt | T::Le) => {
                                let k: &str = k;
                                quote!(#k)
                            }
                            _ => self.expr(*t, cx, false)?,
                        },
                    });
                }
                let (x, y, z) = (xs.first(), xs.get(1), xs.get(2));
                let inner = match r {
                    Repr::Option(i) => self.ty(i),
                    _ => quote!(()),
                };
                Ok(match op {
                    T::Lt => quote!((#x < #y)),
                    T::Le => quote!((#x <= #y)),
                    T::Contains => {
                        quote!((#x).contains(::core::convert::AsRef::<str>::as_ref(&#y)))
                    }
                    T::StartsWith => {
                        quote!((#x).starts_with(::core::convert::AsRef::<str>::as_ref(&#y)))
                    }
                    T::EndsWith => {
                        quote!((#x).ends_with(::core::convert::AsRef::<str>::as_ref(&#y)))
                    }
                    T::Find => quote!(#rt::text::find(&#x, &#y).map(|i| i as #inner)),
                    T::Split => quote!(#rt::Vector::from(#rt::text::split(&#x, &#y))),
                    T::Chars => quote!(#rt::Vector::from(#rt::text::chars(&#x))),
                    T::Join => quote!({ let __parts = #x; #rt::text::join(__parts.iter(), &#y) }),
                    T::Trim => quote!((#x).trim().to_string()),
                    T::Upper => quote!((#x).to_uppercase()),
                    T::Lower => quote!((#x).to_lowercase()),
                    T::Replace => quote!((#x).replace(
                        ::core::convert::AsRef::<str>::as_ref(&#y),
                        ::core::convert::AsRef::<str>::as_ref(&#z)
                    )),
                    T::Substring => quote!(#rt::text::substring(&#x, (#y) as usize, (#z) as usize)),
                    T::ParseInt => quote!(#rt::text::parse_int(&#x).map(|i| i as #inner)),
                    T::ParseFloat => quote!(#rt::text::parse_float(&#x)),
                    T::Matches => quote!(#rt::text::matches(&#x, &#y)),
                })
            }
            Op::Format => {
                let Term::Const(Value::Str(text)) = &self.cx.terms[a[0] as usize] else {
                    return bug("format without its text");
                };
                let text = text.to_string();
                let mut xs = Vec::new();
                for t in &a[1..] {
                    xs.push(self.expr(*t, cx, false)?);
                }
                Ok(quote!(::std::format!(#text, #(#xs),*)))
            }
            Op::TextConcat => {
                let (x, y) = (self.expr(a[0], cx, false)?, self.expr(a[1], cx, false)?);
                Ok(quote!(::std::format!("{}{}", #x, #y)))
            }
            Op::Index => {
                let el = match &reprs[0] {
                    Repr::Vector(e) => (**e).clone(),
                    Repr::Tuple(rs) if !rs.is_empty() && rs.iter().all(|x| x == &rs[0]) => {
                        rs[0].clone()
                    }
                    Repr::Tuple(_) => r.clone(),
                    other => return bug(format!("indexing {other:?}")),
                };
                let v = self.expr_as(a[0], &Repr::Vector(Box::new(el.clone())), cx)?;
                let i = self.expr(a[1], cx, false)?;
                self.coerce(
                    quote!(#v.get(#i as usize).expect("position proven in range").clone()),
                    &el,
                    r,
                )
            }
            Op::MapAt | Op::Has | Op::Get => {
                let m = self.expr(a[0], cx, false)?;
                match &reprs[0] {
                    Repr::Map(kr, vr) => {
                        let k = self.expr_as(a[1], kr, cx)?;
                        match op {
                            Op::Has => Ok(quote!(#m.contains_key(&#k))),
                            Op::MapAt => self.coerce(quote!(#m.get(&#k).expect("key proven present").clone()), vr, r),
                            _ => self.coerce(
                                quote!({ let __kk = #k; match #m.get(&__kk) { Some(__v) => Ok(__v.clone()), None => Err(#rt::Missing { key: __kk }) } }),
                                &Repr::Result(vr.clone(), Box::new(Repr::Missing(kr.clone()))),
                                r,
                            ),
                        }
                    }
                    Repr::Vector(el) => {
                        let ct = Repr::Int(IntTy::I128);
                        let k = self.expr_as(a[1], &ct, cx)?;
                        match op {
                            Op::Has => Ok(quote!({ let __k = #k; __k >= 0 && (__k as usize) < #m.len() })),
                            Op::Get => self.coerce(
                                quote!({ let __k = #k; match (if __k >= 0 { #m.get(__k as usize) } else { None }) { Some(__v) => Ok(__v.clone()), None => Err(#rt::Missing { key: __k }) } }),
                                &Repr::Result(el.clone(), Box::new(Repr::Missing(Box::new(Repr::Int(IntTy::I128))))),
                                r,
                            ),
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
            Op::Keys | Op::Values => {
                let m = self.expr(a[0], cx, false)?;
                let own = match (&reprs[0], op) {
                    (Repr::Map(k, _), Op::Keys) => Repr::Vector(k.clone()),
                    (Repr::Map(_, v), _) => Repr::Vector(v.clone()),
                    (other, _) => return bug(format!("the keys of {other:?}")),
                };
                let e = if op == Op::Keys {
                    quote!(#m.keys())
                } else {
                    quote!(#m.values())
                };
                self.coerce(e, &own, r)
            }
            Op::Dissoc => {
                let Repr::Map(kr, _) = r else {
                    return bug("dissoc on a non-map");
                };
                let (m, k) = (self.expr_as(a[0], r, cx)?, self.expr_as(a[1], kr, cx)?);
                Ok(quote!(#m.remove(&#k)))
            }
            Op::Slice => {
                let (v, i, j) = (
                    self.expr_as(a[0], r, cx)?,
                    self.expr(a[1], cx, false)?,
                    self.expr(a[2], cx, false)?,
                );
                Ok(quote!(#v.slice(#i as usize, #j as usize)))
            }
            Op::Range => {
                let Repr::Vector(el) = r else {
                    return bug("range to a non-vector");
                };
                let (n, et) = (
                    self.expr_as(a[0], &Repr::Int(IntTy::I128), cx)?,
                    self.ty(el),
                );
                Ok(quote!((0..#n).map(|__i| __i as #et).collect::<#tt>()))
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
                    let v = format_ident!("s{}", c);
                    let cr = self.repr(c)?;
                    if cr != Repr::Bool {
                        return bug("a non-boolean condition");
                    }
                    parts.push(if cx.tpl.is_some() {
                        quote!(#v == Some(#truth))
                    } else {
                        quote!(self.#v == Some(#truth))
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
                let name = match self.clauses.get(&key) {
                    Some(n) => n.clone(),
                    None => {
                        let n = format_ident!("__c{}", self.clauses.len());
                        self.clause_lets.push(quote!(let #n: bool = #(#parts)&&*;));
                        self.clauses.insert(key, n.clone());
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
            let name = match self.guards_seen.get(&key) {
                Some(n) => n.clone(),
                None => {
                    let n = format_ident!("__g{}", self.guards_seen.len());
                    self.clause_lets.push(quote!(let #n: bool = #(#alts)||*;));
                    self.guards_seen.insert(key, n.clone());
                    n
                }
            };
            return Ok(quote!(#name));
        }
        Ok(quote!((#(#alts)||*)))
    }

    /// The source ports a template reads, directly or through the templates it instantiates.
    fn tpl_sources(&self, tpl: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        let mut tpls = vec![tpl];
        let mut seen_t = BTreeSet::new();
        while let Some(tp) = tpls.pop() {
            if !seen_t.insert(tp) {
                continue;
            }
            let leaves = &self.cx.templates[tp].captured;
            let mut stack: Vec<TermId> = self.cx.templates[tp].body.into_iter().collect();
            let mut seen = BTreeSet::new();
            while let Some(t) = stack.pop() {
                if !seen.insert(t) || leaves.contains(&t) {
                    continue;
                }
                match &self.cx.terms[t as usize] {
                    Term::SourceGet(i, _) => {
                        out.insert(*i);
                    }
                    Term::Call(x, _) | Term::Each(_, x, _) => tpls.push(*x),
                    _ => {}
                }
                stack.extend(self.cx.terms[t as usize].children());
            }
        }
        out
    }

    /// The sources a node reads through templates in its own expression.
    fn node_sources(&self, t: TermId, p: &Plan) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        let mut stack = vec![t];
        let mut seen = BTreeSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) || (x != t && p.slots.contains(&x)) {
                continue;
            }
            if let Term::Call(tp, _) | Term::Each(_, tp, _) = &self.cx.terms[x as usize] {
                out.extend(self.tpl_sources(*tp));
            }
            stack.extend(self.cx.terms[x as usize].children());
        }
        out
    }

    fn src_args(&self, tpl: usize, cx: &Ctx) -> Vec<TokenStream> {
        self.tpl_sources(tpl)
            .into_iter()
            .map(|i| {
                if cx.tpl.is_some() {
                    let s = format_ident!("src{}", i);
                    quote!(#s)
                } else {
                    let p = format_ident!("p_{}", cx.ports[i].name);
                    quote!(&self.#p)
                }
            })
            .collect()
    }

    /// The memoized function for a template (spec 14.5, 16.4).
    fn template(&mut self, tpl: usize) -> G<()> {
        if !self.tpl_done.insert(tpl) {
            return Ok(());
        }
        // a template is a function of its own: the conditions named in whatever is being
        // generated around it are not in its scope
        let saved = (
            std::mem::take(&mut self.clauses),
            std::mem::take(&mut self.guards_seen),
            std::mem::take(&mut self.clause_lets),
        );
        let r = self.template_body(tpl);
        (self.clauses, self.guards_seen, self.clause_lets) = saved;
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
        };
        let rr = diag(
            self.cx
                .repr_of(&self.cx.templates[tpl].result.clone(), self.span),
        )?;
        let rty = self.ty(&rr);
        let mut sig = Vec::new();
        let mut key = {
            let seed = Literal::u128_suffixed(0x7e39_0000 + tpl as u128);
            quote!(#seed)
        };
        for (i, d) in params.iter().enumerate() {
            let pr = diag(self.cx.repr_of(d, self.span))?;
            let (n, t, idf) = (format_ident!("p{}", i), self.ty(&pr), self.id_fn(&pr)?);
            sig.push(quote!(#n: #t));
            key = quote!(#rt::mix(#key, #idf(&#n)));
        }
        for (j, c) in captured.iter().enumerate() {
            let cr = self.repr(*c)?;
            let (n, t, idf) = (format_ident!("c{}", j), self.ty(&cr), self.id_fn(&cr)?);
            sig.push(quote!(#n: #t));
            key = quote!(#rt::mix(#key, #idf(&#n)));
        }
        // an instance that reads a source is remembered together with what it read: the
        // keys, and the identity of the value each had. It is reused only while they agree.
        let srcs = self.tpl_sources(tpl);
        let (
            mut dep_tys,
            mut dep_pats,
            mut valid,
            mut renote,
            mut marks,
            mut collect,
            mut dep_vals,
        ) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        for i in &srcs {
            let Some((kr, vr)) = self.src_reprs.get(i).cloned() else {
                return bug("a source read outside its export");
            };
            let (n, kt, vt) = (format_ident!("src{}", i), self.ty(&kr), self.ty(&vr));
            sig.push(quote!(#n: &#rt::SourcePort<#kt, #vt>));
            let idf = self.id_fn(&Repr::Sourced(Box::new(vr)))?;
            let (d, m) = (format_ident!("__d{}", i), format_ident!("__m{}", i));
            dep_tys.push(quote!(::std::vec::Vec<(#kt, u128)>));
            dep_pats.push(quote!(#d));
            valid.push(quote!(#d.iter().all(|(k, id)| #idf(&#n.get(k)) == *id)));
            renote.push(quote!(for (k, _) in &#d { #n.note(k); }));
            marks.push(quote!(let #m = #n.log_len();));
            collect.push(quote!(let #d: ::std::vec::Vec<(#kt, u128)> = #n.log_since(#m).into_iter().map(|k| { let id = #idf(&#n.get(&k)); (k, id) }).collect();));
            dep_vals.push(quote!(#d));
        }
        let (lookup, remember) = if srcs.is_empty() {
            (
                quote!(if let Some(__v) = st.get::<#rty>(__key) { return Ok(__v); }),
                quote!(st.put(__key, __r.clone());),
            )
        } else {
            (
                quote! {
                    if let Some((__v, #(#dep_pats),*)) = st.get::<(#rty, #(#dep_tys),*)>(__key) {
                        if #(#valid)&&* {
                            #(#renote)*
                            return Ok(__v);
                        }
                    }
                    #(#marks)*
                },
                quote! {
                    #(#collect)*
                    st.put(__key, (__r.clone(), #(#dep_vals),*));
                },
            )
        };
        let mut lets = Vec::new();
        for t in &p.order {
            if *t == body {
                continue;
            }
            let (v, tr) = (format_ident!("s{}", t), self.repr(*t)?);
            let (ty, e) = (self.ty(&tr), self.expr(*t, &cx, true)?);
            let g = self.guard_expr(&p.guards[t], &cx)?;
            lets.append(&mut self.clause_lets);
            lets.push(
                quote!(let #v: ::core::option::Option<#ty> = if #g { Some(#e) } else { None };),
            );
        }
        let be = self.expr(body, &cx, true)?;
        let br = self.repr(body)?;
        let be = self.coerce(be, &br, &rr)?;
        let name = format_ident!("__tpl_{}_{}", self.uid, tpl);
        self.helpers.push(quote! {
            #[allow(non_snake_case, unused_variables, unused_mut, unused_parens, unreachable_code, clippy::all)]
            fn #name(st: &mut #rt::Store, #(#sig),*) -> ::core::result::Result<#rty, #rt::Trap> {
                let __key = #key;
                #lookup
                if !st.enter(__key) {
                    return Err(#rt::Trap { failure: ::std::string::String::from("a recursive function demanded its own result: the recursion does not terminate") });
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

    // ------------------------------------------------------------ the graph type

    fn graph(&mut self, ge: &GraphExport) -> G<TokenStream> {
        let rt = rt();
        self.span = ge.span;
        self.clauses.clear();
        self.guards_seen.clear();
        self.clause_lets.clear();
        let name = Ident::new(&ge.rust_name, ge.span);
        let inputs_name = Ident::new(&format!("{}Inputs", ge.rust_name), ge.span);
        let settled_name = Ident::new(&format!("{}Settled", ge.rust_name), ge.span);
        let outputs_name = Ident::new(&format!("{}Outputs", ge.rust_name), ge.span);
        // outputs, each at its own representation
        let mut roots = Vec::new();
        let mut out_reprs = Vec::new();
        for o in &ge.outputs {
            let or = diag(self.cx.repr_of(&o.desc, ge.span)).map_err(|mut d| {
                d.msg = format!("the output `{}`: {}", o.name, d.msg);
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
        self.src_reprs.clear();
        for (i, port) in ge.ports.iter().enumerate() {
            if let Some((kd, vd)) = &port.source {
                let reprs = (
                    diag(self.cx.repr_of(kd, port.span))?,
                    diag(self.cx.repr_of(vd, port.span))?,
                );
                self.src_reprs.insert(i, reprs);
            }
        }
        let p = plan(self.cx, &roots, &BTreeSet::new());
        if p.cyclic {
            return bug(
                "a value needed only under a condition that itself depends on that value lazily",
            );
        }
        let cx = Ctx {
            plan: &p,
            tpl: None,
            leaves: &[],
            ports: &ge.ports,
        };
        let index: BTreeMap<TermId, usize> =
            p.order.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        let n_nodes = p.order.len();
        let n_out = roots.len();

        let mut fields = Vec::new();
        let mut inits = Vec::new();
        let mut input_fields = Vec::new();
        let mut methods = Vec::new();
        let mut snapshot = Vec::new();
        let mut finish = Vec::new();
        let mut stale_checks = Vec::new();
        let mut new_checks = Vec::new();
        let any_door = ge
            .doors
            .iter()
            .any(|d| ge.ports[d.0].kind == PortKind::Value);

        for (i, port) in ge.ports.iter().enumerate() {
            let pn = format_ident!("p_{}", port.name);
            let qn = format_ident!("q_{}", port.name);
            let user = Ident::new(&port.name, port.span);
            let readers: Vec<usize> = p
                .order
                .iter()
                .enumerate()
                .filter(|(_, t)| p.reads_ports[t].contains(&i))
                .map(|(j, _)| j)
                .collect();
            if port.kind == PortKind::Source {
                let (kd, vd) = port.source.clone().unwrap();
                let (kr, vr) = (
                    diag(self.cx.repr_of(&kd, port.span))?,
                    diag(self.cx.repr_of(&vd, port.span))?,
                );
                let (kt, vt, same_v) = (self.ty(&kr), self.ty(&vr), self.same_fn(&vr)?);
                fields.push(quote!(#pn: #rt::SourcePort<#kt, #vt>));
                inits.push(quote!(#pn: ::core::default::Default::default()));
                let (provide, retract, demands) = (
                    Ident::new(&format!("provide_{}", port.name), port.span),
                    Ident::new(&format!("retract_{}", port.name), port.span),
                    Ident::new(&format!("demands_{}", port.name), port.span),
                );
                let sd = ge.source_doors.iter().find(|d| d.0 == i).cloned();
                let provide_fn = if let Some((_, kdoor, vdoor)) = sd {
                    let site = self.cx.site(port.span);
                    let site = self.site_tokens(site);
                    let mut checks = Vec::new();
                    for (door, var) in [(kdoor, quote!(k)), (vdoor, quote!(v))] {
                        if let Some(tpl) = door {
                            self.template(tpl)?;
                            let f = format_ident!("__tpl_{}_{}", self.uid, tpl);
                            checks.push(quote!(if !#f(&mut __door_store, #var.clone()).unwrap_or(false) { return Err(#rt::Mismatch { site: #site }); }));
                        }
                    }
                    quote! {
                        /// Provide the value of one key of this source. Both are tested against
                        /// the source's types (spec 15.5).
                        pub fn #provide(&mut self, k: impl ::core::convert::Into<#kt>, v: impl ::core::convert::Into<#vt>) -> ::core::result::Result<(), #rt::Mismatch> {
                            let (k, v) = (k.into(), v.into());
                            let mut __door_store = #rt::Store::new(1);
                            #(#checks)*
                            self.#pn.provide(k, v, #same_v);
                            Ok(())
                        }
                    }
                } else {
                    quote! {
                        /// Provide the value of one key of this source.
                        pub fn #provide(&mut self, k: impl ::core::convert::Into<#kt>, v: impl ::core::convert::Into<#vt>) {
                            self.#pn.provide(k.into(), v.into(), #same_v);
                        }
                    }
                };
                methods.push(quote! {
                    #provide_fn
                    /// Take a key back to `Pending`.
                    pub fn #retract(&mut self, k: &#kt) {
                        self.#pn.retract(k);
                    }
                    /// The keys read in the last settle.
                    pub fn #demands(&self) -> impl ::core::iter::Iterator<Item = &#kt> + '_ {
                        self.#pn.demands()
                    }
                });
                let mut marks = Vec::new();
                let mut demand = Vec::new();
                for (j, t) in p.order.iter().enumerate() {
                    if matches!(self.cx.terms[*t as usize], Term::SourceGet(s, _) if s == i) {
                        let kslot = format_ident!("k{}", t);
                        fields.push(quote!(#kslot: ::core::option::Option<#kt>));
                        inits.push(quote!(#kslot: None));
                        marks.push(quote!(if self.#kslot.as_ref().is_some_and(|k| self.#pn.dirty_contains(k)) { self.stale[#j] = true; }));
                        demand.push(quote!(if !self.stale[#j] { if let Some(k) = &self.#kslot { __d.push(k.clone()); } }));
                    }
                }
                // nodes that read this source through templates: any change wakes them
                for (j, t) in p.order.iter().enumerate() {
                    if self.node_sources(*t, &p).contains(&i) {
                        let log = format_ident!("l{}_{}", t, i);
                        fields.push(quote!(#log: ::std::vec::Vec<#kt>));
                        inits.push(quote!(#log: ::std::vec::Vec::new()));
                        marks.push(quote!(if self.#log.iter().any(|k| self.#pn.dirty_contains(k)) { self.stale[#j] = true; }));
                        demand.push(
                            quote!(if !self.stale[#j] { __d.extend(self.#log.iter().cloned()); }),
                        );
                    }
                }
                snapshot.push(quote!(#(#marks)* self.#pn.clear_dirty();));
                finish.push(quote!({ let mut __d = ::std::vec::Vec::new(); #(#demand)* self.#pn.set_demands(__d); }));
                stale_checks.push(quote!(self.#pn.is_dirty()));
                continue;
            }
            let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
            let (pt, same) = (self.ty(&pr), self.same_fn(&pr)?);
            fields.push(quote!(#pn: #pt));
            fields.push(quote!(#qn: ::core::option::Option<#pt>));
            inits.push(quote!(#qn: None));
            let marks: Vec<_> = readers
                .iter()
                .map(|j| quote!(self.stale[#j] = true;))
                .collect();
            let compare = quote! {
                if !self.#qn.as_ref().is_some_and(|q| #same(q, &self.#pn)) {
                    #(#marks)*
                    self.#qn = Some(self.#pn.clone());
                }
            };
            stale_checks.push(quote!(!self.#qn.as_ref().is_some_and(|q| #same(q, &self.#pn))));
            match port.kind {
                PortKind::Value => {
                    input_fields.push(quote!(pub #user: #pt));
                    inits.push(quote!(#pn: inputs.#user));
                    let setter = Ident::new(&format!("set_{}", port.name), port.span);
                    if let Some((_, tpl)) = ge.doors.iter().find(|d| d.0 == i) {
                        self.template(*tpl)?;
                        let f = format_ident!("__tpl_{}_{}", self.uid, tpl);
                        let site = self.cx.site(port.span);
                        let site = self.site_tokens(site);
                        // the test reads the value as its plain fields
                        let seen = diag(
                            self.cx
                                .repr_of(&self.cx.templates[*tpl].params[0].clone(), port.span),
                        )?;
                        let (at_new, at_set) = (
                            self.coerce(quote!(inputs.#user.clone()), &pr, &seen)?,
                            self.coerce(quote!(v.clone()), &pr, &seen)?,
                        );
                        new_checks.push(quote! {
                            if !#f(&mut __door_store, #at_new).unwrap_or(false) {
                                return Err(#rt::Mismatch { site: #site });
                            }
                        });
                        methods.push(quote! {
                            /// Set this input. The value is tested against the port's type (spec 15.5).
                            pub fn #setter(&mut self, v: impl ::core::convert::Into<#pt>) -> ::core::result::Result<(), #rt::Mismatch> {
                                let v = v.into();
                                let mut __door_store = #rt::Store::new(1);
                                if !#f(&mut __door_store, #at_set).unwrap_or(false) {
                                    return Err(#rt::Mismatch { site: #site });
                                }
                                self.#pn = v;
                                Ok(())
                            }
                        });
                    } else {
                        methods.push(quote! {
                            /// Set this input. Nothing is computed until `settle`.
                            pub fn #setter(&mut self, v: impl ::core::convert::Into<#pt>) {
                                self.#pn = v.into();
                            }
                        });
                    }
                    snapshot.push(compare);
                }
                PortKind::Events => {
                    let Repr::Vector(er) = &pr else {
                        return bug("an event port that is not a vector");
                    };
                    let et = self.ty(er);
                    inits.push(quote!(#pn: #rt::Vector::new()));
                    let push = Ident::new(&format!("push_{}", port.name), port.span);
                    if let Some((_, tpl)) = ge.doors.iter().find(|d| d.0 == i) {
                        self.template(*tpl)?;
                        let f = format_ident!("__tpl_{}_{}", self.uid, tpl);
                        let site = self.cx.site(port.span);
                        let site = self.site_tokens(site);
                        let seen = diag(
                            self.cx
                                .repr_of(&self.cx.templates[*tpl].params[0].clone(), port.span),
                        )?;
                        let at_push = self.coerce(quote!(e.clone()), er, &seen)?;
                        methods.push(quote! {
                            /// Push one event; it is seen by the next settle. The event is
                            /// tested against the port's type (spec 15.5).
                            pub fn #push(&mut self, e: impl ::core::convert::Into<#et>) -> ::core::result::Result<(), #rt::Mismatch> {
                                let e = e.into();
                                let mut __door_store = #rt::Store::new(1);
                                if !#f(&mut __door_store, #at_push).unwrap_or(false) {
                                    return Err(#rt::Mismatch { site: #site });
                                }
                                self.#pn = self.#pn.push(e);
                                Ok(())
                            }
                        });
                    } else {
                        methods.push(quote! {
                            /// Push one event; it is seen by the next settle.
                            pub fn #push(&mut self, e: impl ::core::convert::Into<#et>) {
                                self.#pn = self.#pn.push(e.into());
                            }
                        });
                    }
                    snapshot.push(compare);
                    finish.push(quote!(self.#pn = #rt::Vector::new();));
                }
                PortKind::Kept => {
                    let nn = format_ident!("n_{}", port.name);
                    // the first value: written in the language (the old pipeline), or given
                    // by Rust with the inputs (book section 12)
                    let start = match &port.start {
                        Some(v) => self.const_expr(v, &pr)?,
                        None => {
                            input_fields.push(quote!(pub #user: #pt));
                            quote!(inputs.#user.clone())
                        }
                    };
                    fields.push(quote!(#nn: #pt));
                    inits.push(quote!(#pn: #start));
                    inits.push(quote!(#nn: #start));
                    methods.push(quote! {
                        /// This kept port's value in the next snapshot.
                        pub fn #user(&self) -> &#pt {
                            &self.#nn
                        }
                    });
                    snapshot.push(quote!(self.#pn = self.#nn.clone(); #compare));
                    let oi = ge.outputs.iter().position(|o| o.name == port.name).unwrap();
                    let slot = format_ident!("s{}", roots[oi]);
                    let conv = self.coerce(
                        quote!(self.#slot.clone().expect("output settled")),
                        &out_reprs[oi],
                        &pr,
                    )?;
                    finish.push(quote!(self.#nn = #conv;));
                    stale_checks.push(quote!(!#same(&self.#nn, &self.#pn)));
                }
                PortKind::Source => unreachable!(),
            }
        }

        // nodes
        let mut node_code = Vec::new();
        for (j, t) in p.order.iter().enumerate() {
            let slot = format_ident!("s{}", t);
            let tr = self.repr(*t)?;
            let (ty, same) = (self.ty(&tr), self.same_fn(&tr)?);
            fields.push(quote!(#slot: ::core::option::Option<#ty>));
            inits.push(quote!(#slot: None));
            let e = self.expr(*t, &cx, true)?;
            let g = self.guard_expr(&p.guards[t], &cx)?;
            node_code.append(&mut self.clause_lets);
            let marks: Vec<_> = p
                .order
                .iter()
                .filter(|r| p.reads_slots[r].contains(t))
                .map(|r| {
                    let k = index[r];
                    quote!(self.stale[#k] = true;)
                })
                .collect();
            let outs: Vec<_> = roots
                .iter()
                .enumerate()
                .filter(|(_, r)| *r == t)
                .map(|(o, _)| quote!(self.changed[#o] = true;))
                .collect();
            let mut pre = Vec::new();
            let mut post = Vec::new();
            for i in self.node_sources(*t, &p) {
                let (pn, log) = (
                    format_ident!("p_{}", ge.ports[i].name),
                    format_ident!("l{}_{}", t, i),
                );
                pre.push(quote!(self.#pn.take_log();));
                post.push(quote!(self.#log = self.#pn.take_log();));
            }
            // a node with no guard is worked out whenever it is stale
            let cond = if g.to_string() == "true" {
                quote!(self.stale[#j])
            } else {
                quote!(self.stale[#j] && #g)
            };
            node_code.push(quote! {
                if #cond {
                    #(#pre)*
                    let __v: #ty = #e;
                    #(#post)*
                    if !self.#slot.as_ref().is_some_and(|old| #same(old, &__v)) {
                        self.#slot = Some(__v);
                        #(#marks)*
                        #(#outs)*
                    }
                    self.stale[#j] = false;
                }
            });
        }

        // outputs
        let mut getters = Vec::new();
        let mut out_fields = Vec::new();
        let mut out_inits = Vec::new();
        for (o, out) in ge.outputs.iter().enumerate() {
            {
                let (g, ty) = (
                    Ident::new(&out.name, self.src.output(ge.span, &out.name)),
                    self.ty(&out_reprs[o]),
                );
                out_fields.push(quote!(pub #g: #ty));
                out_inits.push(quote!(#g: self.#g().clone()));
            }
            let osp = self.src.output(ge.span, &out.name);
            let (g, gc) = (
                Ident::new(&out.name, osp),
                Ident::new(&format!("{}_changed", out.name), osp),
            );
            let slot = format_ident!("s{}", roots[o]);
            let ty = self.ty(&out_reprs[o]);
            getters.push(quote! {
                pub fn #g(&self) -> &#ty {
                    self.g.#slot.as_ref().expect("output settled")
                }
                /// Whether this output changed in the last settle.
                pub fn #gc(&self) -> bool {
                    self.g.changed[#o]
                }
            });
        }

        // methods are found at the export that makes them
        let m = |n: &str| Ident::new(n, ge.span);
        let (m_new, m_settle, m_settled, m_is_stale, m_to_outputs, m_cap, m_evals) = (
            m("new"),
            m("settle"),
            m("settled"),
            m("is_stale"),
            m("to_outputs"),
            m("with_store_capacity"),
            m("template_evaluations"),
        );
        let (new_ret, new_ok) = if any_door {
            (
                quote!(::core::result::Result<#name, #rt::Mismatch>),
                quote!(Ok(__g)),
            )
        } else {
            (quote!(#name), quote!(__g))
        };
        let door_store = if any_door {
            quote!(let mut __door_store = #rt::Store::new(1);)
        } else {
            quote!()
        };
        let stale_any = if stale_checks.is_empty() {
            quote!(false)
        } else {
            quote!(#(#stale_checks)||*)
        };
        let fallible = self.can_trap(&roots);
        let (settle_ret, settle_body, trap_ty, try_settle) = if fallible {
            (
                quote!(::core::result::Result<#settled_name<'_>, #rt::Trap>),
                quote!(self.__settle()?; Ok(#settled_name { g: self })),
                quote!(#rt::Trap),
                quote!(self.#m_settle()),
            )
        } else {
            (
                quote!(#settled_name<'_>),
                quote!(if self.__settle().is_err() { unreachable!("this graph contains nothing that can trap") } #settled_name { g: self }),
                quote!(::core::convert::Infallible),
                quote!(Ok(self.#m_settle())),
            )
        };
        let (input_err, try_new) = if any_door {
            (quote!(#rt::Mismatch), quote!(#name::#m_new(inputs)))
        } else {
            (
                quote!(::core::convert::Infallible),
                quote!(Ok(#name::#m_new(inputs))),
            )
        };
        self.helpers.push(quote! {
            #[allow(non_snake_case, non_camel_case_types, unused_variables, unused_mut, unused_parens, unreachable_code, clippy::all)]
            impl #name {
                pub fn #m_new(inputs: #inputs_name) -> #new_ret {
                    #door_store
                    #(#new_checks)*
                    let __g = #name {
                        #(#inits,)*
                        stale: [true; #n_nodes],
                        changed: [false; #n_out],
                        ok: false,
                        store: #rt::Store::new(#rt::DEFAULT_STORE_CAPACITY),
                    };
                    #new_ok
                }
                /// Set the capacity of the store of template instances (spec 16.4).
                pub fn #m_cap(mut self, entries: usize) -> Self {
                    self.store = #rt::Store::new(entries);
                    self
                }
                #(#methods)*
                /// Would `settle` do any work?
                pub fn #m_is_stale(&self) -> bool {
                    !self.ok || #stale_any
                }
                /// Bring every output up to date with the current inputs (spec 16.3).
                /// Returns the outputs directly when nothing in the graph can trap.
                pub fn #m_settle(&mut self) -> #settle_ret {
                    #settle_body
                }
                fn __settle(&mut self) -> ::core::result::Result<(), #rt::Trap> {
                    self.ok = false;
                    self.changed = [false; #n_out];
                    self.store.reset_progress();
                    #(#snapshot)*
                    #(#node_code)*
                    #(#finish)*
                    self.ok = true;
                    Ok(())
                }
                /// The last successful settle, if the graph has not trapped since.
                pub fn #m_settled(&self) -> ::core::option::Option<#settled_name<'_>> {
                    if self.ok { Some(#settled_name { g: self }) } else { None }
                }
                /// How many template instances have been evaluated; for tests and tuning.
                pub fn #m_evals(&self) -> u64 {
                    self.store.evaluations
                }
            }
            #[allow(non_snake_case, clippy::all)]
            impl<'a> #settled_name<'a> {
                #(#getters)*
                /// The outputs by value.
                pub fn #m_to_outputs(&self) -> #outputs_name {
                    #outputs_name { #(#out_inits,)* }
                }
            }
            #[allow(clippy::all)]
            impl #rt::Graph for #name {
                type Inputs = #inputs_name;
                type Outputs = #outputs_name;
                type Settled<'a> = #settled_name<'a>;
                type InputError = #input_err;
                type Trap = #trap_ty;
                fn try_new(inputs: #inputs_name) -> ::core::result::Result<Self, #input_err> {
                    #try_new
                }
                fn try_settle(&mut self) -> ::core::result::Result<#settled_name<'_>, #trap_ty> {
                    #try_settle
                }
                fn last_settled(&self) -> ::core::option::Option<#settled_name<'_>> {
                    self.#m_settled()
                }
                fn needs_settle(&self) -> bool {
                    self.#m_is_stale()
                }
                fn outputs(&mut self) -> ::core::result::Result<#outputs_name, #trap_ty> {
                    #rt::Graph::try_settle(self).map(|s| s.#m_to_outputs())
                }
            }
        });
        Ok(quote! {
            #[allow(non_snake_case, non_camel_case_types)]
            pub struct #name {
                #(#fields,)*
                stale: [bool; #n_nodes],
                changed: [bool; #n_out],
                ok: bool,
                store: #rt::Store,
            }
            #[allow(non_snake_case, non_camel_case_types)]
            pub struct #inputs_name {
                #(#input_fields,)*
            }
            #[allow(non_camel_case_types)]
            pub struct #settled_name<'a> {
                g: &'a #name,
            }
            #[derive(Clone, Debug)]
            #[allow(non_snake_case, non_camel_case_types)]
            pub struct #outputs_name {
                #(#out_fields,)*
            }
        })
    }

    /// Whether settling can stop: a `trap`, or run-time recursion (which traps if it does
    /// not terminate), anywhere in the residual program.
    fn can_trap(&self, roots: &[TermId]) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TermId> = roots.to_vec();
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            match &self.cx.terms[t as usize] {
                Term::Trap(_) | Term::Call(..) => return true,
                Term::Each(_, tpl, _) => stack.extend(self.cx.templates[*tpl].body),
                _ => {}
            }
            stack.extend(self.cx.terms[t as usize].children());
        }
        false
    }

    fn type_decls(&mut self) -> G<TokenStream> {
        let mut out = Vec::new();
        for k in 0..self.cx.tags.len() {
            if !self.cx.tags[k].user {
                continue;
            }
            let name = self.tag_ident(k);
            let Ok(fields) = self.cx.tag_fields(k, self.span) else {
                continue;
            };
            self.emitted.insert(self.cx.tags[k].name.clone());
            if self.cx.rust_types.contains_key(&self.cx.tags[k].name) {
                continue;
            }
            let plain = fields.iter().all(|f| self.plain(&f.1));
            let derive = if plain {
                quote!(#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)])
            } else {
                quote!(#[derive(Clone, Debug, PartialEq)])
            };
            if fields.is_empty() {
                out.push(quote!(#derive pub struct #name;));
            } else if fields.len() == 1 && fields[0].0.is_none() {
                let t = self.ty(&fields[0].1);
                out.push(quote!(#derive pub struct #name(pub #t);));
            } else {
                let fs: Vec<_> = fields
                    .iter()
                    .map(|(n, r)| {
                        let n = n.as_ref().unwrap();
                        let (n, t) = (
                            Ident::new(n, self.src.field(&self.cx.tags[k].name, n)),
                            self.ty(r),
                        );
                        quote!(pub #n: #t)
                    })
                    .collect();
                out.push(quote!(#derive #[allow(non_snake_case)] pub struct #name { #(#fs,)* }));
            }
        }
        // each may bring in another, so count as we go
        let mut i = 0;
        while i < self.cx.records.len() {
            let name = self.cx.records[i].name.clone();
            let fields = self.record_fields(i)?;
            i += 1;
            self.emitted.insert(name.clone());
            if self.cx.rust_types.contains_key(&name) {
                continue;
            }
            let plain = fields.iter().all(|f| self.plain(&f.1));
            let derive = if plain {
                quote!(#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)])
            } else {
                quote!(#[derive(Clone, Debug, PartialEq)])
            };
            let ident = Ident::new(&name, self.src.binder(&name));
            let fs: Vec<_> = fields
                .iter()
                .map(|(n, r)| {
                    let t = self.ty(r);
                    quote!(pub #n: #t)
                })
                .collect();
            out.push(quote!(#derive #[allow(non_snake_case, non_camel_case_types)] pub struct #ident { #(#fs,)* }));
        }
        for i in 0..self.cx.alt_enums.len() {
            let e = &self.cx.alt_enums[i];
            let name = Ident::new(&e.name, e.span);
            let variants: Vec<_> = e
                .alts
                .iter()
                .zip(&e.alt_spans)
                .map(|(a, sp)| Ident::new(&a.0, *sp))
                .collect();
            self.emitted.insert(e.name.clone());
            if self.cx.rust_types.contains_key(&e.name) {
                continue;
            }
            let hidden = if e.name.starts_with("__Set") {
                quote!(#[doc(hidden)] #[allow(non_camel_case_types)])
            } else {
                quote!()
            };
            out.push(quote!(#hidden #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)] pub enum #name { #(#variants,)* }));
        }
        for i in 0..self.cx.named_unions.len() {
            let Ok(vs) = self.enum_variants(i) else {
                continue;
            };
            if self.cx.rust_types.contains_key(&self.cx.named_unions[i].0) {
                continue;
            }
            let name = Ident::new(
                &self.cx.named_unions[i].0,
                self.src.binder(&self.cx.named_unions[i].0),
            );
            let plain = vs.iter().all(|v| self.plain(&v.1));
            let derive = if plain {
                quote!(#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)])
            } else {
                quote!(#[derive(Clone, Debug, PartialEq)])
            };
            let variants: Vec<_> = vs
                .iter()
                .map(|(v, r)| {
                    let t = self.ty(r);
                    quote!(#v(#t))
                })
                .collect();
            out.push(quote!(#derive pub enum #name { #(#variants,)* }));
        }
        Ok(quote!(#(#out)*))
    }
}

/// Generate the Rust items for a compiled unit.
pub fn generate(c: &mut Compiled) -> Result<TokenStream, Diag> {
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
    let mut g = Gen {
        cx: &mut c.cx,
        helpers: vec![],
        same_fns: BTreeMap::new(),
        id_fns: BTreeMap::new(),
        tpl_done: BTreeSet::new(),
        clauses: BTreeMap::new(),
        guards_seen: BTreeMap::new(),
        clause_lets: vec![],
        src_reprs: BTreeMap::new(),
        emitted: BTreeSet::new(),
        span: Span::call_site(),
        uid,
        src: nav::SourceSpans::default(),
        stores: BTreeMap::new(),
        alt_bind: vec![],
    };
    let mut items = Vec::new();
    if let Some(b) = &c.book {
        g.stores = book::infos(b);
        // what got no Rust item, and why: readable in the expansion
        let notes: Vec<String> = b.notes.clone();
        if !notes.is_empty() {
            items.push(quote! {
                #[doc(hidden)]
                #[allow(non_snake_case)]
                pub mod __graph_notes {
                    #(#[doc = #notes])*
                    pub struct Notes;
                }
            });
        }
        for (sp, keys) in &b.output_spans {
            g.src.add_outputs(*sp, keys);
        }
        items.push(g.store_items(b)?);
    }
    for e in &exports {
        match e {
            Export::Const {
                rust_name,
                value,
                span,
            } => {
                let name = Ident::new(rust_name, *span);
                let allow = quote!(#[allow(non_upper_case_globals)]);
                g.span = *span;
                let item = match value {
                    Value::Num(n) => {
                        if !is_whole(n) {
                            return Err(Diag {
                                code: "E-EXPORT",
                                msg: "an exact number that is not whole has no Rust type".into(),
                                span: *span,
                            });
                        }
                        let d = range(Some(n.clone()), Some(n.clone()), true);
                        let Repr::Int(t) = diag(g.cx.repr_of(&d, *span))? else {
                            unreachable!()
                        };
                        let (ty, lit) = (g.ty(&Repr::Int(t)), int_lit(n, t));
                        quote!(#allow pub const #name: #ty = #lit;)
                    }
                    Value::F64(f) => quote!(#allow pub const #name: f64 = #f;),
                    Value::F32(f) => quote!(#allow pub const #name: f32 = #f;),
                    Value::Str(s) => {
                        let s: &str = s;
                        quote!(#allow pub const #name: &str = #s;)
                    }
                    other => {
                        let b = g.cx.as_bool(other) == Some(true);
                        quote!(#allow pub const #name: bool = #b;)
                    }
                };
                items.push(item);
            }
            Export::Graph(ge) => items.push(g.graph(ge)?),
        }
    }
    // after the graphs: generating them may meet sets of values nobody named
    items.insert(0, g.type_decls()?);
    let helpers = std::mem::take(&mut g.helpers);
    let _ = std::mem::take(&mut g.emitted);
    c.exports = exports;
    let anchors = match &c.book {
        Some(b) => nav::book_anchors(b),
        None => quote!(),
    };
    Ok(quote! {
        #(#items)*
        const _: () = {
            #(#helpers)*
            #anchors
        };
    })
}

#[allow(dead_code)]
fn _unused(_: Rc<Desc>) {}

/// The run-time steps of a program's structs Rust runs that read no input: each would be the
/// same at every settle, so the compiler should have worked it out (the designer: "write the
/// Rust in such a way that it can const fold everything"). For tests; empty is right.
pub fn constant_steps(ts: TokenStream) -> Result<Vec<String>, Diag> {
    let c = graph_compiler::book::lower::compile_tokens(ts, None)?;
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
        Term::Port(_) | Term::Param(..) | Term::SourceGet(..) | Term::Sym(_) => true,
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
