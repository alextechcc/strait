//! Navigation anchors. Rust tooling resolves a token of the macro's input through the
//! identifier in the expansion that carries its span. The graph proper has dissolved the
//! program's names, so this emits a dead function that mirrors its scopes: every binder is
//! a `let` at its own span and every use is a read at the use's span. Go-to-definition,
//! find-references and rename then work inside `graph!`; a use of an `extern` item is a
//! reference to the Rust item itself, so it lands in Rust.

use graph_compiler::Compiled;
use graph_syntax::*;
use proc_macro2::{Ident, Span, TokenStream, TokenTree};
use quote::quote;
use std::collections::HashMap;

/// Where the source declares the things that get Rust names: generated fields, outputs and
/// enums are spanned there, so that a use in Rust goes to the declaration in the macro.
#[derive(Default)]
pub struct SourceSpans {
    fields: HashMap<(String, String), Span>,
    tags: HashMap<String, Span>,
    binders: HashMap<String, Span>,
    /// Keyed by the export's span: the output keys of the exported function, and its binder.
    outputs: HashMap<String, (HashMap<String, Span>, Span)>,
}

impl SourceSpans {
    pub fn field(&self, tag: &str, field: &str) -> Span {
        let at_tag = || self.tags.get(tag).copied().unwrap_or_else(Span::call_site);
        self.fields
            .get(&(tag.to_string(), field.to_string()))
            .copied()
            .unwrap_or_else(at_tag)
    }
    pub fn binder(&self, name: &str) -> Span {
        self.binders
            .get(name)
            .copied()
            .unwrap_or_else(Span::call_site)
    }
    /// Where the outputs of a struct Rust runs are written (the new pipeline).
    pub fn add_outputs(&mut self, export: Span, keys: &[(String, Span)]) {
        self.outputs.insert(
            format!("{export:?}"),
            (keys.iter().cloned().collect(), export),
        );
    }
    pub fn output(&self, export: Span, name: &str) -> Span {
        match self.outputs.get(&format!("{export:?}")) {
            Some((keys, binder)) => keys.get(name).copied().unwrap_or(*binder),
            None => export,
        }
    }
}

fn kw_entries(e: &Expr) -> Vec<(&str, Span)> {
    match &e.kind {
        // `(x = ..., y = ...)`: the parentheses are only grouping
        ExprKind::Comp { stmts, value } if stmts.is_empty() => kw_entries(value),
        ExprKind::Map { entries, .. } => entries
            .iter()
            .filter_map(|en| match en {
                Entry::Kw { key, span, .. } => Some((key.as_str(), *span)),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

/// The expression a function's body ends in.
fn result_expr(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Comp { value, .. } => result_expr(value),
        ExprKind::Pipeline(ops) => ops.last().map_or(e, result_expr),
        _ => e,
    }
}

pub fn source_spans(items: &[Item]) -> SourceSpans {
    let mut out = SourceSpans::default();
    let mut bodies: HashMap<&str, &Expr> = HashMap::new();
    for item in items {
        match item {
            Item::Tag(t) => {
                out.tags.insert(t.name.name.clone(), t.name.span);
                for (k, sp) in t.payload.iter().flat_map(kw_entries) {
                    out.fields.insert((t.name.name.clone(), k.to_string()), sp);
                }
            }
            Item::Stmt(s) => {
                for n in s.binder.names() {
                    out.binders.insert(n.name.clone(), n.span);
                }
                if let (Binder::Name(n), Some(last)) = (&s.binder, s.operands.last()) {
                    bodies.insert(&n.name, last);
                }
            }
            _ => {}
        }
    }
    for item in items {
        if let Item::Export { name, as_name, .. } = item {
            let sp = as_name.as_ref().map_or(name.span, |n| n.span);
            let keys = bodies
                .get(name.name.as_str())
                .map(|b| kw_entries(result_expr(b)))
                .unwrap_or_default();
            let keys = keys.into_iter().map(|(k, s)| (k.to_string(), s)).collect();
            out.outputs
                .insert(format!("{sp:?}"), (keys, out.binder(&name.name)));
        }
    }
    out
}

/// Prelude names that are a Rust type: a use shows that type and goes to it.
pub(crate) fn prelude_type(n: &str) -> Option<TokenStream> {
    Some(match n {
        "Float64" => quote!(f64),
        "Float32" => quote!(f32),
        "Bool" => quote!(bool),
        "Int8" => quote!(i8),
        "Int16" => quote!(i16),
        "Int32" => quote!(i32),
        "Int64" => quote!(i64),
        "UInt8" => quote!(u8),
        "UInt16" => quote!(u16),
        "UInt32" => quote!(u32),
        "UInt64" => quote!(u64),
        "Mismatch" => quote!(::graph_runtime::Mismatch),
        "Missing" => quote!(::graph_runtime::Missing),
        _ => return None,
    })
}

#[derive(Clone)]
enum Kind {
    Local,
    RustFn(TokenStream),
    RustTy(TokenStream),
}

struct Nav<'a> {
    scopes: Vec<HashMap<String, Kind>>,
    /// Tags whose payload is a map of named fields, with those fields.
    tag_fields: HashMap<String, Vec<String>>,
    is_prelude: &'a dyn Fn(&str) -> bool,
}

pub(crate) fn respan_last(path: &TokenStream, span: Span) -> TokenStream {
    let mut toks: Vec<TokenTree> = path.clone().into_iter().collect();
    if let Some(TokenTree::Ident(i)) = toks.last_mut() {
        i.set_span(span);
    }
    toks.into_iter().collect()
}

pub(crate) fn ident(name: &str, span: Span) -> Option<Ident> {
    // names that are not valid Rust identifiers have no anchor
    // nor names that Rust reads as its own patterns in a `let`
    if name == "_"
        || name == "self"
        || name == "Self"
        || name == "crate"
        || name == "super"
        || matches!(name, "None" | "Some" | "Ok" | "Err")
    {
        return None;
    }
    // plain where Rust allows it: a raw identifier is not found by find-references
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = std::panic::catch_unwind(|| Ident::new(name, span))
        .or_else(|_| std::panic::catch_unwind(|| Ident::new_raw(name, span)));
    std::panic::set_hook(prev);
    r.ok()
}

fn nav_struct(tag: &str) -> Ident {
    Ident::new(&format!("__Fields_{tag}"), Span::call_site())
}

impl Nav<'_> {
    fn find(&self, n: &str) -> Option<&Kind> {
        self.scopes.iter().rev().find_map(|s| s.get(n))
    }
    fn unbound(&self, n: &str) -> bool {
        self.find(n).is_none() && !(self.is_prelude)(n)
    }
    fn decl(&mut self, n: &str, span: Span, out: &mut Vec<TokenStream>) {
        self.scopes
            .last_mut()
            .unwrap()
            .insert(n.to_string(), Kind::Local);
        if let Some(i) = ident(n, span) {
            out.push(quote!(let #i = ();));
        }
    }
    fn usage(&self, n: &str, span: Span, out: &mut Vec<TokenStream>) {
        match self.find(n) {
            Some(Kind::Local) => {
                if let Some(i) = ident(n, span) {
                    out.push(quote!(let _ = &#i;));
                }
            }
            Some(Kind::RustFn(p)) => {
                let p = respan_last(p, span);
                out.push(quote!(let _ = &#p;));
            }
            Some(Kind::RustTy(p)) => {
                let p = respan_last(p, span);
                out.push(quote!(let _: ::core::option::Option<#p> = ::core::option::Option::None;));
            }
            None => {
                if let Some(p) = prelude_type(n).filter(|_| (self.is_prelude)(n)) {
                    let p = respan_last(&p, span);
                    out.push(
                        quote!(let _: ::core::option::Option<#p> = ::core::option::Option::None;),
                    );
                }
            }
        }
    }
    /// A keyword at `span` names the field `field` of the tag.
    fn field(&self, tag: &str, field: &str, span: Span, out: &mut Vec<TokenStream>) {
        if self
            .tag_fields
            .get(tag)
            .is_some_and(|fs| fs.iter().any(|f| f == field))
        {
            if let Some(f) = ident(field, span) {
                let s = nav_struct(tag);
                out.push(quote!(let _ = |__x: &#s| { let _ = &__x.#f; };));
            }
        }
    }

    fn head_params(&self, head: &Expr) -> Vec<(String, Span)> {
        let one = |e: &Expr| match &e.kind {
            ExprKind::Name(n) if self.unbound(n) => Some((n.clone(), e.span)),
            ExprKind::Ascribe(x, _) => match &x.kind {
                ExprKind::Name(n) if self.unbound(n) => Some((n.clone(), x.span)),
                _ => None,
            },
            _ => None,
        };
        let mut head = head;
        let mut listed = false;
        while let ExprKind::Comp { stmts, value } = &head.kind {
            if !stmts.is_empty() {
                break;
            }
            head = value;
            listed = true;
        }
        // names listed in parentheses are inputs whatever else has those names
        if listed {
            let named = |e: &Expr| match &e.kind {
                ExprKind::Name(n) => Some((n.clone(), e.span)),
                ExprKind::Ascribe(x, _) => match &x.kind {
                    ExprKind::Name(n) => Some((n.clone(), x.span)),
                    _ => None,
                },
                _ => None,
            };
            let all: Option<Vec<(String, Span)>> = match &head.kind {
                ExprKind::Vector { elems, rest: None } => elems.iter().map(named).collect(),
                _ => named(head).map(|n| vec![n]),
            };
            if let Some(ps) = all {
                return ps;
            }
        }
        match &head.kind {
            ExprKind::Name(_) | ExprKind::Ascribe(..) => one(head).into_iter().collect(),
            ExprKind::Vector { elems, rest: None } => elems.iter().filter_map(one).collect(),
            ExprKind::Map {
                entries,
                rest: None,
            } => entries
                .iter()
                .filter_map(|e| match e {
                    Entry::Typed { name, .. } if self.unbound(&name.name) => {
                        Some((name.name.clone(), name.span))
                    }
                    _ => None,
                })
                .collect(),
            _ => vec![],
        }
    }

    /// A pipeline: if its head introduces inputs they are bound for the later steps.
    fn pipeline(&mut self, ops: &[Expr], out: &mut Vec<TokenStream>) {
        let params = self.head_params(&ops[0]);
        if params.is_empty() {
            ops.iter().for_each(|o| self.expr(o, out));
            return;
        }
        let mut inner = Vec::new();
        self.scopes.push(HashMap::new());
        for (n, s) in &params {
            self.decl(n, *s, &mut inner);
        }
        ops.iter().for_each(|o| self.expr(o, &mut inner));
        self.scopes.pop();
        out.push(quote!({ #(#inner)* }));
    }

    fn stmts(&mut self, stmts: &[std::rc::Rc<Stmt>], out: &mut Vec<TokenStream>) {
        for s in stmts {
            for n in s.binder.names() {
                self.decl(&n.name, n.span, out);
            }
        }
        for s in stmts {
            self.pipeline(&s.operands, out);
        }
    }

    fn pat(&mut self, p: &Pat, out: &mut Vec<TokenStream>) {
        match &p.kind {
            PatKind::Name(n) => {
                if self.unbound(n) {
                    self.decl(n, p.span, out)
                } else {
                    self.usage(n, p.span, out)
                }
            }
            PatKind::TagApp(n, inner) => {
                self.usage(&n.name, n.span, out);
                if let PatKind::Map(es) = &inner.kind {
                    for e in es {
                        if let MapPatEntry::Kw(k, _, sp) = e {
                            self.field(&n.name, k, *sp, out)
                        }
                    }
                }
                self.pat(inner, out)
            }
            PatKind::Same(e) | PatKind::Lit(e) => self.expr(e, out),
            PatKind::Vec { elems, rest } => {
                elems.iter().for_each(|e| self.pat(e, out));
                if let Some(Some(r)) = rest {
                    self.decl(&r.name, r.span, out)
                }
            }
            PatKind::Map(es) => {
                for e in es {
                    match e {
                        MapPatEntry::Kw(_, p, _) => self.pat(p, out),
                        MapPatEntry::Typed(n, t) => {
                            self.expr(t, out);
                            self.decl(&n.name, n.span, out)
                        }
                    }
                }
            }
            PatKind::Typed(inner, t) => {
                self.expr(t, out);
                self.pat(inner, out)
            }
            PatKind::Wild => {}
        }
    }

    fn expr(&mut self, e: &Expr, out: &mut Vec<TokenStream>) {
        match &e.kind {
            ExprKind::Name(n) => self.usage(n, e.span, out),
            ExprKind::Vector { elems, rest } => {
                elems.iter().for_each(|x| self.expr(x, out));
                rest.iter().for_each(|x| self.expr(x, out));
            }
            ExprKind::Map { entries, rest } => {
                for en in entries {
                    match en {
                        Entry::Kw { value, .. } => self.expr(value, out),
                        Entry::Typed { name, ty } => {
                            self.usage(&name.name, name.span, out);
                            self.expr(ty, out)
                        }
                        Entry::Computed { key, value } => {
                            self.expr(key, out);
                            self.expr(value, out)
                        }
                    }
                }
                rest.iter().for_each(|x| self.expr(x, out));
            }
            ExprKind::Comp { stmts, value } => {
                let mut inner = Vec::new();
                self.scopes.push(HashMap::new());
                self.stmts(stmts, &mut inner);
                self.expr(value, &mut inner);
                self.scopes.pop();
                out.push(quote!({ #(#inner)* }));
            }
            ExprKind::Cases(arms) => {
                for a in arms.iter() {
                    let mut inner = Vec::new();
                    self.scopes.push(HashMap::new());
                    self.pat(&a.pat, &mut inner);
                    a.guard.iter().for_each(|g| self.expr(g, &mut inner));
                    self.expr(&a.body, &mut inner);
                    self.scopes.pop();
                    out.push(quote!({ #(#inner)* }));
                }
            }
            ExprKind::Pipeline(ops) => self.pipeline(ops, out),
            ExprKind::If(a, b, c) => [a, b, c].into_iter().for_each(|x| self.expr(x, out)),
            ExprKind::Unary(_, a)
            | ExprKind::Question(a)
            | ExprKind::Bang(a)
            | ExprKind::Singleton(a) => self.expr(a, out),
            ExprKind::Binary(_, a, b)
            | ExprKind::Ascribe(a, b)
            | ExprKind::FnType(a, b)
            | ExprKind::Where(a, b) => {
                self.expr(a, out);
                self.expr(b, out)
            }
            ExprKind::Call(f, args) => {
                // a tag applied to a map literal: the keys are the tag's fields
                if let (ExprKind::Name(t), [arg]) = (&f.kind, args.as_slice()) {
                    for (k, sp) in kw_entries(arg) {
                        self.field(t, k, sp, out)
                    }
                }
                self.expr(f, out);
                args.iter().for_each(|x| self.expr(x, out))
            }
            _ => {}
        }
    }
}

pub fn anchors(c: &Compiled, emitted: &std::collections::BTreeSet<String>) -> TokenStream {
    let prelude = c.unit_env.parent.clone();
    let is_prelude = |n: &str| prelude.as_ref().is_some_and(|p| c.cx.is_bound(n, p));
    let mut nav = Nav {
        scopes: vec![HashMap::new()],
        tag_fields: HashMap::new(),
        is_prelude: &is_prelude,
    };
    let mut out = Vec::new();
    // one hidden struct per tag with named fields, each field at the keyword declaring it
    for item in &c.items {
        if let Item::Tag(t) = item {
            let fields = t
                .payload
                .iter()
                .flat_map(kw_entries)
                .filter_map(|(k, sp)| ident(k, sp).map(|i| (k.to_string(), i)))
                .collect::<Vec<_>>();
            if !fields.is_empty() {
                let (s, ids) = (nav_struct(&t.name.name), fields.iter().map(|f| &f.1));
                out.push(quote!(struct #s { #(#ids: (),)* }));
                nav.tag_fields.insert(
                    t.name.name.clone(),
                    fields.into_iter().map(|f| f.0).collect(),
                );
            }
        }
    }
    for (span, tag, field) in &c.cx.nav_fields {
        nav.field(tag, field, *span, &mut out);
    }
    let mut stmts = Vec::new();
    for item in &c.items {
        match item {
            Item::Tag(t) => {
                // a tag with a generated Rust type refers to that type; the others are local
                if emitted.contains(&t.name.name) {
                    let p: TokenStream = match c.cx.rust_types.get(&t.name.name) {
                        Some(p) => p.clone(),
                        None => TokenTree::Ident(Ident::new(&t.name.name, t.name.span)).into(),
                    };
                    nav.scopes[0].insert(t.name.name.clone(), Kind::RustTy(p));
                } else {
                    nav.decl(&t.name.name, t.name.span, &mut out)
                }
            }
            Item::ExternType { name, path } => {
                let p = path
                    .clone()
                    .unwrap_or_else(|| TokenTree::Ident(Ident::new(&name.name, name.span)).into());
                out.push({
                    let q = respan_last(&p, name.span);
                    quote!(let _: ::core::option::Option<#q> = ::core::option::Option::None;)
                });
                nav.scopes[0].insert(name.name.clone(), Kind::RustTy(p));
            }
            Item::ExternFn { name, path, .. } => {
                let p = path
                    .clone()
                    .unwrap_or_else(|| TokenTree::Ident(Ident::new(&name.name, name.span)).into());
                out.push({
                    let q = respan_last(&p, name.span);
                    quote!(let _ = &#q;)
                });
                nav.scopes[0].insert(name.name.clone(), Kind::RustFn(p));
            }
            Item::Stmt(s) => stmts.push(s.clone()),
            _ => {}
        }
    }
    nav.stmts(&stmts, &mut out);
    for item in &c.items {
        match item {
            Item::Tag(t) => {
                t.payload
                    .iter()
                    .chain(t.impls.iter())
                    .for_each(|e| nav.expr(e, &mut out));
            }
            Item::ExternFn { ty, .. } => nav.expr(ty, &mut out),
            Item::Impl { ty, impls } => {
                nav.expr(ty, &mut out);
                nav.expr(impls, &mut out);
            }
            Item::Export { name, .. } => nav.usage(&name.name, name.span, &mut out),
            _ => {}
        }
    }
    quote! {
        #[allow(warnings, clippy::all)]
        fn __graph_navigation() {
            #(#out)*
        }
    }
}

/// Navigation for a program in the book's notation: filled in by `book_nav`.
pub fn book_anchors(b: &graph_compiler::book::lower::BookItems) -> TokenStream {
    crate::book::nav(b)
}
