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
    /// The `fn`s written where they are called when they are one expression called once
    /// (`inline_small_fns`): a struct's conditions the generator cannot name.
    static IN_PLACE: std::cell::RefCell<std::collections::BTreeSet<String>> = Default::default();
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
    Locals.visit_file_mut(&mut f);
    Tidy.visit_file_mut(&mut f);
    // (the items outside every struct's module: a set's test is written where it is made)
    for _ in 0..4 {
        if !inline_small_fns(&mut f.items) {
            break;
        }
        for it in f.items.iter_mut() {
            Tidy.visit_item_mut(it);
        }
    }
    SaidTypes.visit_file_mut(&mut f);
    Lossless.visit_file_mut(&mut f);
    AndInOr.visit_file_mut(&mut f);
    Blocks.visit_file_mut(&mut f);
    f.into_token_stream()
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
            drop_unused_fns(items);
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
    }

    fn visit_impl_item_fn_mut(&mut self, f: &mut syn::ImplItemFn) {
        visit_mut::visit_impl_item_fn_mut(self, f);
        tail_literals(&f.sig.output, &mut f.block);
    }

    fn visit_block_mut(&mut self, b: &mut syn::Block) {
        visit_mut::visit_block_mut(self, b);
        drop_rebindings(b);
        drop_unread_tests(b);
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
        match e {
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
                    "len" | "is_empty" | "chars" | "as_slice" | "as_str" | "iter" | "bytes"
                ) =>
            {
                if let Expr::MethodCall(inner) = &*m.receiver {
                    if inner.method == "clone" && inner.args.is_empty() && inner.turbofish.is_none()
                    {
                        let recv = (*inner.receiver).clone();
                        m.receiver = Box::new(recv);
                    }
                }
                unborrow_receiver(m);
            }
            Expr::Path(p) => unqualify(p, false),
            Expr::Paren(p) if p.attrs.is_empty() => {
                let inner = (*p.expr).clone();
                *e = inner;
            }
            Expr::Binary(b) => {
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
                // a format argument is read by reference already
                for a in args.iter_mut().skip(at + 1) {
                    if let Expr::Reference(r) = a {
                        if r.mutability.is_none() {
                            *a = (*r.expr).clone();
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
            // each parameter read once (an argument is not worked out twice)
            let reads = |p: &str| crate::ident_count(body.to_token_stream(), p);
            if params.iter().any(|p| reads(p) > 1) {
                continue;
            }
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
                    if !is_place(a) {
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
    let (syn::Pat::Ident(pi), Some(init)) = (&l.pat, &l.init) else { return };
    if pi.by_ref.is_some() || pi.mutability.is_some() || init.diverge.is_some() || !l.attrs.is_empty() {
        return;
    }
    let Expr::MethodCall(m) = &*init.expr else { return };
    if !is_place(&m.receiver) || !m.args.iter().all(|a| is_place(a) || matches!(a, Expr::Lit(_))) {
        return;
    }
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
    let mut t = tail.clone();
    Subst(&[name], &[(*init.expr).clone()]).visit_expr_mut(&mut t);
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

/// `let n = v;` followed by reads of `n` as reads of `v` (a setter's input, named as the
/// program names it only to be read): where nothing after it binds or sets either name, or
/// names one in a macro.
fn drop_rebindings(b: &mut syn::Block) {
    let mut k = 0;
    while k < b.stmts.len() {
        let pair = match &b.stmts[k] {
            syn::Stmt::Local(l) if l.attrs.is_empty() => match (&l.pat, &l.init) {
                (syn::Pat::Ident(pi), Some(init))
                    if pi.by_ref.is_none()
                        && pi.mutability.is_none()
                        && pi.subpat.is_none()
                        && init.diverge.is_none() =>
                {
                    match &*init.expr {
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
                        !b.stmts[k + 1..].iter().any(|s| mentions(s.to_token_stream(), &n))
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
                    let mut ids = std::collections::BTreeSet::new();
                    crate::token_idents(g.stream(), &mut ids);
                    if ids.contains(name) {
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
                let n = p.path.get_ident().unwrap().to_string();
                (n != "self").then_some(n)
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

    /// `(&x).m()` of a method that borrows its receiver is `x.m()`.
    #[test]
    fn a_borrow_a_method_makes_anyway_is_not_written() {
        let out = tidied(quote! { fn f(x: &V) -> usize { (&x.ys).as_slice().len() } }, &[]);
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
        let out = tidied(quote! { fn f(k: &K) -> String { format!("key {}", k.key.to_string()) } }, &[]);
        assert!(out.contains("format!(\"key {}\", k.key)"), "{out}");
        let out = tidied(quote! { fn f(k: &K) -> String { format!("key {:>4}", k.key.to_string()) } }, &[]);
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
