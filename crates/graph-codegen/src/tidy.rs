//! The expansion read back as Rust and written as a person writes it: parentheses only where
//! precedence needs them (syn's printer puts back exactly those), a literal beside a typed
//! operand without its suffix and in Rust's spelling (`2.0`, `0.000_807_355_957_031_25`),
//! a comparison with its literal on the right, no borrow a method call or a format argument
//! makes anyway, and format arguments that are plain names written in the text.
//!
//! What does not read back as Rust (it always should) is left as it was.

use proc_macro2::{Span, TokenStream};
use quote::{quote, ToTokens};
use syn::punctuated::Punctuated;
use syn::visit_mut::{self, VisitMut};
use syn::{BinOp, Expr, ExprLit, Lit, Token, UnOp};

thread_local! {
    /// (round 5) The names the program exports: their items are kept whatever names them.
    pub(crate) static ROOTS: std::cell::RefCell<std::collections::BTreeSet<String>> = Default::default();
    /// The `fn`s written where they are called when they are one expression called once
    /// (`inline_small_fns`): a struct's conditions the generator cannot name.
    static IN_PLACE: std::cell::RefCell<std::collections::BTreeSet<String>> = Default::default();
    /// Whether a step read once is written where it is read (`postlude.inlining`'s `once`):
    /// in `Debug` every step keeps its own `fn`.
    pub(crate) static INLINING: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub(crate) fn tidy(ts: TokenStream, in_place: &std::collections::BTreeSet<String>) -> TokenStream {
    IN_PLACE.with(|s| *s.borrow_mut() = in_place.clone());
    // (a program's name that is a keyword, `type`, raw first: else it does not read as Rust
    // and nothing is tidied)
    let out = tidy_file(crate::post::raw_program_keywords(ts));
    IN_PLACE.with(|s| s.borrow_mut().clear());
    out
}

fn tidy_file(ts: TokenStream) -> TokenStream {
    let mut f = match syn::parse2::<syn::File>(ts.clone()) {
        Ok(f) => f,
        Err(e) => {
            if std::env::var_os("TIDY_DEBUG").is_some() {
                eprintln!("TIDY: not Rust: {e}");
            }
            return ts;
        }
    };
    // (round 5) the types something of the expansion names, before it is tidied: only one of
    // them, named by nothing once tidied, is dropped (a type nothing names, `…Parts` of a
    // store Rust implements, is there for Rust code outside to name)
    let named_before = named_types(&f.items);
    Locals.visit_file_mut(&mut f);
    Tidy.visit_file_mut(&mut f);
    // (the items outside every struct's module: a set's test is written where it is made)
    slice_params(&mut f.items);
    params_named_as_given(&mut f.items);
    let inlining = INLINING.with(|i| i.get());
    if inlining {
        inline_assoc_once(&mut f.items);
    }
    for it in f.items.iter_mut() {
        if let syn::Item::Impl(im) = it {
            Tidy.visit_item_impl_mut(im);
        }
    }
    for _ in 0..if inlining { 4 } else { 0 } {
        if !inline_small_fns(&mut f.items) {
            break;
        }
        for it in f.items.iter_mut() {
            Tidy.visit_item_mut(it);
        }
    }
    drop_unused_methods(&mut f.items);
    // `fn`s that say the same written once, in every module
    let keep = ROOTS.with(|r| r.borrow().clone());
    crate::post::share_fns(&mut f.items, &keep, true);
    drop_unnamed_types(&mut f.items, &named_before);
    SaidTypes.visit_file_mut(&mut f);
    Lossless.visit_file_mut(&mut f);
    AndInOr.visit_file_mut(&mut f);
    Blocks.visit_file_mut(&mut f);
    f.into_token_stream()
}

/// (round 5) A `struct` or `enum` nothing names (but its own `impl`s), that the program does
/// not export by name, is not written: no value Rust reads or gives is in it (a step's
/// `enum` the work no longer builds once it matches the value where it is made). Then those
/// only it named, and so on.
/// The `struct`s and `enum`s of these items that another item (not their own `impl`s) names.
fn named_types(items: &[syn::Item]) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut cands = Vec::new();
    type_candidates(items, &mut cands);
    let mut enums = std::collections::BTreeSet::new();
    all_enum_names(items, &mut enums);
    for n in cands {
        let mut u = std::collections::BTreeSet::new();
        uses_but(items, &n, &enums, &mut u);
        if u.contains(&n) {
            out.insert(n);
        }
    }
    out
}

fn type_name(it: &syn::Item) -> Option<String> {
    match it {
        syn::Item::Struct(s) => Some(s.ident.to_string()),
        syn::Item::Enum(e) => Some(e.ident.to_string()),
        _ => None,
    }
}

fn impl_of(it: &syn::Item) -> Option<String> {
    match it {
        syn::Item::Impl(im) => match &*im.self_ty {
            syn::Type::Path(tp) if tp.qself.is_none() => tp.path.get_ident().map(|i| i.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn all_enum_names(items: &[syn::Item], enums: &mut std::collections::BTreeSet<String>) {
    for it in items {
        if let syn::Item::Mod(m) = it {
            if let Some((_, inner)) = &m.content {
                all_enum_names(inner, enums);
                continue;
            }
        }
        crate::enum_names(it.to_token_stream(), enums);
    }
}

/// The names used by each item but a type's own definition and `impl`s (and what only Rust
/// tooling reads).
fn uses_but(items: &[syn::Item], name: &str, enums: &std::collections::BTreeSet<String>, out: &mut std::collections::BTreeSet<String>) {
    for it in items {
        if let syn::Item::Mod(m) = it {
            if let Some((_, inner)) = &m.content {
                uses_but(inner, name, enums, out);
                continue;
            }
        }
        if type_name(it).as_deref() == Some(name) || impl_of(it).as_deref() == Some(name) {
            continue;
        }
        if matches!(it, syn::Item::Const(c) if c.ident == "_") {
            continue;
        }
        crate::item_uses(it.to_token_stream(), enums, out);
    }
}

fn type_candidates(items: &[syn::Item], out: &mut Vec<String>) {
    for it in items {
        if let syn::Item::Mod(m) = it {
            if let Some((_, inner)) = &m.content {
                type_candidates(inner, out);
            }
        }
        if let Some(n) = type_name(it) {
            out.push(n);
        }
    }
}

fn drop_unnamed_types(items: &mut Vec<syn::Item>, named_before: &std::collections::BTreeSet<String>) {
    let roots = ROOTS.with(|r| r.borrow().clone());
    // (only where the generator says what the program exports: else every type may be API)
    if roots.is_empty() {
        return;
    }
    loop {
        let mut enums = std::collections::BTreeSet::new();
        all_enum_names(items, &mut enums);
        let mut cands = Vec::new();
        type_candidates(items, &mut cands);
        let dead: Vec<String> = cands
            .into_iter()
            .filter(|n| !roots.contains(n) && named_before.contains(n))
            .filter(|n| {
                let mut u = std::collections::BTreeSet::new();
                uses_but(items, n, &enums, &mut u);
                !u.contains(n)
            })
            .collect();
        if dead.is_empty() {
            return;
        }
        fn remove(items: &mut Vec<syn::Item>, dead: &[String]) {
            items.retain(|it| {
                !type_name(it).is_some_and(|n| dead.contains(&n)) && !impl_of(it).is_some_and(|n| dead.contains(&n))
            });
            for it in items.iter_mut() {
                if let syn::Item::Mod(m) = it {
                    if let Some((_, inner)) = &mut m.content {
                        remove(inner, dead);
                    }
                }
            }
        }
        remove(items, &dead);
    }
}

/// The expansion's own locals (`__v`, `__x`, `__found0`) named as a person names them: a
/// value that becomes a field is named as the field (`let side = side(…); self.side =
/// side;`), any other by what it is (`x`, `found`, `entry`), with a number only where two
/// would clash.
struct Locals;

/// What a local of the expansion is called, by its name less `__` and any number.
fn plain_local(stem: &str) -> &str {
    match stem {
        "v" => "value",
        "m" => "map",
        "e" => "entry",
        "k" => "key",
        "p" => "pair",
        "coll" => "items",
        "reaches" => "reached",
        "it" => "pairs",
        s => s,
    }
}

/// Each identifier in these tokens, with what comes just before it (a `.`: a field or a
/// method, not a local).
pub(crate) fn idents_in(ts: TokenStream, out: &mut std::collections::BTreeSet<String>, free: bool) {
    use proc_macro2::TokenTree;
    let mut prev_dot = false;
    for t in ts {
        match t {
            TokenTree::Ident(i) => {
                if !(free && prev_dot) {
                    out.insert(i.to_string());
                }
                prev_dot = false;
            }
            TokenTree::Group(g) => {
                idents_in(g.stream(), out, free);
                prev_dot = false;
            }
            TokenTree::Punct(p) => prev_dot = p.as_char() == '.',
            TokenTree::Literal(_) => prev_dot = false,
        }
    }
}

/// These tokens with one identifier renamed (and inside format texts, `{name}`).
fn rename(ts: TokenStream, from: &str, to: &str) -> TokenStream {
    use proc_macro2::TokenTree;
    ts.into_iter()
        .map(|t| match t {
            TokenTree::Ident(i) if i == from => {
                TokenTree::Ident(proc_macro2::Ident::new(to, i.span()))
            }
            TokenTree::Group(g) => {
                let mut n = proc_macro2::Group::new(g.delimiter(), rename(g.stream(), from, to));
                n.set_span(g.span());
                TokenTree::Group(n)
            }
            t => t,
        })
        .collect()
}

/// The field a local is put in (`self.f = name;`), if it is.
fn stored_as(ts: &TokenStream, name: &str) -> Option<String> {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    for i in 0..v.len() {
        if let TokenTree::Group(g) = &v[i] {
            if let Some(f) = stored_as(&g.stream(), name) {
                return Some(f);
            }
        }
        if let [TokenTree::Ident(s), TokenTree::Punct(d), TokenTree::Ident(f), TokenTree::Punct(e), TokenTree::Ident(n), ..] =
            &v[i..]
        {
            if s == "self"
                && d.as_char() == '.'
                && e.as_char() == '='
                && e.spacing() == proc_macro2::Spacing::Alone
                && n == name
                && !f.to_string().starts_with("__")
            {
                return Some(f.to_string());
            }
        }
    }
    None
}

/// The name a `let` binds, when it is one name of the expansion's own (`__…`).
fn own_let(s: &syn::Stmt) -> Option<String> {
    let syn::Stmt::Local(l) = s else { return None };
    let pat = match &l.pat {
        syn::Pat::Type(t) => &*t.pat,
        p => p,
    };
    match pat {
        syn::Pat::Ident(pi) if pi.ident.to_string().starts_with("__") && pi.subpat.is_none() => {
            Some(pi.ident.to_string())
        }
        _ => None,
    }
}

fn reparse_stmts(ts: TokenStream) -> Option<Vec<syn::Stmt>> {
    syn::parse2::<syn::Block>(quote!({ #ts }))
        .ok()
        .map(|b| b.stmts)
}

impl Locals {
    /// A `let` of the expansion's own that becomes a field takes the field's name, from the
    /// `let` to the end of its block (or to the next `let` of the same name).
    fn by_field(b: &mut syn::Block) {
        let mut k = 0;
        while k < b.stmts.len() {
            let Some(n) = own_let(&b.stmts[k]) else {
                k += 1;
                continue;
            };
            let end = (k + 1..b.stmts.len())
                .find(|j| own_let(&b.stmts[*j]).as_deref() == Some(n.as_str()))
                .unwrap_or(b.stmts.len());
            let scope: TokenStream = b.stmts[k + 1..end]
                .iter()
                .map(|s| s.to_token_stream())
                .collect();
            let Some(f) = stored_as(&scope, &n) else {
                k += 1;
                continue;
            };
            // not a name the rest of the block reads (a field `self.f` is not one)
            let mut free = std::collections::BTreeSet::new();
            let rest: TokenStream = b.stmts[k + 1..]
                .iter()
                .map(|s| s.to_token_stream())
                .collect();
            idents_in(rest, &mut free, true);
            if free.contains(&f) {
                k += 1;
                continue;
            }
            let ts: TokenStream = b.stmts[k..end]
                .iter()
                .map(|s| s.to_token_stream())
                .collect();
            let Some(new) = reparse_stmts(rename(ts, &n, &f)) else {
                k += 1;
                continue;
            };
            b.stmts.splice(k..end, new);
            k += 1;
        }
    }

    /// Every other name of the expansion's own in a `fn`: one plain name for each.
    fn plain(block: &mut syn::Block, sig: &syn::Signature) {
        let ts = block.to_token_stream();
        let mut all = std::collections::BTreeSet::new();
        idents_in(ts.clone(), &mut all, true);
        idents_in(sig.to_token_stream(), &mut all, true);
        // the names its patterns bind (not an item of the expansion that is `__`-named)
        struct Bound(std::collections::BTreeSet<String>);
        impl<'a> syn::visit::Visit<'a> for Bound {
            fn visit_pat_ident(&mut self, p: &'a syn::PatIdent) {
                self.0.insert(p.ident.to_string());
                syn::visit::visit_pat_ident(self, p);
            }
            fn visit_item(&mut self, _: &'a syn::Item) {}
        }
        let mut bound = Bound(Default::default());
        syn::visit::Visit::visit_block(&mut bound, block);
        let own: Vec<String> = bound
            .0
            .iter()
            .filter(|n| n.starts_with("__") && *n != "__look")
            .cloned()
            .collect();
        if own.is_empty() {
            return;
        }
        let mut ts = ts;
        for n in own {
            let stem = n
                .trim_start_matches('_')
                .trim_end_matches(|c: char| c.is_ascii_digit());
            let base = plain_local(stem).to_string();
            if base.is_empty() {
                continue;
            }
            let mut want = base.clone();
            let mut i = 2;
            while all.contains(&want) || crate::is_keyword_pub(&want) {
                want = format!("{base}{i}");
                i += 1;
            }
            all.insert(want.clone());
            ts = rename(ts, &n, &want);
        }
        if let Ok(b) = syn::parse2::<syn::Block>(ts) {
            *block = b;
        }
    }
}

/// `let x: T = f(…);` as `let x = f(…);` where the right side already says the type: a call
/// of one of the expansion's own `fn`s (not generic), or a cast.
fn drop_said_type(s: &mut syn::Stmt) {
    let syn::Stmt::Local(l) = s else { return };
    let syn::Pat::Type(pt) = &l.pat else { return };
    let Some(init) = &l.init else { return };
    if init.diverge.is_some() {
        return;
    }
    // (a whole number or float literal alone has no type of its own)
    fn typed(e: &Expr) -> bool {
        match e {
            Expr::Path(_)
            | Expr::Cast(_)
            | Expr::Field(_)
            | Expr::MethodCall(_)
            | Expr::Call(_) => true,
            Expr::Paren(p) => typed(&p.expr),
            Expr::Unary(u) => typed(&u.expr),
            Expr::Binary(b) => typed(&b.left) || typed(&b.right),
            _ => false,
        }
    }
    let said = match &*init.expr {
        Expr::Cast(_) => true,
        Expr::Binary(b) => match b.op {
            BinOp::Eq(_)
            | BinOp::Ne(_)
            | BinOp::Lt(_)
            | BinOp::Le(_)
            | BinOp::Gt(_)
            | BinOp::Ge(_)
            | BinOp::And(_)
            | BinOp::Or(_) => true,
            BinOp::Add(_) | BinOp::Sub(_) | BinOp::Mul(_) | BinOp::Div(_) | BinOp::Rem(_) => {
                typed(&b.left) || typed(&b.right)
            }
            _ => false,
        },
        Expr::MethodCall(m) => {
            !matches!(
                m.method.to_string().as_str(),
                "into"
                    | "collect"
                    | "parse"
                    | "sum"
                    | "product"
                    | "try_into"
                    | "default"
                    | "from"
                    | "cloned"
                    | "copied"
                    | "unwrap_or_default"
                    | "as_ref"
                    | "borrow"
                    | "as_mut"
            ) && !m.method.to_string().contains("into")
        }
        Expr::Call(c) => matches!(&*c.func, Expr::Path(p) if p.qself.is_none()
        && p.path.get_ident().is_some_and(|i| {
            let n = i.to_string();
            n.starts_with(|c: char| c.is_ascii_lowercase())
        })),
        _ => false,
    };
    if said {
        l.pat = (*pt.pat).clone();
    }
}

/// In a `fn` that is not `const`: `x as f64` as `f64::from(x)` where `x` is said to be of a
/// type that converts without loss (`….sum::<u32>()`), as clippy's `cast_lossless` asks.
struct Lossless;

/// The type an expression says it is, when it says so itself.
fn said_ty(e: &Expr) -> Option<String> {
    match e {
        Expr::Paren(p) => said_ty(&p.expr),
        Expr::MethodCall(m) => m.turbofish.as_ref().and_then(|t| match t.args.first() {
            Some(syn::GenericArgument::Type(syn::Type::Path(p))) if t.args.len() == 1 => {
                p.path.get_ident().map(|i| i.to_string())
            }
            _ => None,
        }),
        Expr::Cast(c) => match &*c.ty {
            syn::Type::Path(p) => p.path.get_ident().map(|i| i.to_string()),
            _ => None,
        },
        _ => None,
    }
}

impl VisitMut for Lossless {
    fn visit_item_fn_mut(&mut self, f: &mut syn::ItemFn) {
        if f.sig.constness.is_none() {
            visit_mut::visit_item_fn_mut(self, f);
        }
    }
    fn visit_impl_item_fn_mut(&mut self, f: &mut syn::ImplItemFn) {
        if f.sig.constness.is_none() {
            visit_mut::visit_impl_item_fn_mut(self, f);
        }
    }
    fn visit_expr_mut(&mut self, e: &mut Expr) {
        visit_mut::visit_expr_mut(self, e);
        let Expr::Cast(c) = e else { return };
        let syn::Type::Path(tp) = &*c.ty else { return };
        let Some(to) = tp.path.get_ident().map(|i| i.to_string()) else {
            return;
        };
        let Some(from) = said_ty(&c.expr) else { return };
        let lossless = match to.as_str() {
            "f64" => matches!(
                from.as_str(),
                "u8" | "u16" | "u32" | "i8" | "i16" | "i32" | "f32"
            ),
            "f32" => matches!(from.as_str(), "u8" | "u16" | "i8" | "i16"),
            _ => false,
        };
        if lossless {
            let (t, x) = (&c.ty, &c.expr);
            *e = syn::parse_quote!(#t::from(#x));
        }
    }
}

/// A `fn` whose body is one block is that block (`{ { … } }`), and a loop over a slice is
/// over the slice itself (`for x in items`, not `items.iter()`).
struct Blocks;

impl Blocks {
    fn flatten(b: &mut syn::Block) {
        if let [syn::Stmt::Expr(Expr::Block(inner), None)] = b.stmts.as_slice() {
            if !inner.attrs.is_empty() {
                return;
            }
            let mut inner = inner.block.clone();
            // a block left early with a value is the `fn` returning it
            if let Some(l) = &b.stmts.first().and_then(|s| match s {
                syn::Stmt::Expr(Expr::Block(x), None) => x.label.clone(),
                _ => None,
            }) {
                struct Returns<'a>(&'a syn::Lifetime);
                impl VisitMut for Returns<'_> {
                    fn visit_expr_mut(&mut self, e: &mut Expr) {
                        visit_mut::visit_expr_mut(self, e);
                        if let Expr::Break(br) = e {
                            if br.label.as_ref().is_some_and(|x| x.ident == self.0.ident) {
                                let v = br.expr.clone();
                                *e = match v {
                                    Some(v) => syn::parse_quote!(return #v),
                                    None => syn::parse_quote!(return),
                                };
                            }
                        }
                    }
                    fn visit_item_mut(&mut self, _: &mut syn::Item) {}
                    fn visit_expr_closure_mut(&mut self, _: &mut syn::ExprClosure) {}
                }
                Returns(&l.name).visit_block_mut(&mut inner);
            }
            b.stmts = inner.stmts;
        }
    }
}

impl VisitMut for Blocks {
    // (codegen loop 6) `Option::Some`, `Option::None` (and `::core::option::Option::…`) are
    // the prelude's `Some`, `None`, as a person writes them
    fn visit_path_mut(&mut self, p: &mut syn::Path) {
        visit_mut::visit_path_mut(self, p);
        let names: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
        let n = names.len();
        let prelude = n >= 2
            && matches!(names[n - 1].as_str(), "Some" | "None")
            && names[n - 2] == "Option"
            && (n == 2 || names[..n - 2] == ["core", "option"] || names[..n - 2] == ["std", "option"])
            && p.segments.iter().all(|s| s.arguments.is_none());
        if prelude {
            let last = p.segments.last().unwrap().clone();
            p.leading_colon = None;
            p.segments = std::iter::once(last).collect();
        }
    }

    // (codegen loop 6) an associated `const` likewise: `const MAXIMUM: i32 = 65535;`
    fn visit_impl_item_const_mut(&mut self, c: &mut syn::ImplItemConst) {
        visit_mut::visit_impl_item_const_mut(self, c);
        if let syn::Type::Path(tp) = &c.ty {
            if tp
                .path
                .get_ident()
                .is_some_and(|i| SCALARS.contains(&i.to_string().as_str()))
            {
                if let Some(l) = lit_mut(&mut c.expr) {
                    unsuffixed(l);
                }
            }
        }
    }

    fn visit_item_fn_mut(&mut self, f: &mut syn::ItemFn) {
        visit_mut::visit_item_fn_mut(self, f);
        Self::flatten(&mut f.block);
    }
    fn visit_impl_item_fn_mut(&mut self, f: &mut syn::ImplItemFn) {
        visit_mut::visit_impl_item_fn_mut(self, f);
        Self::flatten(&mut f.block);
    }
    fn visit_block_mut(&mut self, b: &mut syn::Block) {
        visit_mut::visit_block_mut(self, b);
        let mut slices: std::collections::BTreeSet<String> = Default::default();
        for st in &mut b.stmts {
            if let syn::Stmt::Local(l) = st {
                if let (syn::Pat::Ident(pi), Some(init)) = (&l.pat, &l.init) {
                    let slice = matches!(&*init.expr, Expr::MethodCall(m)
                        if m.method == "as_slice" && m.args.is_empty());
                    if slice {
                        slices.insert(pi.ident.to_string());
                    } else {
                        slices.remove(&pi.ident.to_string());
                    }
                }
                continue;
            }
            let syn::Stmt::Expr(Expr::ForLoop(fl), _) = st else {
                continue;
            };
            let Expr::MethodCall(m) = &*fl.expr else {
                continue;
            };
            let over_slice = m.method == "iter"
                && m.args.is_empty()
                && matches!(&*m.receiver, Expr::Path(p) if p.path.get_ident()
                    .is_some_and(|i| slices.contains(&i.to_string())));
            if over_slice {
                fl.expr = m.receiver.clone();
            }
        }
    }
}

/// `a || b && c` as `a || (b && c)`: what binds tighter, shown.
struct AndInOr;

impl VisitMut for AndInOr {
    fn visit_expr_mut(&mut self, e: &mut Expr) {
        visit_mut::visit_expr_mut(self, e);
        let Expr::Binary(b) = e else { return };
        if !matches!(b.op, BinOp::Or(_)) {
            return;
        }
        for side in [&mut b.left, &mut b.right] {
            if matches!(&**side, Expr::Binary(x) if matches!(x.op, BinOp::And(_))) {
                let inner = (**side).clone();
                **side = syn::parse_quote!((#inner));
            }
        }
    }
}

struct SaidTypes;

impl VisitMut for SaidTypes {
    fn visit_block_mut(&mut self, b: &mut syn::Block) {
        visit_mut::visit_block_mut(self, b);
        for s in &mut b.stmts {
            drop_said_type(s);
        }
    }
}

impl VisitMut for Locals {
    fn visit_block_mut(&mut self, b: &mut syn::Block) {
        visit_mut::visit_block_mut(self, b);
        Self::by_field(b);
    }

    fn visit_item_fn_mut(&mut self, f: &mut syn::ItemFn) {
        visit_mut::visit_item_fn_mut(self, f);
        Self::plain(&mut f.block, &f.sig);
    }

    fn visit_impl_item_fn_mut(&mut self, f: &mut syn::ImplItemFn) {
        visit_mut::visit_impl_item_fn_mut(self, f);
        Self::plain(&mut f.block, &f.sig);
    }
}

struct Tidy;

/// A literal, or a negated one: its literal.
fn lit_of(e: &Expr) -> Option<&Lit> {
    match e {
        Expr::Lit(ExprLit { lit, .. }) => Some(lit),
        Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => lit_of(&u.expr),
        _ => None,
    }
}

fn lit_mut(e: &mut Expr) -> Option<&mut Lit> {
    match e {
        Expr::Lit(ExprLit { lit, .. }) => Some(lit),
        Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => lit_mut(&mut u.expr),
        _ => None,
    }
}

/// Digits in groups of three, counted from the point, where a part is longer than five.
fn grouped(digits: &str, from_left: bool) -> String {
    if digits.len() <= 5 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return digits.to_string();
    }
    let b: Vec<char> = digits.chars().collect();
    let mut out = String::new();
    for (i, c) in b.iter().enumerate() {
        let k = if from_left { i } else { b.len() - i };
        if i > 0 && k % 3 == 0 {
            out.push('_');
        }
        out.push(*c);
    }
    out
}

/// A literal without its suffix (the operand beside it gives the type), as Rust spells it.
fn unsuffixed(l: &mut Lit) {
    match l {
        Lit::Float(f) if !f.suffix().is_empty() => {
            let d = f.base10_digits().to_string();
            if d.contains(['e', 'E']) {
                *f = syn::LitFloat::new(&d, f.span());
                return;
            }
            let (int, frac) = match d.split_once('.') {
                Some((i, f)) => (i.to_string(), f.to_string()),
                None => (d.clone(), "0".to_string()),
            };
            let text = format!("{}.{}", grouped(&int, false), grouped(&frac, true));
            *f = syn::LitFloat::new(&text, f.span());
        }
        Lit::Int(i) if matches!(i.suffix(), "f32" | "f64") => {
            let d = i.base10_digits().to_string();
            *l = Lit::Float(syn::LitFloat::new(
                &format!("{}.0", grouped(&d, false)),
                i.span(),
            ));
        }
        Lit::Int(i) if !i.suffix().is_empty() => {
            let d = i.base10_digits().to_string();
            *i = syn::LitInt::new(&grouped(&d, false), i.span());
        }
        Lit::Float(f) => {
            let d = f.base10_digits().to_string();
            if let Some((int, frac)) = d.split_once('.') {
                if !d.contains(['e', 'E']) && (int.len() > 5 || frac.len() > 5) {
                    let text = format!("{}.{}", grouped(int, false), grouped(frac, true));
                    *f = syn::LitFloat::new(&text, f.span());
                }
            }
        }
        _ => {}
    }
}

fn flipped(op: &BinOp) -> Option<BinOp> {
    let s = Span::call_site();
    Some(match op {
        BinOp::Lt(_) => BinOp::Gt(syn::token::Gt(s)),
        BinOp::Le(_) => BinOp::Ge(syn::token::Ge(s)),
        BinOp::Gt(_) => BinOp::Lt(syn::token::Lt(s)),
        BinOp::Ge(_) => BinOp::Le(syn::token::Le(s)),
        BinOp::Eq(_) | BinOp::Ne(_) => op.clone(),
        _ => return None,
    })
}

/// `(&x).m()` as `x.m()`, for a method that reads its receiver by reference (the
/// parentheses only hold the borrow).
fn unborrow_receiver(m: &mut syn::ExprMethodCall) {
    if !BORROWING.contains(&m.method.to_string().as_str()) {
        return;
    }
    let mut recv = &*m.receiver;
    while let Expr::Paren(p) = recv {
        recv = &p.expr;
    }
    if let Expr::Reference(r) = recv {
        // (`(&*x).m()` keeps its parentheses: `*x.m()` reads otherwise)
        if r.mutability.is_none() && !matches!(&*r.expr, Expr::Unary(_) | Expr::Cast(_) | Expr::Binary(_)) {
            m.receiver = r.expr.clone();
        }
    }
}

/// `….map(|x| e).map(|v| v as T)` as `….map(|x| (e) as T)`: a map that only widens what
/// the map before it gives is that map's last operation.
fn widened_map(m: &syn::ExprMethodCall) -> Option<Expr> {
    let ([Expr::Closure(outer)], Expr::MethodCall(inner)) = (m.args.iter().collect::<Vec<_>>().as_slice(), &*m.receiver) else {
        return None;
    };
    let [syn::Pat::Ident(v)] = outer.inputs.iter().collect::<Vec<_>>().as_slice() else { return None };
    let Expr::Cast(cast) = &*outer.body else { return None };
    if !matches!(&*cast.expr, Expr::Path(p) if p.path.is_ident(&v.ident)) || v.by_ref.is_some() {
        return None;
    }
    if inner.method != "map" || inner.args.len() != 1 || inner.turbofish.is_some() {
        return None;
    }
    let Some(Expr::Closure(first)) = inner.args.first() else { return None };
    if first.inputs.len() != 1 || !matches!(first.output, syn::ReturnType::Default) {
        return None;
    }
    let ty = &cast.ty;
    let body = &first.body;
    let mut fused = first.clone();
    fused.body = Box::new(syn::parse_quote!((#body) as #ty));
    let mut call = inner.clone();
    call.args = std::iter::once(Expr::Closure(fused)).collect();
    Some(Expr::MethodCall(call))
}

/// A float literal's value (`1.0`, `1f64`, `0.0f64`), not a whole number's.
fn float_lit(e: &Expr) -> Option<f64> {
    let mut e = e;
    while let Expr::Paren(p) = e {
        e = &p.expr;
    }
    match e {
        Expr::Lit(ExprLit { lit: Lit::Float(f), .. }) => f.base10_parse::<f64>().ok(),
        Expr::Lit(ExprLit { lit: Lit::Int(i), .. }) if matches!(i.suffix(), "f32" | "f64") => {
            i.base10_parse::<f64>().ok()
        }
        _ => None,
    }
}

fn is_comparison(op: &BinOp) -> bool {
    matches!(op, BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) | BinOp::Eq(_) | BinOp::Ne(_))
}

/// `x * 1.0`, `1.0 * x`, `x / 1.0` or `x - 0.0`: `x`, which they are for every float.
fn float_identity(b: &syn::ExprBinary) -> Option<Expr> {
    let one = |e: &Expr| float_lit(e) == Some(1.0);
    let zero = |e: &Expr| float_lit(e).is_some_and(|f| f == 0.0 && f.is_sign_positive());
    match b.op {
        BinOp::Mul(_) if one(&b.right) => Some((*b.left).clone()),
        BinOp::Mul(_) if one(&b.left) => Some((*b.right).clone()),
        BinOp::Div(_) if one(&b.right) => Some((*b.left).clone()),
        BinOp::Sub(_) if zero(&b.right) => Some((*b.left).clone()),
        _ => None,
    }
}

/// (codegen loop 6) `0 + x`, `x + 0` or `x - 0` with an integer `0` written bare: `x`, which
/// they are for every integer (no float: `0.0 + -0.0` is `0.0`).
fn int_identity(b: &syn::ExprBinary) -> Option<Expr> {
    let zero = |e: &Expr| matches!(e, Expr::Lit(ExprLit { lit: Lit::Int(l), .. }) if l.suffix().is_empty() && l.base10_digits() == "0");
    match b.op {
        BinOp::Add(_) if zero(&b.left) => Some((*b.right).clone()),
        BinOp::Add(_) | BinOp::Sub(_) if zero(&b.right) => Some((*b.left).clone()),
        _ => None,
    }
}

/// An operand whose zero's sign nothing sees (a comparison's): each `+ 0.0` in it goes, down
/// through sums, differences, products and a quotient's dividend (whose zeros change only
/// the sign of a zero), never into a divisor (`1.0 / -0.0` is `-inf`).
fn unsigned_zero(e: &mut Expr) {
    if let Expr::Paren(p) = e {
        let inner = (*p.expr).clone();
        *e = inner;
    }
    if let Expr::Binary(b) = e {
        let zero = |e: &Expr| float_lit(e).is_some_and(|f| f == 0.0);
        if matches!(b.op, BinOp::Add(_)) && zero(&b.right) {
            let x = (*b.left).clone();
            *e = x;
            return unsigned_zero(e);
        }
        if matches!(b.op, BinOp::Add(_)) && zero(&b.left) {
            let x = (*b.right).clone();
            *e = x;
            return unsigned_zero(e);
        }
        match b.op {
            BinOp::Add(_) | BinOp::Sub(_) | BinOp::Mul(_) => {
                unsigned_zero(&mut b.left);
                unsigned_zero(&mut b.right);
            }
            BinOp::Div(_) => unsigned_zero(&mut b.left),
            _ => {}
        }
    }
}

/// `match &x { E::V(l) => l, _ => unreachable!(…) }`: `x`, `E::V` (as text) and `l`.
fn alternative_read(e: &Expr) -> Option<(&Expr, String, String)> {
    let mut e = e;
    while let Expr::Paren(p) = e {
        e = &p.expr;
    }
    let Expr::Match(m) = e else { return None };
    let [a, b] = m.arms.as_slice() else { return None };
    let syn::Pat::TupleStruct(t) = &a.pat else { return None };
    let [syn::Pat::Ident(l)] = t.elems.iter().collect::<Vec<_>>().as_slice() else { return None };
    if a.guard.is_some() || !matches!(&*a.body, Expr::Path(p) if p.path.is_ident(&l.ident)) {
        return None;
    }
    if !matches!(&b.pat, syn::Pat::Wild(_)) || !matches!(&*b.body, Expr::Macro(mc) if mc.mac.path.is_ident("unreachable")) {
        return None;
    }
    let (x, _) = scrutinee(&m.expr);
    Some((x, t.path.to_token_stream().to_string(), l.ident.to_string()))
}

/// An arm `E::V(c)` with no guard: `E::V` (as text) and `c`.
fn arm_binding(a: &syn::Arm) -> Option<(String, syn::Ident)> {
    let syn::Pat::TupleStruct(t) = &a.pat else { return None };
    let [syn::Pat::Ident(c)] = t.elems.iter().collect::<Vec<_>>().as_slice() else { return None };
    if a.guard.is_some() || c.subpat.is_some() {
        return None;
    }
    Some((t.path.to_token_stream().to_string(), c.ident.clone()))
}

/// The reads of `x` as the alternative `E::V` again, in the arm that binds it, as its binding.
struct ArmReads<'a> {
    of: &'a str,
    path: &'a str,
    bind: &'a syn::Ident,
}

impl VisitMut for ArmReads<'_> {
    fn visit_expr_mut(&mut self, e: &mut Expr) {
        if let Some((x, path, _)) = alternative_read(e) {
            if x.to_token_stream().to_string() == self.of && path == self.path {
                let b = self.bind;
                *e = syn::parse_quote!(#b);
                return;
            }
        }
        visit_mut::visit_expr_mut(self, e);
    }
}

/// `if matches!(x, P) { a } else { b }` with `a` and `b` each an `if`, `P` binding nothing:
/// `match x { P => a, _ => b }` (`x` without a copy made to be matched).
fn alternative_if(i: &syn::ExprIf) -> Option<Expr> {
    let Expr::Macro(m) = &*i.cond else { return None };
    if !m.mac.path.is_ident("matches") {
        return None;
    }
    let (x, pat) = m
        .mac
        .parse_body_with(|input: syn::parse::ParseStream| {
            let e: Expr = input.parse()?;
            let _: Token![,] = input.parse()?;
            let p = syn::Pat::parse_multi_with_leading_vert(input)?;
            let _: Option<Token![,]> = input.parse()?;
            Ok((e, p))
        })
        .ok()?;
    if !matches!(pat, syn::Pat::Path(_)) {
        return None;
    }
    let x = match &x {
        Expr::MethodCall(c) if c.method == "clone" && c.args.is_empty() && is_place(&c.receiver) => (*c.receiver).clone(),
        x if is_place(x) => x.clone(),
        _ => return None,
    };
    let (_, els) = i.else_branch.as_ref()?;
    let a = Expr::Block(syn::ExprBlock { attrs: vec![], label: None, block: i.then_branch.clone() });
    let is_if = |e: &Expr| {
        let mut e = e;
        while let Expr::Block(b) = e {
            match b.block.stmts.as_slice() {
                [syn::Stmt::Expr(inner, None)] => e = inner,
                _ => return false,
            }
        }
        matches!(e, Expr::If(_))
    };
    if !(is_if(&a) && is_if(els)) {
        return None;
    }
    Some(syn::parse_quote!(match #x { #pat => #a, _ => #els }))
}

/// `matches!(xs.len() as T, 0..=n)`: `xs.len() <= n`.
fn length_at_most(m: &syn::Macro) -> Option<Expr> {
    let (x, pat) = m
        .parse_body_with(|input: syn::parse::ParseStream| {
            let e: Expr = input.parse()?;
            let _: Token![,] = input.parse()?;
            let p = syn::Pat::parse_multi_with_leading_vert(input)?;
            let _: Option<Token![,]> = input.parse()?;
            Ok((e, p))
        })
        .ok()?;
    let mut len = &x;
    while let Expr::Cast(c) = len {
        len = &c.expr;
    }
    if !matches!(len, Expr::MethodCall(m) if m.method == "len" && m.args.is_empty()) {
        return None;
    }
    let syn::Pat::Range(r) = pat else { return None };
    if !matches!(r.limits, syn::RangeLimits::Closed(_)) {
        return None;
    }
    let lo = r.start.as_deref().and_then(lit_of);
    let hi = r.end.as_deref()?;
    if !matches!(lo, Some(Lit::Int(l)) if l.base10_digits() == "0") || !matches!(lit_of(hi), Some(Lit::Int(_))) {
        return None;
    }
    let len = len.clone();
    let Lit::Int(h) = lit_of(hi)? else { return None };
    let h = syn::LitInt::new(h.base10_digits(), h.span());
    Some(syn::parse_quote!(#len <= #h))
}

/// The list a walk starts from (`xs` of `xs.iter()….sum()`), as text.
fn walked(e: &Expr) -> Option<String> {
    let mut e = e;
    loop {
        match e {
            Expr::MethodCall(m) if m.method == "iter" && m.args.is_empty() => {
                return Some(m.receiver.to_token_stream().to_string());
            }
            Expr::MethodCall(m) if matches!(m.method.to_string().as_str(), "map" | "copied" | "cloned" | "filter") => e = &m.receiver,
            Expr::Paren(p) => e = &p.expr,
            _ => return None,
        }
    }
}

/// `if xs.len() <= 0 { 0 } else { xs.iter()….sum() }` (or `== 0`, `is_empty()`): the sum.
fn empty_or_sum(i: &syn::ExprIf) -> Option<Expr> {
    let (_, els) = i.else_branch.as_ref()?;
    let one = |b: &syn::Block| -> Option<Expr> {
        match b.stmts.as_slice() {
            [syn::Stmt::Expr(e, None)] => Some(e.clone()),
            _ => None,
        }
    };
    let zero = one(&i.then_branch)?;
    if !matches!(lit_of(&zero), Some(Lit::Int(l)) if l.base10_digits() == "0") {
        return None;
    }
    let sum = match &**els {
        Expr::Block(b) => one(&b.block)?,
        _ => return None,
    };
    let Expr::MethodCall(m) = &sum else { return None };
    if m.method != "sum" || !m.args.is_empty() {
        return None;
    }
    let xs = walked(&m.receiver)?;
    // the test: the list is empty
    let mut c = &*i.cond;
    while let Expr::Paren(p) = c {
        c = &p.expr;
    }
    let len_of = |e: &Expr| -> Option<String> {
        let mut e = e;
        loop {
            match e {
                Expr::Cast(c) => e = &c.expr,
                Expr::Paren(p) => e = &p.expr,
                Expr::MethodCall(m) if m.method == "len" && m.args.is_empty() => {
                    return Some(m.receiver.to_token_stream().to_string())
                }
                _ => return None,
            }
        }
    };
    let tested = match c {
        Expr::Binary(b) if matches!(b.op, BinOp::Le(_) | BinOp::Eq(_)) && matches!(lit_of(&b.right), Some(Lit::Int(l)) if l.base10_digits() == "0") => len_of(&b.left)?,
        Expr::MethodCall(m) if m.method == "is_empty" && m.args.is_empty() => m.receiver.to_token_stream().to_string(),
        _ => return None,
    };
    (tested == xs).then_some(sum)
}

/// `….collect::<C>().iter().map(|v| f(*v))`: `….map(|v| f(v))`, when `v` is only read as
/// `*v`.
fn collected_walk(m: &syn::ExprMethodCall) -> Option<Expr> {
    let Expr::MethodCall(it) = &*m.receiver else { return None };
    if it.method != "iter" || !it.args.is_empty() {
        return None;
    }
    let Expr::MethodCall(col) = &*it.receiver else { return None };
    if col.method != "collect" || !col.args.is_empty() {
        return None;
    }
    let [Expr::Closure(c)] = m.args.iter().collect::<Vec<_>>().as_slice() else { return None };
    let [syn::Pat::Ident(v)] = c.inputs.iter().collect::<Vec<_>>().as_slice() else { return None };
    struct Derefs<'a>(&'a syn::Ident, bool);
    impl VisitMut for Derefs<'_> {
        fn visit_expr_mut(&mut self, e: &mut Expr) {
            if let Expr::Unary(u) = e {
                if matches!(u.op, UnOp::Deref(_)) && matches!(&*u.expr, Expr::Path(p) if p.path.is_ident(self.0)) {
                    let x = (*u.expr).clone();
                    *e = x;
                    return;
                }
            }
            if matches!(e, Expr::Path(p) if p.path.is_ident(self.0)) {
                self.1 = false;
            }
            visit_mut::visit_expr_mut(self, e);
        }
    }
    let mut body = (*c.body).clone();
    let mut d = Derefs(&v.ident, true);
    d.visit_expr_mut(&mut body);
    if !d.1 {
        return None;
    }
    let mut closure = c.clone();
    closure.body = Box::new(body);
    let mut call = m.clone();
    call.receiver = col.receiver.clone();
    call.args = std::iter::once(Expr::Closure(closure)).collect();
    Some(Expr::MethodCall(call))
}

/// `if b { x } else { y }`, its block left out: `b`, `x` and `y`.
fn if_else(e: &Expr) -> Option<(&Expr, &syn::Block, &Expr)> {
    let mut e = e;
    while let Expr::Block(b) = e {
        match b.block.stmts.as_slice() {
            [syn::Stmt::Expr(inner, None)] if b.attrs.is_empty() && b.label.is_none() => e = inner,
            _ => return None,
        }
    }
    let Expr::If(i) = e else { return None };
    let (_, els) = i.else_branch.as_ref()?;
    if matches!(&**els, Expr::If(_)) {
        return None;
    }
    Some((&i.cond, &i.then_branch, els))
}

/// `match a { A => if b { x } else { y }, … }`, every arm's `if` on one place `b` and no
/// arm binding a name: `match (a, b) { (A, true) => x, (A, false) => y, … }`.
fn paired_match(m: &syn::ExprMatch) -> Option<Expr> {
    if !m.attrs.is_empty() || m.arms.len() < 2 {
        return None;
    }
    let mut b: Option<String> = None;
    let mut arms = Vec::new();
    let mut ifs = 0;
    for a in &m.arms {
        if a.guard.is_some() {
            return None;
        }
        // (a pattern that binds no name: `b` reads nothing of it)
        let binds = {
            let mut names = std::collections::BTreeSet::new();
            idents_in(a.pat.to_token_stream(), &mut names, true);
            !matches!(&a.pat, syn::Pat::Path(_) | syn::Pat::Wild(_)) && !names.is_empty() && !matches!(&a.pat, syn::Pat::TupleStruct(t) if t.elems.iter().all(|e| matches!(e, syn::Pat::Wild(_))))
        };
        if binds {
            return None;
        }
        let pat = &a.pat;
        match if_else(&a.body) {
            Some((c, x, y)) if is_place(c) => {
                let ct = c.to_token_stream().to_string();
                if b.as_ref().is_some_and(|b| *b != ct) {
                    return None;
                }
                b = Some(ct);
                ifs += 1;
                let x = match x.stmts.as_slice() {
                    [syn::Stmt::Expr(one, None)] => one.clone(),
                    _ => Expr::Block(syn::ExprBlock { attrs: vec![], label: None, block: x.clone() }),
                };
                let y = match y {
                    Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => match b.block.stmts.as_slice() {
                        [syn::Stmt::Expr(one, None)] => one.clone(),
                        _ => y.clone(),
                    },
                    other => other.clone(),
                };
                arms.push(quote!((#pat, true) => #x,));
                arms.push(quote!((#pat, false) => #y,));
            }
            _ => {
                let body = &a.body;
                arms.push(quote!((#pat, _) => #body,));
            }
        }
    }
    if ifs < 2 {
        return None;
    }
    let b: Expr = syn::parse_str(&b?).ok()?;
    // (a place is lent to the pair, not moved into it)
    let s = match &*m.expr {
        x if is_place(x) && !matches!(x, Expr::Reference(_)) => quote!(&#x),
        x => quote!(#x),
    };
    syn::parse2(quote!(match (#s, #b) { #(#arms)* })).ok()
}

/// What a `match` matches, its parentheses left out, and whether it is lent (`&e`).
fn scrutinee(e: &Expr) -> (&Expr, bool) {
    let mut e = e;
    let mut lent = false;
    loop {
        match e {
            Expr::Paren(p) => e = &p.expr,
            Expr::Group(g) => e = &g.expr,
            Expr::Reference(r) if r.mutability.is_none() => {
                lent = true;
                e = &r.expr;
            }
            Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => match b.block.stmts.as_slice() {
                [syn::Stmt::Expr(inner, None)] => e = inner,
                _ => return (e, lent),
            },
            _ => return (e, lent),
        }
    }
}

/// A value built by a constructor some arm names (`E::V(x)`, or `E::V`): its path and its
/// fields.
fn built<'a>(e: &'a Expr, arms: &[syn::Arm]) -> Option<(&'a syn::Path, Vec<&'a Expr>)> {
    let (path, args) = match e {
        Expr::Call(c) => match &*c.func {
            Expr::Path(p) if p.qself.is_none() => (&p.path, c.args.iter().collect()),
            _ => return None,
        },
        Expr::Path(p) if p.qself.is_none() => (&p.path, vec![]),
        _ => return None,
    };
    if path.segments.len() < 2 {
        return None;
    }
    // (a constructor only: a pattern names it)
    let named = arms.iter().any(|a| match &a.pat {
        syn::Pat::TupleStruct(t) => t.qself.is_none() && path_eq(&t.path, path),
        syn::Pat::Path(p) => p.qself.is_none() && path_eq(&p.path, path),
        _ => false,
    });
    named.then_some((path, args))
}

fn path_eq(a: &syn::Path, b: &syn::Path) -> bool {
    a.to_token_stream().to_string() == b.to_token_stream().to_string()
}

/// Whether two paths name alternatives of one `enum` (all but their last segment the same).
fn same_enum(a: &syn::Path, b: &syn::Path) -> bool {
    let n = a.segments.len();
    n >= 2 && b.segments.len() == n && a.segments.iter().take(n - 1).zip(b.segments.iter()).all(|(x, y)| x.to_token_stream().to_string() == y.to_token_stream().to_string())
}

/// `match E::V(x) { … }` as the arm it takes (with its binding a `let`), or as a `match` on
/// `x` of the arms of `V` when they have guards.
fn matched_in_place(m: &syn::ExprMatch) -> Option<Expr> {
    if !m.attrs.is_empty() {
        return None;
    }
    let (e, lent) = scrutinee(&m.expr);
    let (path, args) = built(e, &m.arms)?;
    let amp = if lent { quote!(&) } else { quote!() };
    // the arms that may take it, in order, up to one that takes it whatever it holds
    let mut taking: Vec<(Vec<syn::Pat>, Option<Expr>, Expr)> = Vec::new();
    for a in &m.arms {
        let guard = a.guard.as_ref().map(|g| (*g.1).clone());
        let pats: Vec<syn::Pat> = match &a.pat {
            syn::Pat::TupleStruct(t) if t.qself.is_none() && path_eq(&t.path, path) => {
                if t.elems.len() != args.len() {
                    return None;
                }
                t.elems.iter().cloned().collect()
            }
            syn::Pat::Path(p) if p.qself.is_none() && path_eq(&p.path, path) && args.is_empty() => vec![],
            syn::Pat::TupleStruct(t) if t.qself.is_none() && same_enum(&t.path, path) => continue,
            syn::Pat::Path(p) if p.qself.is_none() && same_enum(&p.path, path) => continue,
            syn::Pat::Struct(t) if t.qself.is_none() && same_enum(&t.path, path) && !path_eq(&t.path, path) => continue,
            syn::Pat::Wild(_) if args.len() == 1 => vec![syn::Pat::Wild(syn::PatWild { attrs: vec![], underscore_token: Default::default() })],
            syn::Pat::Wild(_) if args.is_empty() => vec![],
            _ => return None,
        };
        // (a field's pattern a name or `_`: anything it holds)
        if !pats.iter().all(|p| matches!(p, syn::Pat::Wild(_)) || matches!(p, syn::Pat::Ident(i) if i.subpat.is_none() && i.by_ref.is_none())) {
            return None;
        }
        let last = guard.is_none();
        taking.push((pats, guard, (*a.body).clone()));
        if last {
            break;
        }
    }
    if taking.last().is_none_or(|t| t.1.is_some()) {
        return None;
    }
    if taking.len() == 1 {
        let (pats, _, body) = taking.pop().unwrap();
        let lets: Vec<TokenStream> = pats
            .iter()
            .zip(&args)
            .filter_map(|(p, a)| match p {
                syn::Pat::Ident(i) => {
                    let n = &i.ident;
                    let m = &i.mutability;
                    Some(quote!(let #m #n = #amp #a;))
                }
                _ => None,
            })
            .collect();
        if lets.is_empty() {
            return Some(body);
        }
        return syn::parse2(quote!({ #(#lets)* #body })).ok();
    }
    // with guards: a `match` on its one field
    let [arg] = args.as_slice() else { return None };
    let arms: Vec<TokenStream> = taking
        .iter()
        .map(|(pats, g, b)| {
            let p = &pats[0];
            match g {
                Some(g) => quote!(#p if #g => #b,),
                None => quote!(#p => #b,),
            }
        })
        .collect();
    syn::parse2(quote!(match #amp #arg { #(#arms)* })).ok()
}

/// `match (match s { p => E::V(x), … }) { … }` as `match s { p => match E::V(x) { … }, … }`,
/// when each arm's value is built where it is matched, so that each inner `match` is the arm
/// it takes.
fn match_of_match(m: &syn::ExprMatch) -> Option<Expr> {
    if !m.attrs.is_empty() {
        return None;
    }
    let (e, lent) = scrutinee(&m.expr);
    let Expr::Match(inner) = e else { return None };
    let amp = if lent { quote!(&) } else { quote!() };
    let outer_arms = &m.arms;
    let mut arms = Vec::new();
    for a in &inner.arms {
        let body = &a.body;
        let (b, _) = scrutinee(body);
        let nested: syn::ExprMatch = syn::parse2(quote!(match #amp #b { #(#outer_arms)* })).ok()?;
        matched_in_place(&nested)?;
        let pat = &a.pat;
        let guard = a.guard.as_ref().map(|g| {
            let g = &g.1;
            quote!(if #g)
        });
        arms.push(quote!(#pat #guard => #nested,));
    }
    let s = &inner.expr;
    syn::parse2(quote!(match #s { #(#arms)* })).ok()
}

/// `&x.clone()`.
fn lent_clone(e: &Expr) -> bool {
    matches!(e, Expr::Reference(r) if r.mutability.is_none()
        && matches!(&*r.expr, Expr::MethodCall(c) if c.method == "clone" && c.args.is_empty() && c.turbofish.is_none()))
}

fn unclone_lent(e: &mut Expr) {
    if !lent_clone(e) {
        return;
    }
    if let Expr::Reference(r) = e {
        if let Expr::MethodCall(c) = &*r.expr {
            let recv = (*c.receiver).clone();
            r.expr = Box::new(recv);
        }
    }
}

/// An `Option` as the expansion reads it, without the copies and dereferences around it
/// (`(*note).clone()` is `note`), as text.
fn option_place(e: &Expr) -> Option<String> {
    let mut e = e;
    loop {
        match e {
            Expr::Paren(p) => e = &p.expr,
            Expr::Unary(u) if matches!(u.op, UnOp::Deref(_)) => e = &u.expr,
            Expr::MethodCall(c) if c.method == "clone" && c.args.is_empty() => e = &c.receiver,
            _ => break,
        }
    }
    is_place(e).then(|| e.to_token_stream().to_string())
}

/// The unwraps of one `Option` (`o.expect(…)`, `o.clone().unwrap()`) in an expression,
/// each read as the arm's binding.
struct Unwraps<'a> {
    of: &'a str,
    with: Expr,
    found: usize,
}

impl VisitMut for Unwraps<'_> {
    fn visit_expr_mut(&mut self, e: &mut Expr) {
        if let Expr::MethodCall(c) = e {
            if matches!(c.method.to_string().as_str(), "expect" | "unwrap") && option_place(&c.receiver).as_deref() == Some(self.of) {
                self.found += 1;
                *e = self.with.clone();
                return;
            }
        }
        visit_mut::visit_expr_mut(self, e);
    }

    fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
        if let Ok(mut args) = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for a in args.iter_mut() {
                self.visit_expr_mut(a);
            }
            m.tokens = args.into_token_stream();
        }
    }
}

/// `if o.is_none() { a } else { b }` (or `is_some` and the arms the other way), `b` unwrapping
/// `o`: `match &o { None => a, Some(value) => b }`.
fn option_tested(i: &syn::ExprIf) -> Option<Expr> {
    let Expr::MethodCall(c) = &*i.cond else { return None };
    let none = match c.method.to_string().as_str() {
        "is_none" => true,
        "is_some" => false,
        _ => return None,
    };
    if !c.args.is_empty() {
        return None;
    }
    let of = option_place(&c.receiver)?;
    let (_, els) = i.else_branch.as_ref()?;
    let then = Expr::Block(syn::ExprBlock { attrs: vec![], label: None, block: i.then_branch.clone() });
    let (mut some, other) = if none { ((**els).clone(), then) } else { (then, (**els).clone()) };
    // (codegen loop 6: `(*value).clone()` is `o.expect(…).clone()` for every `Option<T>`, a
    // `T` that is a reference too, as `m.get(k)` gives)
    let mut u = Unwraps { of: &of, with: syn::parse_quote!((*value).clone()), found: 0 };
    u.visit_expr_mut(&mut some);
    if u.found == 0 {
        return None;
    }
    let place: Expr = syn::parse_str(&of).ok()?;
    Some(syn::parse_quote!(match &#place { None => #other, Some(value) => #some }))
}

/// (codegen loop 6) `let it = xs.iter();` read only as `it.len()` and as a `for`'s list, `xs`
/// a slice the `fn` is given: `xs.len()`, `for … in xs`, no `let`.
fn iter_of_slice(b: &mut syn::Block, slices: &[String]) {
    let mut k = 0;
    while k < b.stmts.len() {
        let syn::Stmt::Local(l) = &b.stmts[k] else {
            k += 1;
            continue;
        };
        let syn::Pat::Ident(pi) = &l.pat else {
            k += 1;
            continue;
        };
        let name = pi.ident.clone();
        let Some(init) = &l.init else {
            k += 1;
            continue;
        };
        let Expr::MethodCall(m) = &*init.expr else {
            k += 1;
            continue;
        };
        let of = (*m.receiver).clone();
        if m.method != "iter" || !m.args.is_empty() || !matches!(&of, Expr::Path(p) if p.path.get_ident().is_some_and(|i| slices.contains(&i.to_string()))) {
            k += 1;
            continue;
        }
        // every read of the name is `name.len()` or a `for`'s list
        struct Uses<'a>(&'a syn::Ident, usize, usize, Expr);
        impl VisitMut for Uses<'_> {
            fn visit_expr_mut(&mut self, e: &mut Expr) {
                match e {
                    Expr::MethodCall(m) if m.method == "len" && m.args.is_empty() && matches!(&*m.receiver, Expr::Path(p) if p.path.is_ident(self.0)) => {
                        self.2 += 1;
                        m.receiver = Box::new(self.3.clone());
                        return;
                    }
                    Expr::ForLoop(f) if matches!(&*f.expr, Expr::Path(p) if p.path.is_ident(self.0)) => {
                        self.2 += 1;
                        f.expr = Box::new(self.3.clone());
                        visit_mut::visit_block_mut(self, &mut f.body);
                        return;
                    }
                    Expr::Path(p) if p.path.is_ident(self.0) => self.1 += 1,
                    _ => {}
                }
                visit_mut::visit_expr_mut(self, e);
            }
        }
        let mut rest: Vec<syn::Stmt> = b.stmts[k + 1..].to_vec();
        let mut u = Uses(&name, 0, 0, of);
        for st in rest.iter_mut() {
            u.visit_stmt_mut(st);
        }
        if u.1 == 0 && u.2 > 0 {
            b.stmts.truncate(k);
            b.stmts.extend(rest);
        } else {
            k += 1;
        }
    }
}

/// `match &call { None => a, Some(v) => b }`, the `Option` made by a method call and each read
/// of `v` in `b` a `(*v).clone()`: `match call { None => a, Some(v) => b }` with `v.clone()`,
/// the same value (for an `Option<&T>` and for an `Option<T>` alike).
fn option_temporary(m: &syn::ExprMatch) -> Option<Expr> {
    let Expr::Reference(r) = &*m.expr else { return None };
    if r.mutability.is_some() || !matches!(&*r.expr, Expr::MethodCall(_)) || m.arms.len() != 2 {
        return None;
    }
    let mut out = m.clone();
    out.expr = r.expr.clone();
    let mut changed = false;
    for arm in out.arms.iter_mut() {
        if arm.guard.is_some() {
            return None;
        }
        match &arm.pat {
            syn::Pat::Ident(pi) if pi.ident == "None" => {}
            syn::Pat::Path(p) if p.path.is_ident("None") => {}
            syn::Pat::TupleStruct(ts) if ts.path.is_ident("Some") && ts.elems.len() == 1 => {
                let syn::Pat::Ident(b) = &ts.elems[0] else { return None };
                if b.by_ref.is_some() || b.subpat.is_some() {
                    return None;
                }
                let name = b.ident.clone();
                struct Clones<'a>(&'a syn::Ident, usize, usize);
                impl VisitMut for Clones<'_> {
                    fn visit_expr_mut(&mut self, e: &mut Expr) {
                        if let Expr::MethodCall(c) = e {
                            if c.method == "clone" && c.args.is_empty() {
                                let mut r = &*c.receiver;
                                while let Expr::Paren(p) = r {
                                    r = &p.expr;
                                }
                                if let Expr::Unary(u) = r {
                                    if matches!(u.op, UnOp::Deref(_)) && matches!(&*u.expr, Expr::Path(p) if p.path.is_ident(self.0)) {
                                        let id = self.0.clone();
                                        *e = syn::parse_quote!(#id.clone());
                                        self.1 += 1;
                                        return;
                                    }
                                }
                            }
                        }
                        if let Expr::Path(p) = e {
                            if p.path.is_ident(self.0) {
                                self.2 += 1;
                            }
                        }
                        visit_mut::visit_expr_mut(self, e);
                    }
                    // (a read in a macro's arguments is a read the rewrite does not see)
                    fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
                        let mut ns = std::collections::BTreeSet::new();
                        crate::token_idents(m.tokens.clone(), &mut ns);
                        if ns.contains(&self.0.to_string()) {
                            self.2 += 1;
                        }
                    }
                }
                let mut c = Clones(&name, 0, 0);
                c.visit_expr_mut(&mut arm.body);
                if c.2 > 0 || c.1 == 0 {
                    return None;
                }
                changed = true;
            }
            _ => return None,
        }
    }
    changed.then_some(Expr::Match(out))
}

/// `&&x` (or `&(&x)`): `&x`.
fn double_ref(e: &Expr) -> Option<Expr> {
    let peel = |e: &Expr| -> Expr {
        let mut e = e.clone();
        while let Expr::Paren(p) = e {
            e = *p.expr;
        }
        e
    };
    let Expr::Reference(r) = peel(e) else { return None };
    if r.mutability.is_some() {
        return None;
    }
    let inner = peel(&r.expr);
    match &inner {
        Expr::Reference(r2) if r2.mutability.is_none() => Some(inner.clone()),
        _ => None,
    }
}

/// `(if c { a } else { b }) == x` with `a`, `b`, `x` whole numbers written out and `a != b`:
/// `c` when `x` is `a`, `!c` when it is `b`, `false` otherwise.
fn chosen_literal(b: &syn::ExprBinary) -> Option<Expr> {
    let mut l = &*b.left;
    while let Expr::Paren(p) = l {
        l = &p.expr;
    }
    let Expr::If(i) = l else { return None };
    let int = |e: &Expr| -> Option<i128> {
        match lit_of(e) {
            Some(Lit::Int(n)) => {
                let v = n.base10_parse::<i128>().ok()?;
                Some(if matches!(e, Expr::Unary(_)) { -v } else { v })
            }
            _ => None,
        }
    };
    let arm = |blk: &syn::Block| -> Option<i128> {
        match blk.stmts.as_slice() {
            [syn::Stmt::Expr(x, None)] => int(x),
            _ => None,
        }
    };
    let a = arm(&i.then_branch)?;
    let Some((_, els)) = &i.else_branch else { return None };
    let Expr::Block(eb) = &**els else { return None };
    let bv = arm(&eb.block)?;
    let x = int(&b.right)?;
    if a == bv {
        return None;
    }
    let c = &*i.cond;
    if x == a {
        Some(syn::parse_quote!(#c))
    } else if x == bv {
        Some(syn::parse_quote!(!(#c)))
    } else {
        Some(syn::parse_quote!(false))
    }
}

/// `(xs.len() as A) as B` with `A` an integer type at least as wide as the integer type `B`.
fn twice_cast_length(c: &syn::ExprCast) -> Option<Expr> {
    let bits = |t: &syn::Type| -> Option<u32> {
        match t.to_token_stream().to_string().as_str() {
            "i8" | "u8" => Some(8),
            "i16" | "u16" => Some(16),
            "i32" | "u32" => Some(32),
            "i64" | "u64" | "usize" | "isize" => Some(64),
            "i128" | "u128" => Some(128),
            _ => None,
        }
    };
    let mut inner = &*c.expr;
    while let Expr::Paren(p) = inner {
        inner = &p.expr;
    }
    let Expr::Cast(c2) = inner else { return None };
    if bits(&c2.ty)? < bits(&c.ty)? {
        return None;
    }
    let Expr::MethodCall(m) = &*c2.expr else { return None };
    if !(m.args.is_empty() && matches!(m.method.to_string().as_str(), "len" | "count")) {
        return None;
    }
    let (x, t) = (&c2.expr, &c.ty);
    Some(syn::parse_quote!(#x as #t))
}

/// (codegen loop 6) `match &x { i if *i >= LO && *i <= HI => f(*i as T), j => g(*j) }`, with
/// `LO..=HI` the whole range of the integer type `T`: `match T::try_from(x) { Ok(i) => f(i),
/// Err(_) => g(x) }`, the test and the conversion Rust's one checked conversion.
fn range_conversion(m: &syn::ExprMatch) -> Option<Expr> {
    let (place, by_ref) = match &*m.expr {
        Expr::Reference(r) if r.mutability.is_none() => ((*r.expr).clone(), true),
        x => (x.clone(), false),
    };
    if !matches!(place, Expr::Path(_)) || m.arms.len() != 2 {
        return None;
    }
    let bound = |p: &syn::Pat| match p {
        syn::Pat::Ident(pi) if pi.subpat.is_none() && pi.by_ref.is_none() => Some(pi.ident.to_string()),
        _ => None,
    };
    let (a0, a1) = (&m.arms[0], &m.arms[1]);
    let i = bound(&a0.pat)?;
    let j = match &a1.pat {
        syn::Pat::Wild(_) => None,
        p => Some(bound(p)?),
    };
    if a1.guard.is_some() {
        return None;
    }
    // the value the arm's name reads: `*i` (by reference) or `i`
    let reads = |e: &Expr, n: &str| -> bool {
        let e = match e {
            Expr::Paren(p) => &*p.expr,
            e => e,
        };
        match e {
            Expr::Unary(u) if by_ref && matches!(u.op, UnOp::Deref(_)) => matches!(&*u.expr, Expr::Path(p) if p.path.is_ident(n)),
            Expr::Path(p) if !by_ref => p.path.is_ident(n),
            _ => false,
        }
    };
    let (_, guard) = a0.guard.as_ref()?;
    let Expr::Binary(and) = &**guard else { return None };
    if !matches!(and.op, BinOp::And(_)) {
        return None;
    }
    let num = |e: &Expr| -> Option<i128> {
        match e {
            Expr::Lit(ExprLit { lit: Lit::Int(l), .. }) => l.base10_parse::<i128>().ok(),
            Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => match &*u.expr {
                Expr::Lit(ExprLit { lit: Lit::Int(l), .. }) => l.base10_parse::<i128>().ok().map(|v| -v),
                _ => None,
            },
            _ => None,
        }
    };
    let side = |e: &Expr, ge: bool| -> Option<i128> {
        let Expr::Binary(b) = e else { return None };
        let ok = if ge { matches!(b.op, BinOp::Ge(_)) } else { matches!(b.op, BinOp::Le(_)) };
        (ok && reads(&b.left, &i)).then(|| num(&b.right)).flatten()
    };
    let (lo, hi) = (side(&and.left, true)?, side(&and.right, false)?);
    let ty = match (lo, hi) {
        (0, 255) => "u8",
        (0, 65535) => "u16",
        (0, 4294967295) => "u32",
        (-128, 127) => "i8",
        (-32768, 32767) => "i16",
        (-2147483648, 2147483647) => "i32",
        _ => return None,
    };
    // each read of `i` in the arm is `i as T`
    struct Casts<'a>(&'a str, &'a str, bool, bool, usize);
    impl VisitMut for Casts<'_> {
        fn visit_expr_mut(&mut self, e: &mut Expr) {
            if let Expr::Cast(c) = e {
                let read = match &*c.expr {
                    Expr::Unary(u) if self.2 && matches!(u.op, UnOp::Deref(_)) => matches!(&*u.expr, Expr::Path(p) if p.path.is_ident(self.0)),
                    Expr::Path(p) if !self.2 => p.path.is_ident(self.0),
                    _ => false,
                };
                if read && c.ty.to_token_stream().to_string() == self.1 {
                    let id = syn::Ident::new(self.0, Span::call_site());
                    *e = syn::parse_quote!(#id);
                    self.4 += 1;
                    return;
                }
            }
            if let Expr::Path(p) = e {
                if p.path.is_ident(self.0) {
                    self.3 = true;
                }
            }
            visit_mut::visit_expr_mut(self, e);
        }
    }
    let mut body0 = (*a0.body).clone();
    let mut c = Casts(&i, ty, by_ref, false, 0);
    c.visit_expr_mut(&mut body0);
    if c.3 || c.4 == 0 {
        return None;
    }
    // the other arm reads the value itself
    struct Reads<'a>(&'a str, bool, &'a Expr);
    impl VisitMut for Reads<'_> {
        fn visit_expr_mut(&mut self, e: &mut Expr) {
            let hit = match e {
                Expr::Unary(u) if self.1 && matches!(u.op, UnOp::Deref(_)) => matches!(&*u.expr, Expr::Path(p) if p.path.is_ident(self.0)),
                Expr::Path(p) => p.path.is_ident(self.0),
                _ => false,
            };
            if hit {
                *e = self.2.clone();
                return;
            }
            visit_mut::visit_expr_mut(self, e);
        }
    }
    let mut body1 = (*a1.body).clone();
    if let Some(j) = &j {
        Reads(j, by_ref, &place).visit_expr_mut(&mut body1);
    }
    let (id, t) = (syn::Ident::new(&i, Span::call_site()), syn::Ident::new(ty, Span::call_site()));
    Some(syn::parse_quote!(match #t::try_from(#place) { Ok(#id) => #body0, Err(_) => #body1 }))
}

/// A method that reads its receiver by reference, so that `(&x).m()` is `x.m()`.
const BORROWING: &[&str] = &[
    "as_slice",
    "as_str",
    "len",
    "is_empty",
    "iter",
    "get",
    "contains",
    "contains_key",
];

impl VisitMut for Tidy {
    fn visit_item_mod_mut(&mut self, m: &mut syn::ItemMod) {
        visit_mut::visit_item_mod_mut(self, m);
        if let Some((_, items)) = &mut m.content {
            // (a small `fn` whose call was in another small `fn` is inlined on the next
            // round, once that one is written where it is called)
            for _ in 0..4 {
                if !inline_small_fns(items) {
                    break;
                }
                // (what the calls now read as, tidied where they are)
                for it in items.iter_mut() {
                    self.visit_item_mut(it);
                }
            }
            slice_params(items);
            params_named_as_given(items);
            for it in items.iter_mut() {
                if let syn::Item::Impl(im) = it {
                    if inline_private_steps(im) {
                        self.visit_item_impl_mut(im);
                    }
                }
            }
            inline_assoc_once(items);
            for it in items.iter_mut() {
                if let syn::Item::Impl(im) = it {
                    self.visit_item_impl_mut(im);
                }
            }
            drop_unused_fns(items);
            drop_unused_methods(items);
            name_known_structs(items);
        }
    }

    fn visit_item_const_mut(&mut self, c: &mut syn::ItemConst) {
        visit_mut::visit_item_const_mut(self, c);
        // `const LIMIT: f64 = 80.0;`: the type is written, the literal needs no suffix
        if let syn::Type::Path(tp) = &*c.ty {
            if tp
                .path
                .get_ident()
                .is_some_and(|i| SCALARS.contains(&i.to_string().as_str()))
            {
                if let Some(l) = lit_mut(&mut c.expr) {
                    unsuffixed(l);
                }
            }
        }
    }

    fn visit_item_fn_mut(&mut self, f: &mut syn::ItemFn) {
        visit_mut::visit_item_fn_mut(self, f);
        tail_literals(&f.sig.output, &mut f.block);
        // (the parameters that are slices: a `for` over one walks it by reference)
        let slices: Vec<String> = f
            .sig
            .inputs
            .iter()
            .filter_map(|a| match a {
                syn::FnArg::Typed(t) => match (&*t.pat, &*t.ty) {
                    (syn::Pat::Ident(pi), syn::Type::Reference(r)) if matches!(&*r.elem, syn::Type::Slice(_)) => {
                        Some(pi.ident.to_string())
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect();
        iter_of_slice(&mut f.block, &slices);
        // (a body that is one block, as the expansion writes it, before `Blocks` takes the
        // braces off)
        if let [syn::Stmt::Expr(Expr::Block(inner), None)] = f.block.stmts.as_mut_slice() {
            iter_of_slice(&mut inner.block, &slices);
        }
    }

    fn visit_impl_item_fn_mut(&mut self, f: &mut syn::ImplItemFn) {
        visit_mut::visit_impl_item_fn_mut(self, f);
        tail_literals(&f.sig.output, &mut f.block);
    }

    fn visit_block_mut(&mut self, b: &mut syn::Block) {
        visit_mut::visit_block_mut(self, b);
        drop_rebindings(b);
        drop_unread_tests(b);
        let_into_next(b);
        let_read_once(b);
        let_of_field_read_once(b);
    }

    fn visit_expr_mut(&mut self, e: &mut Expr) {
        // `<T>::f(…)` is `T::f(…)` (a type's arguments go where the call's do not give them)
        if let Expr::Call(c) = e {
            let given = !c.args.is_empty();
            if let Expr::Path(p) = &mut *c.func {
                unqualify(p, given);
            }
        }
        visit_mut::visit_expr_mut(self, e);
        // (codegen loop 6, before the rules on `match` below, which take any arm that binds)
        // `match &&x` is `match &x`: the patterns bind the same way; an `Option` made where it
        // is matched is matched as it is (`match &m.get(k) { Some(v) => (*v).clone() … }` is
        // `match m.get(k) { Some(v) => v.clone() … }`); a test of a Rust integer type's range
        // and the conversion to it is `T::try_from`
        if let Expr::Match(m) = e {
            if let Some(inner) = double_ref(&m.expr) {
                m.expr = Box::new(inner);
            }
        }
        if let Some(x) = match e {
            Expr::Match(m) => option_temporary(m),
            _ => None,
        } {
            *e = x;
        }
        if let Some(mut x) = match e {
            Expr::Match(m) => range_conversion(m),
            _ => None,
        } {
            self.visit_expr_mut(&mut x);
            *e = x;
            return;
        }
        match e {
            // (round 5) a `match` on a value built where it is matched (`match E::V(x) { E::V(v)
            // => …, … }`) is the arm it takes; a `match` on a `match` whose arms each build
            // a value is a `match` in each arm, each the arm it takes: a value is built in the
            // `enum` it ends in, never in another to convert from
            // (round 5) a `match` each of whose arms is `if b { x } else { y }` on one Bool
            // `b`: one `match` on the pair, `(A, true) => x`
            // (round 5) in the arm `E::V(c)` of `match x`, `match &x { E::V(l) => l, _ =>
            // unreachable!() }` is `c`: the arm's binding is read, never matched again
            Expr::Match(m) if m.arms.iter().any(|a| arm_binding(a).is_some()) => {
                let (x, _) = scrutinee(&m.expr);
                let x = x.to_token_stream().to_string();
                for a in m.arms.iter_mut() {
                    if let Some((path, bind)) = arm_binding(a) {
                        ArmReads { of: &x, path: &path, bind: &bind }.visit_expr_mut(&mut a.body);
                    }
                }
                if let Some(x) = paired_match(m) {
                    *e = x;
                } else if let Some(mut x) = matched_in_place(m).or_else(|| match_of_match(m)) {
                    self.visit_expr_mut(&mut x);
                    *e = x;
                }
            }
            Expr::Match(m) if paired_match(m).is_some() => {
                let x = paired_match(m).unwrap();
                *e = x;
            }
            Expr::Match(m) if matched_in_place(m).is_some() || match_of_match(m).is_some() => {
                let mut x = match matched_in_place(m) {
                    Some(x) => x,
                    None => match_of_match(m).unwrap(),
                };
                self.visit_expr_mut(&mut x);
                *e = x;
            }
            // (round 5) `if matches!(x, P) { if b … } else { if b … }`, a choice by which
            // alternative `x` is in each branch of which another choice is made: a `match` on
            // `x` (which the pair rule makes one `match` on both)
            Expr::If(i) if alternative_if(i).is_some() => {
                let mut x = alternative_if(i).unwrap();
                self.visit_expr_mut(&mut x);
                *e = x;
            }
            // (round 5) `if c { e } else { false }` is `c && e`
            Expr::If(i)
                if matches!(i.else_branch.as_ref().map(|x| &*x.1), Some(Expr::Block(b)) if matches!(b.block.stmts.as_slice(), [syn::Stmt::Expr(Expr::Lit(ExprLit { lit: Lit::Bool(f), .. }), None)] if !f.value))
                    && matches!(i.then_branch.stmts.as_slice(), [syn::Stmt::Expr(_, None)]) =>
            {
                let c = (*i.cond).clone();
                let syn::Stmt::Expr(x, None) = &i.then_branch.stmts[0] else { unreachable!() };
                let x = x.clone();
                *e = syn::parse_quote!((#c) && (#x));
                self.visit_expr_mut(e);
            }
            // (round 5) `matches!(xs.len() as T, 0..=n)` is `xs.len() <= n`: a length is never
            // below 0
            Expr::Macro(m) if m.mac.path.is_ident("matches") && length_at_most(&m.mac).is_some() => {
                let x = length_at_most(&m.mac).unwrap();
                *e = x;
            }
            // (round 5) `if xs.len() <= 0 { 0 } else { xs.iter()….sum() }` is the sum: the
            // empty sum is 0
            Expr::If(i) if empty_or_sum(i).is_some() => {
                let x = empty_or_sum(i).unwrap();
                *e = x;
            }
            // (codegen loop 6) a literal given where the receiver fixes its type has no
            // suffix: `.unwrap_or(-1)`, `.nth(1)`
            Expr::MethodCall(m)
                if matches!(m.method.to_string().as_str(), "unwrap_or" | "nth")
                    && m.args.len() == 1
                    && matches!(lit_of(&m.args[0]), Some(Lit::Int(l)) if !l.suffix().is_empty()) =>
            {
                if let Some(l) = lit_mut(&mut m.args[0]) {
                    unsuffixed(l);
                }
            }
            // (codegen loop 6) `(if c { 1 } else { 0 }) == 1` is `c` (and `== 0` is `!c`)
            Expr::Binary(b) if matches!(b.op, BinOp::Eq(_)) && chosen_literal(b).is_some() => {
                let x = chosen_literal(b).unwrap();
                *e = x;
            }
            // (codegen loop 6) `match &&x` is `match &x`: the patterns bind the same way
            // (codegen loop 6) a length cast twice, the first type at least as wide as the
            // second, is cast once: `xs.len() as i64 as i32` is `xs.len() as i32` (each keeps
            // the low bits)
            Expr::Cast(c) if twice_cast_length(c).is_some() => {
                *e = twice_cast_length(c).unwrap();
            }
            // (round 5) `if o.is_none() { a } else { b }` with `b` unwrapping `o`: `o` matched
            // once, `match &o { None => a, Some(value) => b }`, `b` reading the arm's binding
            Expr::If(i) if option_tested(i).is_some() => {
                let mut x = option_tested(i).unwrap();
                self.visit_expr_mut(&mut x);
                *e = x;
            }
            // `else { if … }` is `else if …`
            Expr::If(i) => {
                if let Some((_, els)) = &mut i.else_branch {
                    if let Expr::Block(b) = &**els {
                        if b.attrs.is_empty() && b.label.is_none() {
                            if let [syn::Stmt::Expr(inner @ Expr::If(_), None)] =
                                b.block.stmts.as_slice()
                            {
                                *els = Box::new(inner.clone());
                            }
                        }
                    }
                }
            }
            // `!(a != b)` is `a == b`; `!(n > 0)` is `n <= 0` for a whole number (not for a
            // float: NaN)
            Expr::Unary(u) if matches!(u.op, UnOp::Not(_)) => {
                let inner = match &*u.expr {
                    Expr::Paren(p) => &*p.expr,
                    x => x,
                };
                if let Expr::Binary(b) = inner {
                    let whole = [&b.left, &b.right].iter().any(|x| {
                        matches!(lit_of(x), Some(Lit::Int(i)) if !matches!(i.suffix(), "f32" | "f64"))
                    });
                    let s = Span::call_site();
                    let op = match b.op {
                        BinOp::Eq(_) => Some(BinOp::Ne(syn::token::Ne(s))),
                        BinOp::Ne(_) => Some(BinOp::Eq(syn::token::EqEq(s))),
                        BinOp::Lt(_) if whole => Some(BinOp::Ge(syn::token::Ge(s))),
                        BinOp::Le(_) if whole => Some(BinOp::Gt(syn::token::Gt(s))),
                        BinOp::Gt(_) if whole => Some(BinOp::Le(syn::token::Le(s))),
                        BinOp::Ge(_) if whole => Some(BinOp::Lt(syn::token::Lt(s))),
                        _ => None,
                    };
                    if let Some(op) = op {
                        let mut nb = b.clone();
                        nb.op = op;
                        *e = Expr::Binary(nb);
                    }
                }
            }
            // `*&x` is `x`
            Expr::Unary(u) if matches!(u.op, UnOp::Deref(_)) => {
                if let Expr::Reference(r) = &*u.expr {
                    if r.mutability.is_none() {
                        let inner = (*r.expr).clone();
                        *e = inner;
                    }
                }
            }
            // `x.clone().len()` is `x.len()`: a method that only looks at its receiver needs
            // no copy of it
            // (and `(&x).len()` is `x.len()`, below)
            Expr::MethodCall(m)
                if matches!(
                    m.method.to_string().as_str(),
                    "len" | "is_empty" | "chars" | "as_slice" | "as_str" | "iter" | "bytes" | "as_bytes" | "is_none" | "is_some"
                ) =>
            {
                // `(*x).is_none()` is `x.is_none()`: a method call looks through the reference
                if let Expr::Paren(p) = &*m.receiver {
                    if let Expr::Unary(u) = &*p.expr {
                        if matches!(u.op, UnOp::Deref(_)) && is_place(&u.expr) {
                            m.receiver = u.expr.clone();
                        }
                    }
                }
                if let Expr::MethodCall(inner) = &*m.receiver {
                    if inner.method == "clone" && inner.args.is_empty() && inner.turbofish.is_none()
                    {
                        let recv = (*inner.receiver).clone();
                        m.receiver = Box::new(recv);
                    }
                }
                // `xs.as_slice().iter()` is `xs.iter()`: every list the expansion calls
                // `as_slice` on (`VecList`, `PoolVec`, `Vec`) walks itself the same way
                // (README, "Conventions")
                if m.method == "iter" && m.args.is_empty() {
                    if let Expr::MethodCall(inner) = &*m.receiver {
                        if inner.method == "as_slice" && inner.args.is_empty() && inner.turbofish.is_none() {
                            let recv = (*inner.receiver).clone();
                            m.receiver = Box::new(recv);
                        }
                    }
                }
                unborrow_receiver(m);
            }
            // (round 5) `….collect::<C>().iter().map(|v| f(*v))` is `….map(|v| f(v))`: nothing
            // collected to be walked once
            Expr::MethodCall(m) if m.method == "map" && collected_walk(m).is_some() => {
                let x = collected_walk(m).unwrap();
                *e = x;
                if let Expr::MethodCall(m) = e {
                    if let Some(fused) = widened_map(m) {
                        *e = fused;
                    }
                }
            }
            // `x.clone().clone()` is `x.clone()`
            Expr::MethodCall(m)
                if m.method == "clone"
                    && m.args.is_empty()
                    && matches!(&*m.receiver, Expr::MethodCall(i) if i.method == "clone" && i.args.is_empty()) =>
            {
                let inner = (*m.receiver).clone();
                *e = inner;
            }
            // `….map(|x| e).map(|v| v as T)` is `….map(|x| (e) as T)`: one walk, the value
            // widened where it is made
            Expr::MethodCall(m) if m.method == "map" && widened_map(m).is_some() => {
                if let Some(fused) = widened_map(m) {
                    *e = fused;
                }
            }
            // `|| { { … } }` is `|| { … }`, and `|| { e }` of one expression is `|| e`
            Expr::Closure(c) => {
                if let Expr::Block(outer) = &*c.body {
                    if let [syn::Stmt::Expr(Expr::Block(inner), None)] = outer.block.stmts.as_slice() {
                        if outer.attrs.is_empty() && outer.label.is_none() && inner.attrs.is_empty() && inner.label.is_none() {
                            c.body = Box::new(Expr::Block(inner.clone()));
                        }
                    }
                }
                if let (Expr::Block(outer), syn::ReturnType::Default) = (&*c.body, &c.output) {
                    if let [syn::Stmt::Expr(inner, None)] = outer.block.stmts.as_slice() {
                        if outer.attrs.is_empty() && outer.label.is_none() && !matches!(inner, Expr::Block(_)) {
                            c.body = Box::new(inner.clone());
                        }
                    }
                }
            }
            Expr::Path(p) => unqualify(p, false),
            Expr::Paren(p) if p.attrs.is_empty() => {
                let inner = (*p.expr).clone();
                *e = inner;
            }
            // (round 5) float arithmetic with a known number folded as IEEE does: `x * 1.0`,
            // `x / 1.0` and `x - 0.0` are `x` for every float; `x + 0.0` is not (it makes
            // `-0.0` `0.0`) and stays where the sign of a zero can reach the value
            Expr::Binary(b) if float_identity(b).is_some() => {
                let x = float_identity(b).unwrap();
                *e = x;
            }
            Expr::Binary(b) if int_identity(b).is_some() => {
                let x = int_identity(b).unwrap();
                *e = x;
            }
            // `x == ""` is `x.is_empty()`
            Expr::Binary(b)
                if matches!(b.op, BinOp::Eq(_) | BinOp::Ne(_))
                    && matches!(&*b.right, Expr::Lit(ExprLit { lit: Lit::Str(l), .. }) if l.value().is_empty()) =>
            {
                let (x, _) = scrutinee(&b.left);
                let x = match x {
                    Expr::Path(_) | Expr::Field(_) | Expr::MethodCall(_) | Expr::Call(_) => x.clone(),
                    x => Expr::Paren(syn::ExprParen { attrs: vec![], paren_token: Default::default(), expr: Box::new(x.clone()) }),
                };
                *e = if matches!(b.op, BinOp::Eq(_)) {
                    syn::parse_quote!(#x.is_empty())
                } else {
                    syn::parse_quote!(!#x.is_empty())
                };
                self.visit_expr_mut(e);
            }
            // `f(&x.clone())` is `f(&x)`: no copy made to be lent
            Expr::Call(c) if c.args.iter().any(lent_clone) => {
                for a in c.args.iter_mut() {
                    unclone_lent(a);
                }
            }
            Expr::Binary(b) => {
                if is_comparison(&b.op) && (float_lit(&b.right).is_some() || float_lit(&b.left).is_some()) {
                    // `a - b < 0.0` is `a < b` for every pair of floats (and `> 0.0` likewise):
                    // a difference of two floats is zero only when they are equal, and NaN where
                    // either is NaN or both are the same infinity, as `<` is false there
                    if matches!(b.op, BinOp::Lt(_) | BinOp::Gt(_)) && float_lit(&b.right) == Some(0.0) {
                        let mut left = &*b.left;
                        while let Expr::Paren(p) = left {
                            left = &p.expr;
                        }
                        if let Expr::Binary(d) = left {
                            if matches!(d.op, BinOp::Sub(_)) {
                                let (x, y) = ((*d.left).clone(), (*d.right).clone());
                                b.left = Box::new(x);
                                b.right = Box::new(y);
                            }
                        }
                    }
                    // a comparison does not see the sign of a zero: `+ 0.0` in its operands goes
                    for side in [&mut b.left, &mut b.right] {
                        unsigned_zero(side);
                    }
                }
                let (l, r) = (lit_of(&b.left).is_some(), lit_of(&b.right).is_some());
                // the literal (or named constant) on the right, as the program writes it
                let named = |e: &Expr| {
                    matches!(e, Expr::Path(p) if p.path.get_ident().is_some_and(|i| {
                        let s = i.to_string();
                        s.len() > 1 && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                    }))
                };
                if (l || named(&b.left)) && !(r || named(&b.right)) {
                    if let Some(op) = flipped(&b.op) {
                        std::mem::swap(&mut b.left, &mut b.right);
                        b.op = op;
                    }
                }
                let (l, r) = (lit_of(&b.left).is_some(), lit_of(&b.right).is_some());
                if l && !r {
                    if let Some(op) = flipped(&b.op) {
                        std::mem::swap(&mut b.left, &mut b.right);
                        b.op = op;
                    }
                }
                let typed_by_the_other = !matches!(
                    b.op,
                    BinOp::Shl(_) | BinOp::Shr(_) | BinOp::And(_) | BinOp::Or(_)
                );
                if l != r && typed_by_the_other {
                    for side in [&mut b.left, &mut b.right] {
                        if let Some(lit) = lit_mut(side) {
                            unsuffixed(lit);
                        }
                    }
                }
            }
            Expr::MethodCall(m) => unborrow_receiver(m),
            // `(&x).f` is `x.f`
            Expr::Field(f) => {
                let mut base = &*f.base;
                while let Expr::Paren(p) = base {
                    base = &p.expr;
                }
                if let Expr::Reference(r) = base {
                    if r.mutability.is_none() && is_place(&r.expr) {
                        f.base = r.expr.clone();
                    } else if let Expr::MethodCall(c) = &*r.expr {
                        // `(&x.clone()).f` is `x.f`: no copy of all of it to read a field
                        if r.mutability.is_none() && c.method == "clone" && c.args.is_empty() && c.turbofish.is_none() {
                            f.base = c.receiver.clone();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn visit_lit_mut(&mut self, l: &mut Lit) {
        // a long unsuffixed float in digit groups
        if let Lit::Float(f) = l {
            if f.suffix().is_empty() {
                unsuffixed(l);
            }
        }
    }

    fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
        let Some(name) = m.path.segments.last().map(|s| s.ident.to_string()) else {
            return;
        };
        match name.as_str() {
            "vec" => {
                if let Ok(mut args) =
                    m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
                {
                    for a in args.iter_mut() {
                        self.visit_expr_mut(a);
                    }
                    m.tokens = args.into_token_stream();
                }
            }
            "format" | "format_args" | "write" | "writeln" | "panic" => {
                let Ok(mut args) =
                    m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
                else {
                    return;
                };
                let dest = matches!(name.as_str(), "write" | "writeln");
                let at = usize::from(dest);
                for a in args.iter_mut() {
                    self.visit_expr_mut(a);
                }
                // a format argument is read by reference already (and needs no copy of its own)
                for a in args.iter_mut().skip(at + 1) {
                    if let Expr::Reference(r) = a {
                        if r.mutability.is_none() {
                            *a = (*r.expr).clone();
                        }
                    }
                    let mut x = &*a;
                    while let Expr::Block(b) = x {
                        match b.block.stmts.as_slice() {
                            [syn::Stmt::Expr(inner, None)] if b.attrs.is_empty() && b.label.is_none() => x = inner,
                            _ => break,
                        }
                    }
                    if let Expr::MethodCall(c) = x {
                        if c.method == "clone" && c.args.is_empty() && c.turbofish.is_none() && is_place(&c.receiver) {
                            *a = (*c.receiver).clone();
                        }
                    }
                }
                // (codegen loop 6) `*x` of a name is written as `x`: a reference is written as
                // what it refers to (but for `{:p}`, its address)
                let pointer = matches!(args.iter().nth(at), Some(Expr::Lit(ExprLit { lit: Lit::Str(l), .. })) if l.value().contains(":p"));
                if !pointer {
                    for a in args.iter_mut().skip(at + 1) {
                        let mut x = &*a;
                        while let Expr::Paren(p) = x {
                            x = &p.expr;
                        }
                        if let Expr::Unary(u) = x {
                            if matches!(u.op, UnOp::Deref(_)) && matches!(&*u.expr, Expr::Path(p) if p.path.get_ident().is_some()) {
                                *a = (*u.expr).clone();
                            }
                        }
                    }
                }
                // a text made to be written where every hole is a plain `{}`: written as it
                // is (`x.to_string()` writes what `x` does)
                let plain_holes = match args.iter().nth(at) {
                    Some(Expr::Lit(ExprLit { lit: Lit::Str(l), .. })) => {
                        let v = l.value();
                        let mut ok = true;
                        let mut it = v.chars().peekable();
                        while let Some(c) = it.next() {
                            if c == '{' {
                                if it.peek() == Some(&'{') {
                                    it.next();
                                    continue;
                                }
                                let hole: String = it.by_ref().take_while(|c| *c != '}').collect();
                                ok &= !hole.contains(':');
                            }
                        }
                        ok
                    }
                    _ => false,
                };
                if plain_holes {
                    for a in args.iter_mut().skip(at + 1) {
                        if let Expr::MethodCall(mc) = a {
                            if mc.method == "to_string" && mc.args.is_empty() && mc.turbofish.is_none() {
                                *a = (*mc.receiver).clone();
                            }
                        }
                    }
                }
                inline_names(&mut args, at);
                m.tokens = args.into_token_stream();
            }
            "matches" => {
                let parsed = m.parse_body_with(|input: syn::parse::ParseStream| {
                    let mut e: Expr = input.parse()?;
                    let _: Token![,] = input.parse()?;
                    let p = syn::Pat::parse_multi_with_leading_vert(input)?;
                    let _: Option<Token![,]> = input.parse()?;
                    if !input.is_empty() {
                        return Err(input.error("more"));
                    }
                    Tidy.visit_expr_mut(&mut e);
                    Ok(quote!(#e, #p))
                });
                if let Ok(t) = parsed {
                    m.tokens = t;
                }
            }
            "assert" => {
                if let Ok(mut e) = m.parse_body::<Expr>() {
                    self.visit_expr_mut(&mut e);
                    m.tokens = e.into_token_stream();
                }
            }
            _ => {}
        }
    }
}

/// `<T>::f` as `T::f`: `T`'s arguments left out where they are all types and the call's
/// arguments give them, else written `T::<A>::f`.
fn unqualify(p: &mut syn::ExprPath, given: bool) {
    let Some(q) = &p.qself else { return };
    if q.position != 0 || p.path.leading_colon.is_none() {
        return;
    }
    let syn::Type::Path(tp) = &*q.ty else { return };
    if tp.qself.is_some() {
        return;
    }
    let mut path = tp.path.clone();
    if let Some(last) = path.segments.last_mut() {
        if let syn::PathArguments::AngleBracketed(a) = &mut last.arguments {
            let all_types = a
                .args
                .iter()
                .all(|g| matches!(g, syn::GenericArgument::Type(_)));
            if given && all_types {
                last.arguments = syn::PathArguments::None;
            } else {
                a.colon2_token = Some(Default::default());
            }
        }
    }
    for seg in std::mem::take(&mut p.path.segments) {
        path.segments.push(seg);
    }
    p.qself = None;
    p.path = path;
}

/// In a `fn` that returns a number, the literals it returns without their suffix: the
/// return type gives it (`128.. => 127`).
fn tail_literals(out: &syn::ReturnType, b: &mut syn::Block) {
    let syn::ReturnType::Type(_, t) = out else {
        return;
    };
    let syn::Type::Path(tp) = &**t else { return };
    if !tp
        .path
        .get_ident()
        .is_some_and(|i| SCALARS.contains(&i.to_string().as_str()))
    {
        return;
    }
    fn tail(e: &mut Expr) {
        match e {
            Expr::Match(m) => {
                for a in &mut m.arms {
                    tail(&mut a.body);
                }
            }
            Expr::If(i) => {
                tail_block(&mut i.then_branch);
                if let Some((_, e)) = &mut i.else_branch {
                    tail(e);
                }
            }
            Expr::Block(b) => tail_block(&mut b.block),
            e => {
                if let Some(l) = lit_mut(e) {
                    unsuffixed(l);
                }
            }
        }
    }
    fn tail_block(b: &mut syn::Block) {
        if let Some(syn::Stmt::Expr(e, None)) = b.stmts.last_mut() {
            tail(e);
        }
    }
    tail_block(b);
}

/// How many operations an expression makes, where it is a plain one (`None` for a choice,
/// a block, a closure, a macro, anything else).
fn ops(e: &Expr) -> Option<usize> {
    // (round 5) an alternative's value read by matching again, `match &x { E::V(l) => l, _ =>
    // unreachable!(…) }`, is a read of `x` (the arm it is read in binds it: `arm_reads`)
    if let Some((x, _, _)) = alternative_read(e) {
        return ops(x);
    }
    Some(match e {
        Expr::Lit(_) | Expr::Path(_) => 0,
        Expr::Field(f) => ops(&f.base)?,
        Expr::Reference(r) => ops(&r.expr)?,
        Expr::Paren(p) => ops(&p.expr)?,
        Expr::Cast(c) => ops(&c.expr)?,
        Expr::Unary(u) => 1 + ops(&u.expr)?,
        Expr::Binary(b) => 1 + ops(&b.left)? + ops(&b.right)?,
        Expr::MethodCall(m) => {
            1 + ops(&m.receiver)? + m.args.iter().map(ops).sum::<Option<usize>>()?
        }
        Expr::Call(c) => {
            if !matches!(&*c.func, Expr::Path(_)) {
                return None;
            }
            1 + c.args.iter().map(ops).sum::<Option<usize>>()?
        }
        _ => return None,
    })
}

/// A private step of a struct with no cell (`fn s41(&self) -> i32 { self.inputs.was.0 + 1
/// }`): one expression of the struct, read once, or one operation however often it is read,
/// is written where it is read (`self.s41()` is `self.inputs.was.0 + 1`), as a person
/// writes work no field names. Whether anything was.
fn inline_private_steps(im: &mut syn::ItemImpl) -> bool {
    if !INLINING.with(|i| i.get()) {
        return false;
    }
    // the private `fn name(&self) -> T { e }`s, with their expressions
    let mut steps: Vec<(String, Expr)> = Vec::new();
    for it in &im.items {
        let syn::ImplItem::Fn(f) = it else { continue };
        if !matches!(f.vis, syn::Visibility::Inherited) || f.sig.inputs.len() != 1 || !f.sig.generics.params.is_empty() {
            continue;
        }
        if !matches!(f.sig.inputs.first(), Some(syn::FnArg::Receiver(r)) if r.reference.is_some() && r.mutability.is_none()) {
            continue;
        }
        let [syn::Stmt::Expr(body, None)] = f.block.stmts.as_slice() else { continue };
        // (a cell's getter reads its cell: it stays)
        let mut ids = std::collections::BTreeSet::new();
        crate::token_idents(body.to_token_stream(), &mut ids);
        let name = f.sig.ident.to_string();
        if ids.contains(&name) || ids.contains("get_or_init") || ids.contains("return") {
            continue;
        }
        steps.push((name, body.clone()));
    }
    if steps.is_empty() {
        return false;
    }
    // how many times each is read
    struct Reads<'a>(&'a [(String, Expr)], std::collections::BTreeMap<String, usize>);
    impl VisitMut for Reads<'_> {
        fn visit_expr_method_call_mut(&mut self, m: &mut syn::ExprMethodCall) {
            visit_mut::visit_expr_method_call_mut(self, m);
            if m.args.is_empty() && matches!(&*m.receiver, Expr::Path(p) if p.path.is_ident("self")) {
                if self.0.iter().any(|s| m.method == s.0) {
                    *self.1.entry(m.method.to_string()).or_default() += 1;
                }
            }
        }
        fn visit_macro_mut(&mut self, mac: &mut syn::Macro) {
            // (read in a macro's arguments: it stays)
            let mut n = std::collections::BTreeSet::new();
            crate::token_idents(mac.tokens.clone(), &mut n);
            for s in self.0 {
                if n.contains(&s.0) {
                    *self.1.entry(s.0.clone()).or_default() += 1000;
                }
            }
        }
    }
    let mut reads = Reads(&steps, Default::default());
    reads.visit_item_impl_mut(im);
    let reads = reads.1;
    let inline: Vec<(String, Expr)> = steps
        .into_iter()
        .filter(|(n, e)| {
            let k = reads.get(n).copied().unwrap_or(0);
            k == 1 || (k > 1 && k < 1000 && ops(e).is_some_and(|o| o <= 1))
        })
        .collect();
    if inline.is_empty() {
        return false;
    }
    struct Inline<'a>(&'a [(String, Expr)], bool);
    impl VisitMut for Inline<'_> {
        fn visit_expr_mut(&mut self, e: &mut Expr) {
            visit_mut::visit_expr_mut(self, e);
            let Expr::MethodCall(m) = e else { return };
            if !m.args.is_empty() || !matches!(&*m.receiver, Expr::Path(p) if p.path.is_ident("self")) {
                return;
            }
            if let Some((_, body)) = self.0.iter().find(|s| m.method == s.0) {
                *e = Expr::Paren(syn::ExprParen { attrs: Vec::new(), paren_token: Default::default(), expr: Box::new(body.clone()) });
                self.1 = true;
            }
        }
        fn visit_macro_mut(&mut self, _: &mut syn::Macro) {}
    }
    let mut v = Inline(&inline, false);
    // (each step's own body first, so a step read by another is written out in it)
    for _ in 0..inline.len() {
        v.visit_item_impl_mut(im);
    }
    let gone: std::collections::BTreeSet<&str> = inline.iter().map(|s| s.0.as_str()).collect();
    im.items.retain(|it| !matches!(it, syn::ImplItem::Fn(f) if gone.contains(f.sig.ident.to_string().as_str())));
    v.1
}

/// (round 5) A private associated `fn` of one expression (`fn test(x: &T) -> bool { … }`),
/// called once (`Self::test(&v)`), each parameter read once and given a place: written where
/// it is called, as a person writes a test only one `new` makes.
fn inline_assoc_once(items: &mut [syn::Item]) {
    // the calls `Self::f(…)` and `T::f(…)` of every item, by `f`
    struct Calls(std::collections::BTreeMap<String, usize>);
    impl VisitMut for Calls {
        fn visit_expr_call_mut(&mut self, c: &mut syn::ExprCall) {
            if let Expr::Path(p) = &*c.func {
                if p.path.segments.len() == 2 {
                    *self.0.entry(p.path.segments[1].ident.to_string()).or_default() += 1;
                }
            }
            visit_mut::visit_expr_call_mut(self, c);
        }
        fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
            let mut n = std::collections::BTreeSet::new();
            crate::token_idents(m.tokens.clone(), &mut n);
            for i in n {
                *self.0.entry(i).or_default() += 2;
            }
        }
    }
    let mut calls = Calls(Default::default());
    for it in items.iter() {
        calls.visit_item_mut(&mut it.clone());
    }
    for it in items.iter_mut() {
        let syn::Item::Impl(im) = it else { continue };
        if im.trait_.is_some() {
            continue;
        }
        let mut small: Vec<(String, Vec<String>, Expr)> = Vec::new();
        for ii in &im.items {
            let syn::ImplItem::Fn(f) = ii else { continue };
            let name = f.sig.ident.to_string();
            if !matches!(f.vis, syn::Visibility::Inherited)
                || calls.0.get(&name) != Some(&1)
                || !f.sig.generics.params.is_empty()
                || f.sig.inputs.iter().any(|a| matches!(a, syn::FnArg::Receiver(_)))
            {
                continue;
            }
            let [syn::Stmt::Expr(body, None)] = f.block.stmts.as_slice() else { continue };
            let params: Option<Vec<String>> = f
                .sig
                .inputs
                .iter()
                .map(|a| match a {
                    syn::FnArg::Typed(t) => match &*t.pat {
                        syn::Pat::Ident(pi) if pi.by_ref.is_none() && pi.mutability.is_none() => Some(pi.ident.to_string()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            let Some(params) = params else { continue };
            let mut inner = std::collections::BTreeSet::new();
            crate::token_idents(body.to_token_stream(), &mut inner);
            if inner.contains(&name) || inner.contains("let") || inner.contains("return") {
                continue;
            }
            small.push((name, params, body.clone()));
        }
        for (name, params, body) in small {
            struct One<'a>(&'a str, &'a [String], &'a Expr, bool);
            impl VisitMut for One<'_> {
                fn visit_expr_mut(&mut self, e: &mut Expr) {
                    visit_mut::visit_expr_mut(self, e);
                    let Expr::Call(c) = e else { return };
                    let Expr::Path(p) = &*c.func else { return };
                    if p.path.segments.len() != 2 || p.path.segments[0].ident != "Self" || p.path.segments[1].ident != self.0 {
                        return;
                    }
                    let args: Vec<Expr> = c.args.iter().cloned().collect();
                    if args.len() != self.1.len() || !args.iter().all(is_place) {
                        return;
                    }
                    // (the arguments' names are not the body's own)
                    let mut in_args = std::collections::BTreeSet::new();
                    for a in &args {
                        crate::token_idents(a.to_token_stream(), &mut in_args);
                    }
                    let mut in_body = std::collections::BTreeSet::new();
                    crate::token_idents(self.2.to_token_stream(), &mut in_body);
                    for p in self.1 {
                        in_body.remove(p);
                    }
                    if in_args.iter().any(|n| in_body.contains(n)) {
                        return;
                    }
                    let mut b = self.2.clone();
                    Subst(self.1, &args).visit_expr_mut(&mut b);
                    *e = Expr::Paren(syn::ExprParen { attrs: vec![], paren_token: Default::default(), expr: Box::new(b) });
                    self.3 = true;
                }
            }
            let mut v = One(&name, &params, &body, false);
            v.visit_item_impl_mut(im);
            if v.3 {
                im.items.retain(|ii| !matches!(ii, syn::ImplItem::Fn(f) if f.sig.ident == name));
            }
        }
    }
}

/// A parameter of a private `fn` that every call gives the same named value (`inputs.ids`,
/// `&inputs.ids`, `inputs.ids.as_slice()`) is named as that value (`ids`, not `p0`), when
/// the `fn` names nothing else so.
fn params_named_as_given(items: &mut [syn::Item]) {
    fn given_name(e: &Expr) -> Option<String> {
        match e {
            Expr::Reference(r) => given_name(&r.expr),
            Expr::Paren(p) => given_name(&p.expr),
            Expr::Unary(u) if matches!(u.op, UnOp::Deref(_)) => given_name(&u.expr),
            Expr::MethodCall(m) if m.args.is_empty() && ["as_slice", "clone", "as_str"].contains(&m.method.to_string().as_str()) => {
                given_name(&m.receiver)
            }
            // (a name as spelt: a keyword's raw `r#` is not part of it, and a parameter is not
            // named for one)
            Expr::Field(f) => match &f.member {
                syn::Member::Named(n) => Some(n.to_string().trim_start_matches("r#").to_string()),
                _ => None,
            },
            Expr::Path(p) => p.path.get_ident().map(|i| i.to_string().trim_start_matches("r#").to_string()).filter(|n| n != "self"),
            _ => None,
        }
    }
    // each call of each `fn` by name: the names its arguments give
    struct Calls(std::collections::BTreeMap<String, Vec<Vec<Option<String>>>>);
    impl VisitMut for Calls {
        fn visit_item_mod_mut(&mut self, _: &mut syn::ItemMod) {}
        fn visit_expr_call_mut(&mut self, c: &mut syn::ExprCall) {
            visit_mut::visit_expr_call_mut(self, c);
            if let Expr::Path(p) = &*c.func {
                if let Some(id) = p.path.get_ident() {
                    self.0.entry(id.to_string()).or_default().push(c.args.iter().map(given_name).collect());
                }
            }
        }
    }
    let mut calls = Calls(Default::default());
    let mut all = TokenStream::new();
    for it in items.iter_mut() {
        calls.visit_item_mut(it);
        all.extend(it.to_token_stream());
    }
    for it in items.iter_mut() {
        let syn::Item::Fn(f) = it else { continue };
        if !matches!(f.vis, syn::Visibility::Inherited) {
            continue;
        }
        let fname = f.sig.ident.to_string();
        let Some(cs) = calls.0.get(&fname) else { continue };
        // (named only where it is called)
        if crate::ident_count(all.clone(), &fname) != 1 + cs.len() {
            continue;
        }
        let mut whole = f.to_token_stream();
        let mut renamed = false;
        let params: Vec<String> = f
            .sig
            .inputs
            .iter()
            .map(|a| match a {
                syn::FnArg::Typed(t) => match &*t.pat {
                    syn::Pat::Ident(pi) => pi.ident.to_string(),
                    _ => String::new(),
                },
                _ => String::new(),
            })
            .collect();
        for (k, p) in params.iter().enumerate() {
            if p.is_empty() {
                continue;
            }
            let given: Vec<Option<&String>> = cs.iter().map(|c| c.get(k).and_then(|x| x.as_ref())).collect();
            let Some(Some(want)) = given.first().cloned() else { continue };
            if want == p || !given.iter().all(|g| *g == Some(want)) {
                continue;
            }
            // (not when the `fn` names it already, or a format text names the parameter)
            let in_text = whole.to_string().contains(&format!("{{{p}"));
            if crate::ident_count(whole.clone(), want) > 0 || crate::post::is_keyword(want) || in_text {
                continue;
            }
            whole = rename(whole, p, want);
            renamed = true;
        }
        if renamed {
            if let Ok(nf) = syn::parse2::<syn::ItemFn>(whole) {
                *f = nf;
            }
        }
    }
}

/// A private `fn` of a module that takes a list a store keeps (`&VecList<T>`, `&PoolVec<T,
/// N>`) and only walks it, counts it or reads it as a slice takes the slice (`&[T]`, as
/// clippy's `ptr_arg` asks of a `&Vec`): each call gives `xs.as_slice()` (README,
/// "Conventions").
fn slice_params(items: &mut [syn::Item]) {
    use proc_macro2::{Delimiter, TokenTree};
    // the member type of a store of a list, from its type as written
    fn member_of(t: &syn::Type) -> Option<syn::Type> {
        let syn::Type::Reference(r) = t else { return None };
        if r.mutability.is_some() {
            return None;
        }
        let syn::Type::Path(tp) = &*r.elem else { return None };
        let segs: Vec<String> = tp.path.segments.iter().map(|s| s.ident.to_string()).collect();
        let last = tp.path.segments.last()?;
        let store = matches!(last.ident.to_string().as_str(), "VecList" | "PoolVec")
            && (segs.len() == 1 || segs.first().is_some_and(|f| f == "graph_std"));
        if !store {
            return None;
        }
        let syn::PathArguments::AngleBracketed(a) = &last.arguments else { return None };
        match a.args.first() {
            Some(syn::GenericArgument::Type(m)) => Some(m.clone()),
            _ => None,
        }
    }
    // whether every read of `name` is `name.m(…)` with `m` a method a slice has
    fn slice_only(ts: TokenStream, name: &str) -> bool {
        let v: Vec<TokenTree> = ts.into_iter().collect();
        v.iter().enumerate().all(|(i, t)| match t {
            TokenTree::Ident(id) if id == name => {
                matches!(v.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '.')
                    && matches!(v.get(i + 2), Some(TokenTree::Ident(m)) if ["iter", "len", "is_empty", "as_slice"].contains(&m.to_string().as_str()))
                    && matches!(v.get(i + 3), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis)
            }
            TokenTree::Group(g) => slice_only(g.stream(), name),
            _ => true,
        })
    }
    // `name.as_slice()` as `name`
    fn unslice(ts: TokenStream, name: &str) -> TokenStream {
        let v: Vec<TokenTree> = ts.into_iter().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < v.len() {
            match &v[i] {
                TokenTree::Ident(id)
                    if id == name
                        && matches!(v.get(i + 2), Some(TokenTree::Ident(m)) if m == "as_slice")
                        && matches!(v.get(i + 3), Some(TokenTree::Group(g)) if g.stream().is_empty()) =>
                {
                    out.push(v[i].clone());
                    i += 4;
                    continue;
                }
                TokenTree::Group(g) => {
                    let mut ng = proc_macro2::Group::new(g.delimiter(), unslice(g.stream(), name));
                    ng.set_span(g.span());
                    out.push(TokenTree::Group(ng));
                }
                t => out.push(t.clone()),
            }
            i += 1;
        }
        out.into_iter().collect()
    }
    // (a `fn` named other than in a call, `.map(f)` or in a macro, keeps its parameters)
    struct Called(std::collections::BTreeMap<String, usize>);
    impl VisitMut for Called {
        fn visit_item_mod_mut(&mut self, _: &mut syn::ItemMod) {}
        fn visit_expr_call_mut(&mut self, c: &mut syn::ExprCall) {
            visit_mut::visit_expr_call_mut(self, c);
            if let Expr::Path(p) = &*c.func {
                if let Some(id) = p.path.get_ident() {
                    *self.0.entry(id.to_string()).or_default() += 1;
                }
            }
        }
    }
    let mut called = Called(Default::default());
    let mut all = TokenStream::new();
    for it in items.iter_mut() {
        called.visit_item_mut(it);
        all.extend(it.to_token_stream());
    }
    // each `fn` and the positions of its parameters that become slices
    let mut changed: Vec<(String, Vec<usize>)> = Vec::new();
    for it in items.iter_mut() {
        let syn::Item::Fn(f) = it else { continue };
        if !matches!(f.vis, syn::Visibility::Inherited) || !f.sig.generics.params.is_empty() {
            continue;
        }
        let fname = f.sig.ident.to_string();
        if crate::ident_count(all.clone(), &fname) != 1 + called.0.get(&fname).copied().unwrap_or(0) {
            continue;
        }
        let mut at = Vec::new();
        let body = f.block.to_token_stream();
        for (k, a) in f.sig.inputs.iter_mut().enumerate() {
            let syn::FnArg::Typed(pt) = a else { continue };
            let syn::Pat::Ident(pi) = &*pt.pat else { continue };
            let Some(m) = member_of(&pt.ty) else { continue };
            let name = pi.ident.to_string();
            if !slice_only(body.clone(), &name) {
                continue;
            }
            pt.ty = Box::new(syn::parse_quote!(&[#m]));
            at.push((k, name));
        }
        if at.is_empty() {
            continue;
        }
        let mut b = f.block.to_token_stream();
        for (_, n) in &at {
            b = unslice(b, n);
        }
        match syn::parse2::<syn::Block>(b) {
            Ok(nb) => *f.block = nb,
            Err(_) => continue,
        }
        changed.push((f.sig.ident.to_string(), at.into_iter().map(|x| x.0).collect()));
    }
    if changed.is_empty() {
        return;
    }
    // each call gives the slice
    struct Calls<'a>(&'a [(String, Vec<usize>)]);
    impl VisitMut for Calls<'_> {
        fn visit_item_mod_mut(&mut self, _: &mut syn::ItemMod) {}
        fn visit_expr_call_mut(&mut self, c: &mut syn::ExprCall) {
            visit_mut::visit_expr_call_mut(self, c);
            let Expr::Path(p) = &*c.func else { return };
            let Some(id) = p.path.get_ident() else { return };
            let Some((_, at)) = self.0.iter().find(|x| *id == x.0) else { return };
            for (k, a) in c.args.iter_mut().enumerate() {
                if !at.contains(&k) {
                    continue;
                }
                let place: Expr = match &*a {
                    Expr::Reference(r) if r.mutability.is_none() => (*r.expr).clone(),
                    other => syn::parse_quote!((*#other)),
                };
                *a = syn::parse_quote!(#place.as_slice());
            }
        }
    }
    for it in items.iter_mut() {
        Calls(&changed).visit_item_mut(it);
    }
}

const SCALARS: &[&str] = &[
    "f64", "f32", "bool", "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128",
    "usize", "isize", "char",
];

/// A free `fn` of a module that is one operation (or one call) on its parameters, with a
/// number or a Bool for a result, written where it is called; dropped when nothing else
/// calls it. A person names work worth a name, not `a * 2.0`.
///
/// A struct's condition the generator cannot name for what it tests (`IN_PLACE`), one
/// expression called from one place, is written there too, when each parameter
/// is read once in it and each argument is a place (`inputs.ids`, `&inputs.sel`): a test of
/// the inputs a struct's `new` makes is read where it is made (`if
/// !inputs.ids.as_slice().contains(&inputs.sel)`).
pub(crate) fn inline_small_fns(items: &mut Vec<syn::Item>) -> bool {
    // how many times each name is called, and by which item
    struct Count(std::collections::BTreeMap<String, usize>);
    impl VisitMut for Count {
        fn visit_expr_call_mut(&mut self, c: &mut syn::ExprCall) {
            if let Expr::Path(p) = &*c.func {
                if let Some(id) = p.path.segments.last().map(|s| &s.ident) {
                    *self.0.entry(id.to_string()).or_default() += 1;
                }
            }
            visit_mut::visit_expr_call_mut(self, c);
        }
        fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
            // (called in a macro: not inlined)
            let mut n = std::collections::BTreeSet::new();
            called_in_macro(m.tokens.clone(), &mut n);
            for i in n {
                *self.0.entry(i).or_default() += 2;
            }
        }
    }
    let mut counts = Count(Default::default());
    for it in items.clone().iter_mut() {
        counts.visit_item_mut(it);
    }
    let counts = counts.0;
    // (name, parameters, body, whether it is inlined only where its arguments are places)
    let mut small: Vec<(String, Vec<String>, Expr)> = Vec::new();
    let mut once: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for it in items.iter() {
        let syn::Item::Fn(f) = it else { continue };
        let ret_scalar = match &f.sig.output {
            syn::ReturnType::Type(_, t) => match &**t {
                syn::Type::Path(tp) => tp
                    .path
                    .get_ident()
                    .is_some_and(|i| SCALARS.contains(&i.to_string().as_str())),
                _ => false,
            },
            _ => false,
        };
        let name_here = f.sig.ident.to_string();
        let in_place_once = counts.get(&name_here) == Some(&1)
            && matches!(f.vis, syn::Visibility::Inherited)
            && IN_PLACE.with(|s| s.borrow().contains(&name_here));
        // (only the expansion's own helpers: a `fn` the program exports stays)
        if !(ret_scalar || in_place_once)
            || !matches!(f.vis, syn::Visibility::Inherited)
            || !f.sig.generics.params.is_empty()
            || f.sig.asyncness.is_some()
            || f.sig.unsafety.is_some()
        {
            continue;
        }
        // (a macro alone, `matches!(…)`, is a statement of its own to `syn`)
        let as_expr;
        let body = match f.block.stmts.as_slice() {
            [syn::Stmt::Expr(body, None)] => body,
            [syn::Stmt::Macro(m)] if m.semi_token.is_none() && m.attrs.is_empty() => {
                as_expr = Expr::Macro(syn::ExprMacro { attrs: Vec::new(), mac: m.mac.clone() });
                &as_expr
            }
            _ => continue,
        };
        // (a block of one expression is that expression)
        let mut body = body;
        while let Expr::Block(b) = body {
            match b.block.stmts.as_slice() {
                [syn::Stmt::Expr(inner, None)] if b.attrs.is_empty() && b.label.is_none() => body = inner,
                _ => break,
            }
        }
        let called_once = in_place_once;
        let few = ret_scalar && ops(body).is_some_and(|n| n <= 1);
        if !few && !called_once {
            continue;
        }
        let params: Option<Vec<String>> = f
            .sig
            .inputs
            .iter()
            .map(|a| match a {
                syn::FnArg::Typed(t) => match &*t.pat {
                    syn::Pat::Ident(pi) if pi.by_ref.is_none() && pi.mutability.is_none() => {
                        Some(pi.ident.to_string())
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let Some(params) = params else { continue };
        // (a parameter a format string names in its holes, `{n:>4}`, is not an argument to
        // put in its place)
        fn named_in_text(ts: TokenStream, ps: &[String]) -> bool {
            ts.into_iter().any(|t| match t {
                proc_macro2::TokenTree::Literal(l) => {
                    let s = l.to_string();
                    ps.iter().any(|p| s.contains(&format!("{{{p}}}")) || s.contains(&format!("{{{p}:")))
                }
                proc_macro2::TokenTree::Group(g) => named_in_text(g.stream(), ps),
                _ => false,
            })
        }
        if named_in_text(body.to_token_stream(), &params) {
            continue;
        }
        let name = f.sig.ident.to_string();
        let mut inner = std::collections::BTreeSet::new();
        crate::token_idents(body.to_token_stream(), &mut inner);
        if inner.contains(&name) {
            continue;
        }
        if !few {
            // one expression with no statements of its own (a test that needs `let`s reads
            // better as a `fn`)
            if matches!(body, Expr::Block(_)) || inner.contains("let") {
                continue;
            }
            // (a parameter may be read more than once: each argument is a place, or the
            // slice a place keeps, so nothing is worked out twice; codegen loop 6)
            once.insert(name.clone());
        }
        small.push((name, params, body.clone()));
    }
    if small.is_empty() {
        return false;
    }
    struct Inline<'a>(&'a [(String, Vec<String>, Expr)], &'a std::collections::BTreeSet<String>, bool);
    impl VisitMut for Inline<'_> {
        // (a module's names are its own: a call there is to its own `fn` of that name)
        fn visit_item_mod_mut(&mut self, _: &mut syn::ItemMod) {}

        fn visit_expr_mut(&mut self, e: &mut Expr) {
            visit_mut::visit_expr_mut(self, e);
            let Expr::Call(c) = e else { return };
            let Expr::Path(p) = &*c.func else { return };
            let Some(id) = p.path.get_ident() else { return };
            let Some((name, params, body)) = self.0.iter().find(|s| *id == s.0) else {
                return;
            };
            if params.len() != c.args.len() {
                return;
            }
            let args: Vec<Expr> = c.args.iter().cloned().collect();
            if self.1.contains(name) {
                // only places, and no name of theirs bound in the body
                let mut in_args = std::collections::BTreeSet::new();
                for a in &args {
                    // (a place, or the slice a place keeps: nothing is made or worked out)
                    let slice_of_place = matches!(a, Expr::MethodCall(m)
                        if m.method == "as_slice" && m.args.is_empty() && is_place(&m.receiver));
                    if !is_place(a) && !slice_of_place {
                        return;
                    }
                    crate::token_idents(a.to_token_stream(), &mut in_args);
                }
                // (the parameters are what the arguments replace)
                let mut in_body = std::collections::BTreeSet::new();
                crate::token_idents(body.to_token_stream(), &mut in_body);
                for p in params {
                    in_body.remove(p);
                }
                if in_args.iter().any(|n| in_body.contains(n)) {
                    return;
                }
            }
            let mut b = body.clone();
            Subst(params, &args).visit_expr_mut(&mut b);
            Tidy.visit_expr_mut(&mut b);
            *e = b;
            self.2 = true;
        }
    }
    let mut inlined = false;
    for it in items.iter_mut() {
        if let syn::Item::Fn(f) = it {
            if small.iter().any(|s| f.sig.ident == s.0) {
                continue;
            }
        }
        let mut v = Inline(&small, &once, false);
        v.visit_item_mut(it);
        inlined |= v.2;
    }
    // what nothing calls any more
    struct Calls(std::collections::BTreeSet<String>);
    impl VisitMut for Calls {
        // (a `fn` named as a value, `.map(f)`, is named too)
        fn visit_expr_path_mut(&mut self, p: &mut syn::ExprPath) {
            if let Some(id) = p.path.segments.last().map(|s| &s.ident) {
                self.0.insert(id.to_string());
            }
            visit_mut::visit_expr_path_mut(self, p);
        }
        fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
            called_in_macro(m.tokens.clone(), &mut self.0);
        }
    }
    let mut calls = Calls(Default::default());
    for it in items.iter_mut() {
        if let syn::Item::Fn(f) = it {
            if small.iter().any(|s| f.sig.ident == s.0) {
                continue;
            }
        }
        calls.visit_item_mut(it);
    }
    let named = calls.0;
    items.retain(|it| match it {
        syn::Item::Fn(f) => {
            let n = f.sig.ident.to_string();
            !small.iter().any(|s| s.0 == n) || named.contains(&n)
        }
        _ => true,
    });
    inlined
}

/// The names a macro's arguments call (`f(…)`): a bare name (`cells [names, at]`, the
/// struct's cells) is not a `fn` called.
fn called_in_macro(ts: TokenStream, out: &mut std::collections::BTreeSet<String>) {
    use proc_macro2::{Delimiter, TokenTree};
    let v: Vec<TokenTree> = ts.into_iter().collect();
    for (i, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(id) if matches!(v.get(i + 1), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis) => {
                out.insert(id.to_string());
            }
            TokenTree::Group(g) => called_in_macro(g.stream(), out),
            _ => {}
        }
    }
}

/// The name `let name … = …;` binds.
pub(crate) fn own_let_name(ts: &TokenStream) -> Option<String> {
    use proc_macro2::TokenTree;
    let mut it = ts.clone().into_iter();
    match (it.next(), it.next()) {
        (Some(TokenTree::Ident(l)), Some(TokenTree::Ident(n))) if l == "let" => Some(n.to_string()),
        _ => None,
    }
}

/// Whether these tokens are a value read where it is (`is_place`).
pub(crate) fn is_place_tokens(ts: &TokenStream) -> bool {
    syn::parse2::<Expr>(ts.clone()).is_ok_and(|e| is_place(&e))
}

/// `x.as_slice()` of a place `x`: a list read where it is kept, as a slice (nothing made).
pub(crate) fn is_slice_of_place(ts: &TokenStream) -> bool {
    syn::parse2::<Expr>(ts.clone()).is_ok_and(|e| {
        matches!(&e, Expr::MethodCall(m) if m.method == "as_slice" && m.args.is_empty() && is_place(&m.receiver))
    })
}

/// `{ let x = e; tail }` where `tail` reads `x` once, outside any closure, and `e` is a
/// method call on a place (`m.get(k)`): `tail` with `e` in place of `x`, as a person writes
/// `m.get(k).is_some()`.
fn let_read_once(b: &mut syn::Block) {
    let [syn::Stmt::Local(l), syn::Stmt::Expr(tail, None)] = b.stmts.as_slice() else {
        return;
    };
    // (`let x: T = …`: the type said is the value's)
    let pat = match &l.pat {
        syn::Pat::Type(pt) => &*pt.pat,
        p => p,
    };
    let (syn::Pat::Ident(pi), Some(init)) = (pat, &l.init) else { return };
    if pi.by_ref.is_some() || pi.mutability.is_some() || init.diverge.is_some() || !l.attrs.is_empty() {
        return;
    }
    // (a block of one expression is that expression)
    let mut value = &*init.expr;
    while let Expr::Block(bl) = value {
        match bl.block.stmts.as_slice() {
            [syn::Stmt::Expr(inner, None)] if bl.attrs.is_empty() && bl.label.is_none() => value = inner,
            _ => break,
        }
    }
    // a method of a place, or a few operations with no block, loop or closure of their own
    // (the expansion's work has no effects: written where it is read, it is worked out once,
    // as it was)
    let plain = match value {
        Expr::MethodCall(m) => is_place(&m.receiver) && m.args.iter().all(|a| is_place(a) || matches!(a, Expr::Lit(_))),
        _ => false,
    };
    if !plain && ops(value).is_none_or(|n| n > 3) {
        return;
    }
    let value = value.clone();
    let name = pi.ident.to_string();
    if crate::ident_count(tail.to_token_stream(), &name) != 1 {
        return;
    }
    struct InClosure<'a>(&'a str, bool);
    impl<'a> syn::visit::Visit<'a> for InClosure<'_> {
        fn visit_expr_closure(&mut self, c: &'a syn::ExprClosure) {
            if crate::ident_count(c.body.to_token_stream(), self.0) > 0 {
                self.1 = true;
            }
        }
    }
    let mut ic = InClosure(&name, false);
    syn::visit::Visit::visit_expr(&mut ic, tail);
    if ic.1 {
        return;
    }
    // (not into a loop, where it would be worked out at each turn)
    let mut ids = std::collections::BTreeSet::new();
    crate::token_idents(tail.to_token_stream(), &mut ids);
    if !plain && ["for", "while", "loop"].iter().any(|k| ids.contains(*k)) {
        return;
    }
    let mut t = tail.clone();
    Subst(&[name], &[value]).visit_expr_mut(&mut t);
    b.stmts = vec![syn::Stmt::Expr(t, None)];
}

/// `{ …; let x = p.f; tail }` where `p.f` is a field of a name and `tail` reads `x` once:
/// `tail` with the field in place of `x` (a person writes `matches!(c.user, 3 | 5)`, not a
/// local of the field first). Read in a macro's arguments too.
fn let_of_field_read_once(b: &mut syn::Block) {
    loop {
        let n = b.stmts.len();
        if n < 2 {
            return;
        }
        let (syn::Stmt::Local(l), syn::Stmt::Expr(tail, None)) = (&b.stmts[n - 2], &b.stmts[n - 1]) else {
            return;
        };
        let pat = match &l.pat {
            syn::Pat::Type(pt) => &*pt.pat,
            p => p,
        };
        let (syn::Pat::Ident(pi), Some(init)) = (pat, &l.init) else { return };
        if pi.by_ref.is_some() || pi.mutability.is_some() || init.diverge.is_some() || !l.attrs.is_empty() {
            return;
        }
        fn field_chain(e: &Expr) -> bool {
            match e {
                Expr::Path(p) => p.path.get_ident().is_some(),
                Expr::Field(f) => field_chain(&f.base),
                _ => false,
            }
        }
        if !matches!(&*init.expr, Expr::Field(_)) || !field_chain(&init.expr) {
            return;
        }
        let name = pi.ident.to_string();
        let tail_ts = tail.to_token_stream();
        if read_count(tail_ts.clone(), &name) != 1 || crate::ident_count(tail_ts.clone(), &name) != 1 {
            return;
        }
        // (nor when a format string names it in a hole)
        fn in_text(ts: TokenStream, n: &str) -> bool {
            ts.into_iter().any(|t| match t {
                proc_macro2::TokenTree::Literal(l) => {
                    let s = l.to_string();
                    s.contains(&format!("{{{n}}}")) || s.contains(&format!("{{{n}:"))
                }
                proc_macro2::TokenTree::Group(g) => in_text(g.stream(), n),
                _ => false,
            })
        }
        if in_text(tail_ts.clone(), &name) {
            return;
        }
        let with = init.expr.to_token_stream();
        let Ok(t) = syn::parse2::<Expr>(read_as(tail_ts, &name, &with)) else { return };
        b.stmts.truncate(n - 2);
        b.stmts.push(syn::Stmt::Expr(t, None));
    }
}

/// `let x = e; s` where the statement after reads `x` once and nothing later reads it: `s`
/// with `e` in its place, when that works `e` out once, as before: `e` is a field or a method
/// of a name with places for arguments (`found.is_none()`, written in a macro's arguments
/// too), or `s` begins with `x` (`x && …`: worked out first, as it was). A person does not
/// name a value read once right after it is made (`let s152 = …; s152 && …`).
fn let_into_next(b: &mut syn::Block) {
    fn postfix(e: &Expr) -> bool {
        match e {
            Expr::Path(p) => p.path.get_ident().is_some(),
            Expr::Field(f) => postfix(&f.base),
            Expr::MethodCall(m) => postfix(&m.receiver) && m.args.iter().all(|a| is_place(a) || matches!(a, Expr::Lit(_))),
            _ => false,
        }
    }
    fn in_text(ts: TokenStream, n: &str) -> bool {
        ts.into_iter().any(|t| match t {
            proc_macro2::TokenTree::Literal(l) => {
                let s = l.to_string();
                s.contains(&format!("{{{n}}}")) || s.contains(&format!("{{{n}:"))
            }
            proc_macro2::TokenTree::Group(g) => in_text(g.stream(), n),
            _ => false,
        })
    }
    let mut k = 0;
    while k + 1 < b.stmts.len() {
        let syn::Stmt::Local(l) = &b.stmts[k] else {
            k += 1;
            continue;
        };
        let pat = match &l.pat {
            syn::Pat::Type(pt) => &*pt.pat,
            p => p,
        };
        let (syn::Pat::Ident(pi), Some(init)) = (pat, &l.init) else {
            k += 1;
            continue;
        };
        if pi.by_ref.is_some() || pi.mutability.is_some() || init.diverge.is_some() || !l.attrs.is_empty() {
            k += 1;
            continue;
        }
        let name = pi.ident.to_string();
        let next = b.stmts[k + 1].to_token_stream();
        let later: TokenStream = b.stmts[k + 2..].iter().map(|s| s.to_token_stream()).collect();
        let first = matches!(&b.stmts[k + 1], syn::Stmt::Expr(_, _))
            && matches!(next.clone().into_iter().next(), Some(proc_macro2::TokenTree::Ident(i)) if i == name);
        let ok = crate::ident_count(next.clone(), &name) == 1
            && read_count(next.clone(), &name) == 1
            && crate::ident_count(later, &name) == 0
            && !in_text(next.clone(), &name)
            && (postfix(&init.expr) || first);
        // (not into a closure or a loop, where it would be worked out again)
        let mut ids = std::collections::BTreeSet::new();
        crate::token_idents(next.clone(), &mut ids);
        let into_loop = !first && (["for", "while", "loop"].iter().any(|w| ids.contains(*w)) || next.to_string().contains('|'));
        // (a block's last expression keeps its temporaries until after the block's locals
        // are dropped: one that borrows a local of the block stays a `let`)
        let tail = k + 2 == b.stmts.len() && matches!(&b.stmts[k + 1], syn::Stmt::Expr(_, None));
        let borrows_local = tail && {
            let mut used = std::collections::BTreeSet::new();
            crate::token_idents(init.expr.to_token_stream(), &mut used);
            b.stmts[..k].iter().any(|st| match st {
                syn::Stmt::Local(l) => {
                    let mut bound = std::collections::BTreeSet::new();
                    crate::token_idents(l.pat.to_token_stream(), &mut bound);
                    bound.iter().any(|n| used.contains(n))
                }
                _ => false,
            })
        };
        if !ok || into_loop || borrows_local {
            k += 1;
            continue;
        }
        let e = &init.expr;
        // (parentheses only where an operator could bind into it)
        let tight = matches!(&**e, Expr::MethodCall(_) | Expr::Field(_) | Expr::Path(_) | Expr::Call(_) | Expr::Macro(_) | Expr::Lit(_) | Expr::Paren(_) | Expr::Index(_));
        let with = if tight { e.to_token_stream() } else { quote!((#e)) };
        let replaced = read_as(next, &name, &with);
        let parsed = match &b.stmts[k + 1] {
            // (an expression and its `;`, if it has one)
            syn::Stmt::Expr(e, semi) => {
                let ts = match semi {
                    Some(_) => {
                        let v: Vec<proc_macro2::TokenTree> = replaced.into_iter().collect();
                        v[..v.len() - 1].iter().cloned().collect()
                    }
                    None => replaced,
                };
                let _ = e;
                syn::parse2::<Expr>(ts).ok().map(|x| syn::Stmt::Expr(x, *semi))
            }
            _ => syn::parse2::<syn::Stmt>(replaced).ok(),
        };
        let Some(s) = parsed else {
            k += 1;
            continue;
        };
        b.stmts[k + 1] = s;
        b.stmts.remove(k);
    }
}

/// How many times a name is read in the tokens (not as a field: `x.name`).
fn read_count(ts: TokenStream, name: &str) -> usize {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.into_iter().collect();
    v.iter()
        .enumerate()
        .map(|(i, t)| match t {
            TokenTree::Ident(id) if id == name => {
                usize::from(!(i > 0 && matches!(&v[i - 1], TokenTree::Punct(p) if p.as_char() == '.')))
            }
            TokenTree::Group(g) => read_count(g.stream(), name),
            _ => 0,
        })
        .sum()
}

/// Each read of a name (not a field of that name) as `with`.
fn read_as(ts: TokenStream, name: &str, with: &TokenStream) -> TokenStream {
    use proc_macro2::{Group, TokenTree};
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out = Vec::new();
    for (i, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(id)
                if id == name && !(i > 0 && matches!(&v[i - 1], TokenTree::Punct(p) if p.as_char() == '.')) =>
            {
                out.extend(with.clone());
            }
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), read_as(g.stream(), name, with));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
            }
            t => out.push(t.clone()),
        }
    }
    out.into_iter().collect()
}

/// A value read where it is: a name, a field of one, a borrow or copy of one.
fn is_place(e: &Expr) -> bool {
    match e {
        Expr::Path(_) => true,
        Expr::Field(f) => is_place(&f.base),
        Expr::Reference(r) => is_place(&r.expr),
        Expr::Paren(p) => is_place(&p.expr),
        Expr::Unary(u) if matches!(u.op, UnOp::Deref(_)) => is_place(&u.expr),
        _ => false,
    }
}

/// A private free `fn` of a module that gives a value and that nothing else in it names is
/// not written (a step nothing reads took the `fn`s of its work with it); then those only it
/// named, and so on.
/// (codegen loop 6) A struct known whole, built in place in a `const` block (`const {
/// EmptyInput { expected: Cow::Borrowed("a port number") } }`), is a `const` of the module
/// named for its type (`EMPTY_INPUT`; rule 6), read where it was built.
fn name_known_structs(items: &mut Vec<syn::Item>) {
    struct Hoist(Vec<(String, syn::Ident, Expr)>);
    impl VisitMut for Hoist {
        fn visit_item_mod_mut(&mut self, _: &mut syn::ItemMod) {}
        fn visit_expr_mut(&mut self, e: &mut Expr) {
            if let Expr::Const(c) = e {
                if let [syn::Stmt::Expr(Expr::Struct(st), None)] = c.block.stmts.as_slice() {
                    if let (Some(ty), None) = (st.path.get_ident(), &st.qself) {
                        let base = crate::upper_snake(&ty.to_string());
                        let value = Expr::Struct(st.clone());
                        let key = value.to_token_stream().to_string();
                        let mut name = base.clone();
                        let mut k = 2;
                        loop {
                            match self.0.iter().find(|x| x.0 == name) {
                                Some(x) if x.2.to_token_stream().to_string() == key => break,
                                Some(_) => {
                                    name = format!("{base}_{k}");
                                    k += 1;
                                }
                                None => {
                                    self.0.push((name.clone(), ty.clone(), value.clone()));
                                    break;
                                }
                            }
                        }
                        let id = syn::Ident::new(&name, Span::call_site());
                        *e = syn::parse_quote!(#id);
                        return;
                    }
                }
            }
            visit_mut::visit_expr_mut(self, e);
        }
    }
    // (a name the module has already is not taken)
    let mut taken = std::collections::BTreeSet::new();
    for it in items.iter() {
        crate::token_idents(it.to_token_stream(), &mut taken);
    }
    let mut h = Hoist(Vec::new());
    let before = items.clone();
    for it in items.iter_mut() {
        h.visit_item_mut(it);
    }
    if h.0.is_empty() {
        return;
    }
    if h.0.iter().any(|x| taken.contains(&x.0)) {
        *items = before;
        return;
    }
    let at = items.iter().position(|it| !matches!(it, syn::Item::Use(_))).unwrap_or(items.len());
    for (k, (name, ty, value)) in h.0.into_iter().enumerate() {
        let id = syn::Ident::new(&name, Span::call_site());
        items.insert(at + k, syn::parse_quote!(const #id: #ty = #value;));
    }
}

/// (codegen loop 6) A private method of an inherent `impl` that nothing names (a choice's
/// field its program does not export, README "Conventions" 6) is not written, and an `impl`
/// left empty goes with it.
pub(crate) fn drop_unused_methods(items: &mut Vec<syn::Item>) {
    loop {
        let mut gone: Option<(usize, usize)> = None;
        'find: for (k, it) in items.iter().enumerate() {
            let syn::Item::Impl(im) = it else { continue };
            if im.trait_.is_some() {
                continue;
            }
            for (m, ii) in im.items.iter().enumerate() {
                let syn::ImplItem::Fn(f) = ii else { continue };
                if !matches!(f.vis, syn::Visibility::Inherited) {
                    continue;
                }
                let n = f.sig.ident.to_string();
                let mut names = std::collections::BTreeSet::new();
                for (j, other) in items.iter().enumerate() {
                    if j != k {
                        crate::token_idents(other.to_token_stream(), &mut names);
                    }
                }
                for (j, other) in im.items.iter().enumerate() {
                    if j != m {
                        crate::token_idents(other.to_token_stream(), &mut names);
                    }
                }
                if !names.contains(&n) {
                    gone = Some((k, m));
                    break 'find;
                }
            }
        }
        let Some((k, m)) = gone else { return };
        let syn::Item::Impl(im) = &mut items[k] else { return };
        im.items.remove(m);
        if im.items.is_empty() {
            items.remove(k);
        }
    }
}

pub(crate) fn drop_unused_fns(items: &mut Vec<syn::Item>) {
    loop {
        let names: Vec<std::collections::BTreeSet<String>> = items
            .iter()
            .map(|it| {
                let mut n = std::collections::BTreeSet::new();
                crate::token_idents(it.to_token_stream(), &mut n);
                n
            })
            .collect();
        let unused = items.iter().enumerate().position(|(k, it)| match it {
            // (a `fn` with no result is there for what reads its body: the tooling's
            // navigation)
            syn::Item::Fn(f)
                if matches!(f.vis, syn::Visibility::Inherited) && !matches!(f.sig.output, syn::ReturnType::Default) =>
            {
                let n = f.sig.ident.to_string();
                !names.iter().enumerate().any(|(j, ns)| j != k && ns.contains(&n))
            }
            _ => false,
        });
        match unused {
            Some(k) => {
                items.remove(k);
            }
            None => return,
        }
    }
}

/// Each parameter's name, in an expression, as its argument.
struct Subst<'a>(&'a [String], &'a [Expr]);

impl VisitMut for Subst<'_> {
    fn visit_expr_mut(&mut self, e: &mut Expr) {
        if let Expr::Path(p) = e {
            if let Some(id) = p.path.get_ident() {
                if let Some(k) = self.0.iter().position(|n| *id == n) {
                    *e = self.1[k].clone();
                    return;
                }
            }
        }
        visit_mut::visit_expr_mut(self, e);
    }

    fn visit_field_value_mut(&mut self, f: &mut syn::FieldValue) {
        // `S { n }` with `n` given as `v` is `S { n: v }`
        if f.colon_token.is_none() {
            if let syn::Member::Named(m) = &f.member {
                if self.0.iter().any(|n| m == n) {
                    f.colon_token = Some(Default::default());
                }
            }
        }
        visit_mut::visit_field_value_mut(self, f);
    }

    // (a macro's arguments are tokens: each parameter read there is its argument, in
    // parentheses unless it is a name or a field of one)
    fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
        let mut ts = m.tokens.clone();
        for (n, a) in self.0.iter().zip(self.1) {
            let simple = matches!(a, Expr::Path(_) | Expr::Field(_)) && is_place(a);
            let with = if simple { a.to_token_stream() } else { quote::quote!((#a)) };
            ts = read_as(ts, n, &with);
        }
        m.tokens = ts;
    }
}

/// The first field of a place `self.a.b…` (`a`), when it is one.
fn self_rooted(e: &Expr) -> Option<String> {
    let mut e = e;
    let mut first = None;
    while let Expr::Field(f) = e {
        if let syn::Member::Named(m) = &f.member {
            first = Some(m.to_string());
        } else {
            return None;
        }
        e = &f.base;
    }
    matches!(e, Expr::Path(p) if p.path.is_ident("self")).then_some(first).flatten()
}

/// `let n = v;` followed by reads of `n` as reads of `v` (a setter's input, named as the
/// program names it only to be read): where nothing after it binds or sets either name, or
/// names one in a macro.
fn drop_rebindings(b: &mut syn::Block) {
    let mut k = 0;
    while k < b.stmts.len() {
        let pair = match &b.stmts[k] {
            // (`let n: T = …` and `let n = { x };` too)
            syn::Stmt::Local(l) if l.attrs.is_empty() => match (match &l.pat { syn::Pat::Type(pt) => &*pt.pat, p => p }, &l.init) {
                (syn::Pat::Ident(pi), Some(init))
                    if pi.by_ref.is_none()
                        && pi.mutability.is_none()
                        && pi.subpat.is_none()
                        && init.diverge.is_none() =>
                {
                    let mut value = &*init.expr;
                    while let Expr::Block(bl) = value {
                        match bl.block.stmts.as_slice() {
                            [syn::Stmt::Expr(inner, None)] if bl.attrs.is_empty() && bl.label.is_none() => value = inner,
                            _ => break,
                        }
                    }
                    match value {
                        Expr::Path(p) if p.qself.is_none() && p.path.get_ident().is_some() => {
                            let v = p.path.get_ident().unwrap().to_string();
                            (v != "self").then(|| (pi.ident.to_string(), v))
                        }
                        // `let n = self.n;`: a copy of a field (a move out of `self` would
                        // not build)
                        Expr::Field(f)
                            if matches!(&*f.base, Expr::Path(p) if p.path.is_ident("self"))
                                && matches!(f.member, syn::Member::Named(_)) =>
                        {
                            let syn::Member::Named(m) = &f.member else {
                                unreachable!()
                            };
                            Some((pi.ident.to_string(), format!("self.{m}")))
                        }
                        // (round 5) `let n = self.inputs.rush;`: a copy of a field of one, too
                        Expr::Field(_) if is_place(value) && self_rooted(value).is_some() => {
                            let first = self_rooted(value).unwrap();
                            let text = value.to_token_stream().to_string().replace(' ', "");
                            let _ = first;
                            Some((pi.ident.to_string(), text))
                        }
                        _ => None,
                    }
                }
                _ => None,
            },
            _ => None,
        };
        let Some((n, v)) = pair else {
            k += 1;
            continue;
        };
        let rest: TokenStream = b.stmts[k + 1..]
            .iter()
            .map(|s| s.to_token_stream())
            .collect();
        let field_set = v
            .strip_prefix("self.")
            .is_some_and(|f| sets_self_field(&rest, f));
        if binds_or_sets(&rest, &n)
            || (!v.starts_with("self.") && binds_or_sets(&rest, &v))
            || field_set
        {
            k += 1;
            continue;
        }
        let (names, args) = ([n], [syn::parse_str::<Expr>(&v).unwrap()]);
        for s in &mut b.stmts[k + 1..] {
            Subst(&names, &args).visit_stmt_mut(s);
        }
        b.stmts.remove(k);
    }
}

/// `let n: bool = { matches!(…) };` that nothing after it reads: a test worked out for an arm
/// a `match` took over (which alternative a value is), with nothing to do.
fn drop_unread_tests(b: &mut syn::Block) {
    fn is_test(e: &Expr) -> bool {
        match e {
            // (round 5) and a copy of a place made into a value nothing reads (`let name =
            // x.name.to_string();`)
            Expr::MethodCall(m) if matches!(m.method.to_string().as_str(), "to_string" | "clone" | "to_owned") && m.args.is_empty() => {
                is_place(&m.receiver)
            }
            Expr::Macro(m) => m.mac.path.is_ident("matches"),
            Expr::Block(bl) => {
                bl.block.stmts.len() == 1
                    && match &bl.block.stmts[0] {
                        syn::Stmt::Expr(e, None) => is_test(e),
                        syn::Stmt::Macro(m) => m.mac.path.is_ident("matches"),
                        _ => false,
                    }
            }
            Expr::Paren(p) => is_test(&p.expr),
            _ => false,
        }
    }
    fn mentions(ts: TokenStream, n: &str) -> bool {
        ts.into_iter().any(|t| match t {
            proc_macro2::TokenTree::Ident(i) => i == n,
            proc_macro2::TokenTree::Group(g) => mentions(g.stream(), n),
            _ => false,
        })
    }
    let mut k = 0;
    while k < b.stmts.len() {
        let unread = match &b.stmts[k] {
            syn::Stmt::Local(l) if l.attrs.is_empty() => {
                let id = match &l.pat {
                    syn::Pat::Ident(pi) => Some(&pi.ident),
                    syn::Pat::Type(pt) => match &*pt.pat {
                        syn::Pat::Ident(pi) => Some(&pi.ident),
                        _ => None,
                    },
                    _ => None,
                };
                match (id, &l.init) {
                    (Some(id), Some(init)) if init.diverge.is_none() && is_test(&init.expr) => {
                        let n = id.to_string();
                        // (a field of that name, `x.name`, is no read of it)
                        let _ = mentions;
                        !b.stmts[k + 1..].iter().any(|s| {
                            let t = s.to_token_stream();
                            read_count(t.clone(), &n) > 0 || {
                                let text = t.to_string();
                                text.contains(&format!("{{{n}}}")) || text.contains(&format!("{{{n}:"))
                            }
                        })
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        if unread {
            b.stmts.remove(k);
        } else {
            k += 1;
        }
    }
}

/// Whether tokens assign to `self.f`, lend it as `&mut`, or call a method of `self` (which
/// might).
fn sets_self_field(ts: &TokenStream, f: &str) -> bool {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    for i in 0..v.len() {
        if let TokenTree::Group(g) = &v[i] {
            if sets_self_field(&g.stream(), f) {
                return true;
            }
        }
        let is_self = matches!(&v[i], TokenTree::Ident(s) if s == "self")
            && matches!(v.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '.');
        if !is_self {
            continue;
        }
        let Some(TokenTree::Ident(m)) = v.get(i + 2) else {
            continue;
        };
        let after = v.get(i + 3);
        if matches!(after, Some(TokenTree::Group(g)) if g.delimiter() == proc_macro2::Delimiter::Parenthesis)
        {
            return true;
        }
        if m != f {
            continue;
        }
        // lent to be changed (`f(&mut self.inputs)`)
        if i > 0 && matches!(&v[i - 1], TokenTree::Ident(x) if x == "mut") {
            return true;
        }
        let assign = matches!(after, Some(TokenTree::Punct(p)) if p.as_char() == '=' && p.spacing() == proc_macro2::Spacing::Alone)
            || matches!((after, v.get(i + 4)), (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b)))
                if "+-*/%&|^".contains(a.as_char()) && b.as_char() == '=');
        if assign {
            return true;
        }
    }
    false
}

/// Whether tokens bind this name (`let`, a pattern, a closure's parameter), assign to it,
/// or name it inside a macro, where a rename cannot follow.
fn binds_or_sets(ts: &TokenStream, name: &str) -> bool {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    // (a pattern that is not one name: a `match`, an `if let`, a closure; not followed here)
    let mut ids = std::collections::BTreeSet::new();
    crate::token_idents(ts.clone(), &mut ids);
    let patterns = v.iter().enumerate().any(|(i, t)| match t {
        TokenTree::Ident(k) if k == "match" => true,
        TokenTree::Ident(k) if k == "let" => !matches!(v.get(i + 1), Some(TokenTree::Ident(_))),
        TokenTree::Punct(p) => p.as_char() == '|' && p.spacing() == proc_macro2::Spacing::Alone,
        _ => false,
    });
    if patterns && ids.contains(name) {
        return true;
    }
    for (i, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(id) if id == name => {
                let prev = i.checked_sub(1).map(|j| &v[j]);
                let next = v.get(i + 1);
                let bound = matches!(prev, Some(TokenTree::Ident(k)) if k == "let" || k == "mut")
                    || matches!(prev, Some(TokenTree::Punct(p)) if p.as_char() == '|')
                    || matches!(next, Some(TokenTree::Punct(p)) if p.as_char() == '|' || p.as_char() == '@')
                    || matches!(next, Some(TokenTree::Punct(p)) if p.as_char() == '=' && p.spacing() == proc_macro2::Spacing::Alone)
                    || matches!((next, v.get(i + 2)), (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b)))
                        if "+-*/%&|^".contains(a.as_char()) && b.as_char() == '=');
                if bound {
                    return true;
                }
            }
            TokenTree::Group(g) => {
                let macro_body = matches!(i.checked_sub(1).map(|j| &v[j]), Some(TokenTree::Punct(p)) if p.as_char() == '!');
                if macro_body {
                    // (a macro's arguments are read as tokens: a name a format string names in
                    // a hole, `{n}`, is not one to put a value in place of)
                    fn in_text(ts: TokenStream, n: &str) -> bool {
                        ts.into_iter().any(|t| match t {
                            TokenTree::Literal(l) => {
                                let s = l.to_string();
                                s.contains(&format!("{{{n}}}")) || s.contains(&format!("{{{n}:"))
                            }
                            TokenTree::Group(g) => in_text(g.stream(), n),
                            _ => false,
                        })
                    }
                    if in_text(g.stream(), name) || binds_or_sets(&g.stream(), name) {
                        return true;
                    }
                } else if binds_or_sets(&g.stream(), name) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Format arguments that are plain names, written in the text (`{next_avg:.1}`): where each
/// `{}` takes the next argument and the text names none itself.
fn inline_names(args: &mut Punctuated<Expr, Token![,]>, at: usize) {
    let Some(Expr::Lit(ExprLit {
        lit: Lit::Str(text),
        ..
    })) = args.iter().nth(at)
    else {
        return;
    };
    let s = text.value();
    let span = text.span();
    // the holes, each `{` … `}` not doubled
    let mut holes: Vec<(usize, usize)> = Vec::new();
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            '{' if b.get(i + 1) == Some(&'{') => i += 2,
            '}' if b.get(i + 1) == Some(&'}') => i += 2,
            '{' => {
                let Some(j) = (i..b.len()).find(|j| b[*j] == '}') else {
                    return;
                };
                holes.push((i, j));
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    let rest: Vec<Expr> = args.iter().skip(at + 1).cloned().collect();
    // every hole positional (`{}` or `{:…}`), one argument each
    if holes.len() != rest.len()
        || holes.iter().any(|(i, j)| {
            let inner: String = b[i + 1..*j].iter().collect();
            !(inner.is_empty() || inner.starts_with(':')) || inner.contains('$')
        })
    {
        return;
    }
    let name_of = |e: &Expr| -> Option<String> {
        match e {
            Expr::Path(p) if p.qself.is_none() && p.path.get_ident().is_some() => {
                // (a raw name, `r#for`, cannot stand in a format text)
                let n = p.path.get_ident().unwrap().to_string();
                (n != "self" && !n.starts_with("r#")).then_some(n)
            }
            _ => None,
        }
    };
    if rest.iter().all(|e| name_of(e).is_none()) {
        return;
    }
    // positional arguments that are not names are numbered after inlining: only when every
    // argument is a name, or the names come after all the others
    let first_name = rest.iter().position(|e| name_of(e).is_some()).unwrap();
    if rest[first_name..].iter().any(|e| name_of(e).is_none()) {
        return;
    }
    let mut out = String::new();
    let mut last = 0;
    for (k, (i, j)) in holes.iter().enumerate() {
        out.extend(&b[last..*i]);
        let inner: String = b[i + 1..*j].iter().collect();
        match name_of(&rest[k]) {
            Some(n) => out.push_str(&format!("{{{n}{inner}}}")),
            None => out.push_str(&format!("{{{inner}}}")),
        }
        last = j + 1;
    }
    out.extend(&b[last..]);
    let mut new: Punctuated<Expr, Token![,]> = Punctuated::new();
    for a in args.iter().take(at) {
        new.push(a.clone());
    }
    new.push(syn::parse_quote_spanned!(span=> #out));
    if let Expr::Lit(ExprLit {
        lit: Lit::Str(l), ..
    }) = new.last_mut().unwrap()
    {
        *l = syn::LitStr::new(&out, span);
    }
    for e in &rest[..first_name] {
        new.push(e.clone());
    }
    *args = new;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tidied(ts: TokenStream, in_place: &[&str]) -> String {
        let set = in_place.iter().map(|s| s.to_string()).collect();
        let f = syn::parse2::<syn::File>(tidy(ts, &set)).unwrap();
        prettyplease::unparse(&f)
    }

    /// `(&x).m()` of a method that borrows its receiver is `x.m()`. (The `fn`s of these
    /// tests are `pub`: a private `fn` nothing names is not written, `post::share_fns`.)
    #[test]
    fn a_borrow_a_method_makes_anyway_is_not_written() {
        let out = tidied(quote! { pub fn f(x: &V) -> usize { (&x.ys).as_slice().len() } }, &[]);
        assert!(out.contains("x.ys.as_slice().len()"), "{out}");
    }

    /// A private `fn` nothing names is not written, nor what only it named.
    #[test]
    fn a_fn_nothing_calls_is_not_written() {
        let out = tidied(
            quote! {
                mod m {
                    fn each(x: &(String, i32)) -> String { x.0.clone() }
                    fn dead(xs: &[(String, i32)]) -> Vec<String> { xs.iter().map(each).collect() }
                    pub struct S;
                    impl S { pub fn live(&self) -> usize { self.0.len() } }
                }
            },
            &[],
        );
        assert!(!out.contains("fn dead") && !out.contains("fn each"), "{out}");
        assert!(out.contains("pub fn live"), "{out}");
    }

    /// A condition the generator cannot name, one expression called once with places, is
    /// written where it is tested; one it can name (`int8`), or one of statements, is not.
    #[test]
    fn an_unnamed_condition_is_written_where_it_is_tested() {
        let src = quote! {
            mod m {
                fn condition(p0: i32, p1: &Vec<i32>) -> bool { p1.as_slice().contains(&p0) }
                const fn int8(p0: i32) -> bool { matches!(p0, -128..=127) }
                pub struct S;
                impl S { pub fn new(inputs: I) -> bool { condition(inputs.sel, &inputs.ids) && int8(inputs.n) } }
            }
        };
        let out = tidied(src.clone(), &["condition"]);
        assert!(!out.contains("fn condition"), "{out}");
        assert!(out.contains("inputs.ids.as_slice().contains(&inputs.sel)"), "{out}");
        assert!(out.contains("fn int8"), "{out}");
        // not one the generator said it could not name
        let out = tidied(src, &[]);
        assert!(out.contains("fn condition"), "{out}");
    }

    /// (codegen loop 3) A small `fn` called in another that is written where it is called
    /// is written there too, on the next round; a `matches!` alone is the body's
    /// expression, its parameter put in the macro's arguments; a field bound and read once
    /// is read where it is; outside every module too; a bare name in a macro (`cells
    /// [names]`) is no call.
    #[test]
    fn small_fns_are_written_where_they_are_called_however_they_nest() {
        let src = quote! {
            fn member(p0: &C) -> bool { let s9: i32 = p0.user; matches!(s9, 3 | 5) }
            fn condition(p0: &Vec<C>) -> bool { p0.iter().all(|x| member(x)) }
            pub fn new(inputs: I) -> bool { condition(&inputs.cs) }
            mod m {
                fn names(xs: &Vec<C>) -> Vec<i32> { xs.iter().map(|x| x.user).collect() }
                pub struct S;
                impl S { pub fn names(&self) -> Vec<i32> { names(&self.xs) } }
                impl_graph!(S, cells [names]);
            }
        };
        let out = tidied(src, &["member", "condition", "names"]);
        assert!(out.contains("inputs.cs.iter().all(|x| matches!(x.user, 3 | 5))"), "{out}");
        assert!(!out.contains("fn member") && !out.contains("fn condition") && !out.contains("s9"), "{out}");
        assert!(out.contains("self.xs.iter().map(|x| x.user).collect()") && !out.contains("fn names(xs"), "{out}");
    }

    /// A `fn` outside the modules is not written in place of a module's own `fn` of the
    /// same name.
    #[test]
    fn a_modules_fn_is_its_own() {
        let out = tidied(
            quote! {
                fn class(p0: i32) -> i32 { p0 + 1 }
                pub fn top(x: i32) -> i32 { class(x) }
                mod m {
                    fn class(p0: i32) -> i32 { p0 * 2 }
                    pub fn inner(x: i32) -> i32 { class(x) }
                }
            },
            &[],
        );
        assert!(out.contains("x + 1") && out.contains("x * 2"), "{out}");
    }

    /// A value made a text only to be written in a plain `{}` hole is written as it is; a
    /// hole with a spec (`{:>4}`) keeps the text.
    #[test]
    fn a_text_made_to_be_written_is_not_made() {
        let out = tidied(quote! { pub fn f(k: &K) -> String { format!("key {}", k.key.to_string()) } }, &[]);
        assert!(out.contains("format!(\"key {}\", k.key)"), "{out}");
        let out = tidied(quote! { pub fn f(k: &K) -> String { format!("key {:>4}", k.key.to_string()) } }, &[]);
        assert!(out.contains("to_string"), "{out}");
    }

    /// A loop's body the generator cannot name, one expression read once, is written in the
    /// loop, whatever it gives (a text here, not only a number or a Bool).
    #[test]
    fn an_unnamed_loop_body_is_written_in_the_loop() {
        let src = quote! {
            mod m {
                fn each2(p0: &(String, i32)) -> String { p0.0.clone() }
                pub fn names(xs: &[(String, i32)]) -> Vec<String> { xs.iter().map(|x| each2(x)).collect() }
            }
        };
        let out = tidied(src.clone(), &["each2"]);
        assert!(!out.contains("fn each2"), "{out}");
        assert!(out.contains(".map(|x| x.0.clone())"), "{out}");
        let out = tidied(src, &[]);
        assert!(out.contains("fn each2"), "{out}");
    }
}

#[cfg(test)]
mod loop4 {
    use super::tidy;
    use proc_macro2::TokenStream;
    use quote::quote;

    fn tidied(ts: TokenStream) -> String {
        let f = syn::parse2::<syn::File>(tidy(ts, &Default::default())).unwrap();
        prettyplease::unparse(&f)
    }

    /// (codegen loop 4) A store's members walked with its `iter()`; a map that only widens
    /// the map before it is that map's last operation; a private `fn` that only walks or
    /// counts a store it is given takes the slice.
    #[test]
    fn walks_widenings_and_slices() {
        let out = tidied(quote! {
            mod m {
                fn total(xs: &graph_std::VecList<i32>) -> i128 {
                    xs.as_slice().iter().map(|x| *x as i64 * 2).map(|v| v as i128).sum::<i128>()
                }
                pub fn n(s: &S) -> i128 { total(&s.xs) }
            }
        });
        assert!(out.contains("fn total(xs: &[i32]) -> i128"), "{out}");
        assert!(out.contains("xs.iter().map(|x| (*x as i64 * 2) as i128).sum::<i128>()"), "{out}");
        assert!(out.contains("total(s.xs.as_slice())"), "{out}");
    }

    /// (codegen loop 4) A value named and read once right after, or a name given again, is
    /// written where it is read; a private step of a struct with no cell, read once, too.
    #[test]
    fn values_no_field_names_are_written_where_they_are_read() {
        let out = tidied(quote! {
            mod m {
                pub fn view(online: bool) -> String {
                    let s1: bool = { online };
                    format!("{}{}", if s1 { "a" } else { "b" }, if s1 { "c" } else { "d" })
                }
                pub fn test(x: &[i32]) -> bool {
                    let s2 = x.iter().all(|y| *y >= 1);
                    s2 && x.len() <= 3
                }
                pub fn into(out: &mut String, m: &std::collections::HashMap<String, String>, k: &String) {
                    let found = m.get(k);
                    let s3 = found.is_none();
                    let _ = write!(out, "{}", if s3 { "x" } else { "y" });
                }
                impl S {
                    fn s4(&self) -> i32 { self.inputs.was + 1 }
                    fn s5(&self) -> i32 { match self.inputs.m { M::Inc => if self.s4() <= 9 { self.s4() } else { 9 }, M::Reset => 0 } }
                    pub fn now(&self) -> Count { Count(self.s5()) }
                }
            }
        });
        for n in ["s1", "s2", "s3", "s4", "s5"] {
            assert!(!out.contains(n), "{n}: {out}");
        }
        assert!(out.contains("x.iter().all(|y| *y >= 1) && x.len() <= 3"), "{out}");
        assert!(out.contains("if m.get(k).is_none()"), "{out}");
    }
}

#[cfg(test)]
mod loop5 {
    use super::tidy;
    use proc_macro2::TokenStream;
    use quote::quote;

    fn tidied(ts: TokenStream) -> String {
        let f = syn::parse2::<syn::File>(tidy(ts, &Default::default())).unwrap();
        prettyplease::unparse(&f)
    }

    fn squeezed(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// (codegen loop 5) Known numbers folded into float arithmetic as IEEE does: `* 1.0`, `/
    /// 1.0` and `- 0.0` go; `+ 0.0` stays where the sign of a zero reaches the value, goes in
    /// a comparison's operands (never in a divisor); `a - b < 0.0` is `a < b`.
    #[test]
    fn float_arithmetic_folds_as_ieee_does() {
        let out = squeezed(&tidied(quote! {
            mod m {
                pub fn whole(d: f64, w: f64) -> f64 { d + (w * 1.0 + 0.0 - 0.0) / 1000.0 }
                pub fn kelvin(c: f64) -> f64 { (c * 1.0 + 273.15 - 0.0) / 1.0 }
                pub fn longer(w: f64, d: f64) -> bool { w - (d * 1000.0 + 0.0 - 0.0) / 1.0 < 0.0 }
                pub fn ratio(a: f64, b: f64) -> bool { a / (b + 0.0) < 1.0 }
            }
        }));
        assert!(out.contains("d+(w+0.0)/1000.0"), "{out}");
        assert!(out.contains("c+273.15"), "{out}");
        assert!(out.contains("w<d*1000.0"), "{out}");
        assert!(out.contains("a/(b+0.0)<1.0"), "{out}");
    }

    /// (codegen loop 5) A value is built in the `enum` it ends in: a `match` on a value built
    /// where it is matched is the arm it takes, and a `match` on a `match` of such values is
    /// one `match`.
    #[test]
    fn a_value_is_built_in_the_enum_it_ends_in() {
        let out = tidied(quote! {
            mod m {
                pub fn r(o: Option<i64>) -> R {
                    match (match o { Some(x) => W::A(x), None => W::B }) {
                        W::A(v) => R::A(v),
                        W::B => R::B,
                        W::C(_) => unreachable!("excluded"),
                    }
                }
                pub fn g(o: Option<i64>) -> R {
                    match &(match o { Some(x) => W::A(x), None => W::B }) {
                        W::A(i) if *i >= 0 => R::A(*i),
                        W::B => R::B,
                        W::A(i) => R::C(*i),
                    }
                }
            }
        });
        assert!(!out.contains("W::"), "{out}");
        assert!(!out.contains("unreachable"), "{out}");
        let s = squeezed(&out);
        assert!(s.contains("Some(x)=>R::A(x)"), "{out}");
        assert!(s.contains("iif*i>=0=>R::A(*i)"), "{out}");
    }

    /// (codegen loop 5) An `Option` tested and then unwrapped is matched once; a choice of
    /// known texts on two values is one `match` on the pair.
    #[test]
    fn an_option_is_matched_once_and_two_choices_are_one_match() {
        let out = tidied(quote! {
            mod m {
                pub fn slip(note: &Option<String>, n: i32) -> String {
                    if (*note).clone().is_none() { format!("#{}", n) } else { format!("#{}: {}", n, { (*note).clone().expect("proven") }) }
                }
                pub fn post(size: &Size, rush: bool) -> &'static str {
                    match &*size {
                        Size::Large => if rush { "freight, express" } else { "freight" },
                        Size::Small => if rush { "post, express" } else { "post" },
                    }
                }
            }
        });
        let s = squeezed(&out);
        assert!(s.contains("None=>format!(\"#{n}\")"), "{out}");
        assert!(s.contains("Some(value)=>format!(\"#{n}:{value}\")"), "{out}");
        assert!(!out.contains("expect"), "{out}");
        assert!(s.contains("(Size::Large,true)=>\"freight,express\""), "{out}");
    }

    /// (codegen loop 5) An alternative's field is read off the arm's binding, not by matching
    /// again; `match xs { [] => 0, xs => xs.sum }` is one sum, with nothing collected.
    #[test]
    fn arm_bindings_and_one_sum() {
        let out = tidied(quote! {
            mod m {
                impl S {
                    fn s1(&self) -> f64 {
                        (match &self.inputs.shape { Shape::Circle(l) => l, _ => unreachable!("proven") }).r
                    }
                    pub fn area(&self) -> f64 {
                        match self.inputs.shape { Shape::Circle(alt) => self.s1() * self.s1() * 3.0, Shape::Square(q) => q.side }
                    }
                    pub fn cost(&self) -> i128 {
                        if self.inputs.items.0.len() as i64 <= 0 {
                            0i128
                        } else {
                            self.inputs.items.0.iter().map(|x| each(x)).collect::<Vec<i64>>().iter().map(|v| *v as i128).sum::<i128>()
                        }
                    }
                }
            }
        });
        let s = squeezed(&out);
        assert!(s.contains("Shape::Circle(alt)=>alt.r*alt.r*3.0"), "{out}");
        assert!(!out.contains("unreachable"), "{out}");
        assert!(s.contains("self.inputs.items.0.iter().map(|x|each(x)asi128).sum::<i128>()"), "{out}");
        assert!(!out.contains("collect"), "{out}");
    }

    /// (codegen loop 5) A text compared with `""` is `is_empty()`; a copy made only to be
    /// lent is not made.
    #[test]
    fn no_copy_to_lend() {
        let s = squeezed(&tidied(quote! {
            mod m {
                pub fn f(t: &String) -> Option<i64> {
                    if &t.clone() == "" { None } else { parse(&t.clone()) }
                }
            }
        }));
        assert!(s.contains("ift.is_empty()"), "{s}");
        assert!(s.contains("parse(&t)") || s.contains("parse(t)"), "{s}");
    }
}

#[cfg(test)]
mod loop6 {
    use super::tidy;
    use proc_macro2::TokenStream;
    use quote::quote;

    fn tidied(ts: TokenStream, in_place: &[&str]) -> String {
        let set = in_place.iter().map(|s| s.to_string()).collect();
        let f = syn::parse2::<syn::File>(tidy(ts, &set)).unwrap();
        prettyplease::unparse(&f)
    }

    fn squeezed(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// (codegen loop 6) A test of a Rust integer type's whole range and the conversion is
    /// `T::try_from`; a length cast twice is cast once; an integer `0` added is nothing; `(if c
    /// { 1 } else { 0 }) == 1` is `c`; a literal the receiver types has no suffix; `match &&x`
    /// is `match &x`.
    #[test]
    fn conversions_and_literals() {
        let out = squeezed(&tidied(
            quote! {
                mod m {
                    pub fn port(x: i64) -> R {
                        match &x { i if *i >= 0 && *i <= 65535 => R::Port(*i as u16), i => R::Out(*i) }
                    }
                    pub fn count(xs: &[i32]) -> i32 { xs.len() as i64 as i32 }
                    pub fn class(x: i32) -> bool { (0 + if x == 0 { 1i32 } else { 0i32 }) == 1 }
                    pub fn or(o: Option<i32>) -> i32 { o.unwrap_or(-1i32) }
                    pub fn note(o: &Option<String>) -> usize { match &&o { None => 0, Some(v) => v.len() } }
                    pub fn cost(m: &HashMap<String, i32>, k: &str, q: i64) -> i64 {
                        match &m.get(k) { None => 0, Some(value) => q * (*value).clone() as i64 }
                    }
                }
            },
            &[],
        ));
        assert!(out.contains("matchu16::try_from(x){Ok(i)=>R::Port(i),Err(_)=>R::Out(x),}"), "{out}");
        assert!(out.contains("xs.len()asi32"), "{out}");
        assert!(out.contains("{x==0}"), "{out}");
        assert!(out.contains("o.unwrap_or(-1)"), "{out}");
        assert!(out.contains("match&o{"), "{out}");
        assert!(out.contains("matchm.get(k){None=>0,Some(value)=>q*value.clone()asi64,}"), "{out}");
    }

    /// (codegen loop 6) A struct known whole, built in a `const` block where it is read, is a
    /// `const` of the module named for its type.
    #[test]
    fn a_known_struct_is_a_named_const() {
        let out = squeezed(&tidied(
            quote! {
                mod m {
                    use std::borrow::Cow;
                    pub struct EmptyInput { pub expected: Cow<'static, str> }
                    pub fn r(t: &str) -> Option<EmptyInput> {
                        if t.is_empty() { Some(const { EmptyInput { expected: Cow::Borrowed("a port") } }) } else { None }
                    }
                }
            },
            &[],
        ));
        assert!(out.contains("constEMPTY_INPUT:EmptyInput=EmptyInput{expected:Cow::Borrowed(\"aport\"),};"), "{out}");
        assert!(out.contains("Some(EMPTY_INPUT)"), "{out}");
    }

    /// (codegen loop 6) A private method nothing calls is not written (an `impl` left empty
    /// goes too); a public one stays.
    #[test]
    fn a_private_method_nothing_calls_is_not_written() {
        let out = squeezed(&tidied(
            quote! {
                mod m {
                    pub enum S { A(A), B(B) }
                    impl S { fn kind(self) -> &'static str { "a" } }
                    pub enum T { A(A) }
                    impl T { pub fn name(self) -> &'static str { "a" } }
                    pub struct U;
                    impl U { fn used(&self) -> i32 { 1 } pub fn get(&self) -> i32 { self.used() } }
                }
            },
            &[],
        ));
        assert!(!out.contains("implS{"), "{out}");
        assert!(out.contains("implT{pubfnname"), "{out}");
        assert!(out.contains("pubfnget("), "{out}");
    }

    /// (codegen loop 6) `let it = xs.iter();` of a slice read as `it.len()` and a `for`'s list
    /// is the slice; a step's `fn` called once with places is written there, a place read
    /// twice too.
    #[test]
    fn a_slice_walked_and_a_fn_written_where_it_is_called() {
        let out = squeezed(&tidied(
            quote! {
                mod m {
                    fn at(pairs: &[(String, i32)]) -> usize {
                        let it = pairs.iter();
                        let mut n = it.len();
                        for (_, v) in it { n += *v as usize; }
                        n
                    }
                    fn slip(note: &Option<String>, number: N) -> String {
                        match note { None => format!("#{}", number.0), Some(w) => format!("#{}: {}", number.0, w) }
                    }
                    #[derive(Clone, Copy)]
                    pub struct N(i32);
                    pub struct G { note: Option<String>, number: N }
                    impl G {
                        pub fn at(&self, p: &[(String, i32)]) -> usize { at(p) }
                        pub fn slip(&self) -> String { slip(&self.note, self.number) }
                    }
                }
            },
            &["slip"],
        ));
        assert!(out.contains("letmutn=pairs.len();for(_,v)inpairs{"), "{out}");
        assert!(!out.contains("fnslip(note"), "{out}");
        assert!(out.contains("self.number.0"), "{out}");
    }
}
