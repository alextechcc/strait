//! The passes over the written Rust tokens, after the code generator has written them: where
//! items go (`home_items`), what a module imports (`narrow_super_glob`), short paths, `let`s
//! inlined or pruned, `fn`s that say the same written once (`share_fns`, on the parsed Rust),
//! and the small token helpers they share. None of them reads the generator's state.

use super::*;

/// These tokens with each path that starts with the module `m` (`shapes::Point`) written
/// without it (`Point`): what the tokens of an item in that module name of its own items.
pub(crate) fn without_module(ts: TokenStream, m: &str) -> TokenStream {
    use proc_macro2::{Spacing, TokenTree};
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let mut i = 0;
    while i < v.len() {
        // `a::shapes::X` is not a path that starts with it
        let n = out.len();
        let after_colons = n >= 2
            && matches!(&out[n - 2], TokenTree::Punct(p) if p.as_char() == ':' && p.spacing() == Spacing::Joint)
            && matches!(&out[n - 1], TokenTree::Punct(p) if p.as_char() == ':');
        match &v[i] {
            TokenTree::Ident(id)
                if id == m
                    && !after_colons
                    && matches!(v.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == ':' && p.spacing() == Spacing::Joint)
                    && matches!(v.get(i + 2), Some(TokenTree::Punct(p)) if p.as_char() == ':') =>
            {
                i += 3;
                continue;
            }
            TokenTree::Group(g) => {
                let mut ng = proc_macro2::Group::new(g.delimiter(), without_module(g.stream(), m));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
            }
            t => out.push(t.clone()),
        }
        i += 1;
    }
    out.into_iter().collect()
}

/// These tokens moved `depth` modules in from where they were written: each path that starts
/// with `self::` becomes `depth` `super::`s, and each that starts with `super::` gains `depth`
/// more (`crate::`, `::` and a crate's name stay as written; `self.x` and `Self::` are other
/// tokens).
pub(crate) fn shift_relative(ts: TokenStream, depth: usize) -> TokenStream {
    use proc_macro2::{Punct, Spacing, TokenTree};
    if depth == 0 {
        return ts;
    }
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let colon =
        |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == ':');
    let mut out: Vec<TokenTree> = Vec::new();
    for (i, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(id)
                if (id == "self" || id == "super")
                    && colon(v.get(i + 1))
                    && colon(v.get(i + 2))
                    && !(i >= 2 && colon(v.get(i - 1)) && colon(v.get(i - 2))) =>
            {
                let sup = |out: &mut Vec<TokenTree>| {
                    out.push(TokenTree::Ident(Ident::new("super", id.span())));
                };
                let sep = |out: &mut Vec<TokenTree>| {
                    out.push(TokenTree::Punct(Punct::new(':', Spacing::Joint)));
                    out.push(TokenTree::Punct(Punct::new(':', Spacing::Alone)));
                };
                let n = if id == "self" { depth } else { depth + 1 };
                for k in 0..n {
                    if k > 0 {
                        sep(&mut out);
                    }
                    sup(&mut out);
                }
            }
            TokenTree::Group(g) => {
                let mut ng =
                    proc_macro2::Group::new(g.delimiter(), shift_relative(g.stream(), depth));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
            }
            t => out.push(t.clone()),
        }
    }
    out.into_iter().collect()
}

/// The first number literal with a type suffix in these tokens whose value is `want`: its
/// text, and the type its suffix names.
pub(crate) fn first_number(ts: &TokenStream, want: f64) -> Option<(String, String)> {
    const TYS: &[&str] = &[
        "f64", "f32", "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128",
        "usize", "isize",
    ];
    for t in ts.clone() {
        match t {
            proc_macro2::TokenTree::Literal(l) => {
                let s = l.to_string();
                let Some(ty) = TYS.iter().find(|ty| s.ends_with(*ty)) else {
                    continue;
                };
                let digits = s[..s.len() - ty.len()].replace('_', "");
                if digits
                    .parse::<f64>()
                    .is_ok_and(|v| v.to_bits() == want.to_bits())
                {
                    return Some((s, ty.to_string()));
                }
            }
            proc_macro2::TokenTree::Group(g) => {
                if let Some(x) = first_number(&g.stream(), want) {
                    return Some(x);
                }
            }
            _ => {}
        }
    }
    None
}

/// These tokens with the first literal of this text as the name.
pub(crate) fn replace_number(ts: TokenStream, lit: &str, name: &Ident) -> TokenStream {
    fn go(ts: TokenStream, lit: &str, name: &Ident, done: &mut bool) -> TokenStream {
        ts.into_iter()
            .map(|t| match t {
                proc_macro2::TokenTree::Literal(l) if !*done && l.to_string() == lit => {
                    *done = true;
                    proc_macro2::TokenTree::Ident(name.clone())
                }
                proc_macro2::TokenTree::Group(g) if !*done => {
                    let mut n =
                        proc_macro2::Group::new(g.delimiter(), go(g.stream(), lit, name, done));
                    n.set_span(g.span());
                    proc_macro2::TokenTree::Group(n)
                }
                t => t,
            })
            .collect()
    }
    go(ts, lit, name, &mut false)
}

/// A program's name that is a Rust keyword, written as Rust writes such a name: a raw
/// identifier (`r#type`), or, for the four `r#` cannot take (`self`, `Self`, `super`,
/// `crate`), with a `_` after it, a rename the generator owns. The generator writes a program's
/// names as they are spelt; here a keyword is taken for a name where Rust's grammar has no
/// keyword: after `.` (`g.r#type()`, `self.inputs.r#for`), after `::` or `fn`, before a
/// single `:` (a field, `pub r#for: String`, `Inputs { r#for: x }`), and alone between `{` or
/// `,` and `,` or `}` in braces (`Inputs { r#for, .. }`); and `type` wherever no name follows
/// it (the generator's own `type Name = …;` has one).
pub(crate) fn raw_program_keywords(ts: TokenStream) -> TokenStream {
    raw_keywords_in(ts, false, &std::collections::BTreeSet::new())
}

/// `raw_program_keywords` over `ts`, the inside of braces or not; `bound` are the keywords
/// named as parameters or locals around it (`fn label(for: &String) { … for … }`), names
/// wherever they stand.
fn raw_keywords_in(ts: TokenStream, braces: bool, bound: &std::collections::BTreeSet<String>) -> TokenStream {
    use proc_macro2::{Delimiter, Group, Spacing, TokenTree};
    let toks: Vec<TokenTree> = ts.into_iter().collect();
    let punct = |k: usize, c: char| matches!(toks.get(k), Some(TokenTree::Punct(p)) if p.as_char() == c);
    let joint = |k: usize| matches!(toks.get(k), Some(TokenTree::Punct(p)) if p.spacing() == Spacing::Joint);
    let word = |k: usize, w: &str| matches!(toks.get(k), Some(TokenTree::Ident(i)) if i == w);
    let mut bound = bound.clone();
    // (the keywords a `fn`'s parameters name, for its body: the parentheses after `fn name`)
    let mut params_for_body: Option<std::collections::BTreeSet<String>> = None;
    let mut out = Vec::with_capacity(toks.len());
    for (k, t) in toks.iter().enumerate() {
        out.push(match t {
            TokenTree::Ident(i) if is_keyword(&i.to_string()) => {
                let s = i.to_string();
                let before = k.checked_sub(1);
                let after_dot = before.is_some_and(|b| punct(b, '.') && !(b > 0 && punct(b - 1, '.') && joint(b - 1)));
                let after_path = before.is_some_and(|b| b > 0 && punct(b, ':') && punct(b - 1, ':') && joint(b - 1));
                let after_fn = before.is_some_and(|b| word(b, "fn"));
                let after_let = before.is_some_and(|b| word(b, "let")) && !matches!(s.as_str(), "mut" | "ref");
                let field = punct(k + 1, ':') && !(joint(k + 1) && punct(k + 2, ':'));
                let alone = braces
                    && (k == 0 || punct(k - 1, ','))
                    && (k + 1 == toks.len() || punct(k + 1, ','))
                    && !matches!(s.as_str(), "true" | "false" | "break" | "continue" | "return");
                let plain_type = s == "type" && !matches!(toks.get(k + 1), Some(TokenTree::Ident(_)));
                let fixed = matches!(s.as_str(), "self" | "Self" | "super" | "crate");
                if after_let && !fixed {
                    bound.insert(s.clone());
                }
                let name = after_dot
                    || after_fn
                    || field
                    || (!fixed && (after_path || alone || after_let || bound.contains(&s)))
                    || plain_type;
                match (name, fixed) {
                    (false, _) => t.clone(),
                    (true, false) => TokenTree::Ident(Ident::new_raw(&s, i.span())),
                    (true, true) => TokenTree::Ident(Ident::new(&format!("{s}_"), i.span())),
                }
            }
            TokenTree::Group(g) => {
                let inner_bound = match (g.delimiter(), params_for_body.take()) {
                    (Delimiter::Brace, Some(ps)) => bound.union(&ps).cloned().collect(),
                    (_, ps) => {
                        params_for_body = ps;
                        bound.clone()
                    }
                };
                // the parameters of `fn name(…)`: each keyword before a single `:`
                let fn_params = g.delimiter() == Delimiter::Parenthesis
                    && k >= 2
                    && (word(k - 2, "fn") || (k >= 3 && punct(k - 1, '>') && toks[..k].iter().rev().take(16).any(|t| matches!(t, TokenTree::Ident(f) if f == "fn"))));
                if fn_params {
                    let ps: Vec<TokenTree> = g.stream().into_iter().collect();
                    let named: std::collections::BTreeSet<String> = (0..ps.len())
                        .filter_map(|q| match (&ps[q], ps.get(q + 1), ps.get(q + 2)) {
                            (TokenTree::Ident(n), Some(TokenTree::Punct(c)), next)
                                if c.as_char() == ':'
                                    && !(c.spacing() == Spacing::Joint && matches!(next, Some(TokenTree::Punct(d)) if d.as_char() == ':'))
                                    && is_keyword(&n.to_string())
                                    && !matches!(n.to_string().as_str(), "self" | "Self" | "super" | "crate") =>
                            {
                                Some(n.to_string())
                            }
                            _ => None,
                        })
                        .collect();
                    params_for_body = Some(named);
                }
                let mut ng = Group::new(g.delimiter(), raw_keywords_in(g.stream(), g.delimiter() == Delimiter::Brace, &inner_bound));
                ng.set_span(g.span());
                TokenTree::Group(ng)
            }
            // (a `fn` with no body, in a trait, gives its parameters to nothing after it)
            TokenTree::Punct(p) if p.as_char() == ';' => {
                params_for_body = None;
                t.clone()
            }
            other => other.clone(),
        });
    }
    out.into_iter().collect()
}

pub(crate) fn is_keyword_pub(n: &str) -> bool {
    is_keyword(n)
}

/// Whether a name is one of Rust's keywords (`graph_compiler::rust_keyword`).
pub(crate) fn is_keyword(n: &str) -> bool {
    graph_compiler::rust_keyword(n)
}

/// The names these items define: of a `struct`, `enum`, `type`, `const`, `static`, `fn`,
/// `trait` or `macro_rules!`, and those a `use` brings in by name.
pub(crate) fn defined_names(ts: TokenStream, out: &mut BTreeSet<String>) {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut i = 0;
    while i < v.len() {
        if let TokenTree::Ident(k) = &v[i] {
            let k = k.to_string();
            let kw = matches!(
                k.as_str(),
                "struct" | "enum" | "type" | "const" | "static" | "fn" | "trait"
            );
            if kw {
                if let Some(TokenTree::Ident(n)) = v.get(i + 1) {
                    if n != "_" && n != "fn" {
                        out.insert(n.to_string());
                    }
                }
            }
            if k == "macro_rules" {
                if let Some(TokenTree::Ident(n)) = v.get(i + 2) {
                    out.insert(n.to_string());
                }
            }
            if k == "use" {
                // the last name of each path up to the `;`
                let mut j = i + 1;
                fn lasts(ts: &[TokenTree], out: &mut BTreeSet<String>) {
                    let mut last: Option<String> = None;
                    for t in ts {
                        match t {
                            TokenTree::Ident(n) => last = Some(n.to_string()),
                            TokenTree::Group(g) => {
                                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                                lasts(&inner, out);
                                last = None;
                            }
                            TokenTree::Punct(p) if p.as_char() == ',' => {
                                out.extend(last.take());
                            }
                            _ => {}
                        }
                    }
                    out.extend(last);
                }
                while j < v.len() && !matches!(&v[j], TokenTree::Punct(p) if p.as_char() == ';') {
                    j += 1;
                }
                // (a glob's names are not known here)
                let glob = matches!(v.get(j.wrapping_sub(1)), Some(TokenTree::Punct(p)) if p.as_char() == '*');
                if !glob {
                    lasts(&v[i + 1..j], out);
                }
                i = j;
            }
        }
        i += 1;
    }
}

/// The name of a struct's module (`pub use m::*; mod m { … }`), if these tokens are one.
pub(crate) fn struct_module(ts: &TokenStream) -> Option<String> {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    match v.as_slice() {
        [TokenTree::Ident(p), TokenTree::Ident(u), TokenTree::Ident(a), _, _, _, _, TokenTree::Ident(k), TokenTree::Ident(b), TokenTree::Group(g)]
            if p == "pub"
                && u == "use"
                && k == "mod"
                && a == b
                && g.delimiter() == proc_macro2::Delimiter::Brace =>
        {
            Some(a.to_string())
        }
        _ => None,
    }
}

/// The expansion's items (each a whole item, in order; empty where one moved), with each
/// item that only one struct's module needs written in that module, as a person puts a type
/// beside its one user. The module re-exports it, and it needs no `use super::…`, which a
/// `graph!` inside a function body cannot write: the function's items are not its module's.
///
/// An item another module or an item left outside needs stays outside. An item that defines
/// nothing (an `impl`, a `const _` assertion) goes with what it names.
pub(crate) fn home_items(items: Vec<TokenStream>) -> Vec<TokenStream> {
    use proc_macro2::TokenTree;
    let n = items.len();
    let module: Vec<Option<String>> = items.iter().map(struct_module).collect();
    // an included file's module, a `use` or a macro stays where it is
    let fixed: Vec<bool> = items
        .iter()
        .zip(&module)
        .map(|(it, m)| {
            m.is_none()
                && it.clone().into_iter().any(|t| {
                    matches!(&t, TokenTree::Ident(i) if i == "mod" || i == "use" || i == "macro_rules")
                })
        })
        .collect();
    let defs: Vec<BTreeSet<String>> = items
        .iter()
        .zip(&module)
        .map(|(it, m)| {
            let mut d = BTreeSet::new();
            if m.is_none() {
                defined_names(it.clone(), &mut d);
            }
            d
        })
        .collect();
    let names: Vec<BTreeSet<String>> = items
        .iter()
        .zip(&defs)
        .map(|(it, d)| {
            let mut ns = BTreeSet::new();
            token_idents(it.clone(), &mut ns);
            ns.retain(|x| !d.contains(x));
            ns
        })
        .collect();
    // what each item reaches: what it names, and an item that defines nothing reached from
    // what it names
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); n];
    for u in 0..n {
        for j in 0..n {
            if u == j || module[j].is_some() {
                continue;
            }
            if !defs[j].is_disjoint(&names[u]) {
                edges[u].push(j);
            }
            if module[u].is_none() && defs[u].is_empty() && !defs[j].is_disjoint(&names[u]) {
                edges[j].push(u);
            }
        }
    }
    let reach = |from: &[usize]| -> Vec<bool> {
        let mut seen = vec![false; n];
        let mut stack: Vec<usize> = from.to_vec();
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            stack.extend(edges[i].iter().copied().filter(|&j| module[j].is_none()));
        }
        seen
    };
    let mods: Vec<usize> = (0..n).filter(|&i| module[i].is_some()).collect();
    if mods.is_empty() {
        return items;
    }
    let by_mod: Vec<Vec<bool>> = mods.iter().map(|&m| reach(&[m])).collect();
    let tops: Vec<usize> = (0..n)
        .filter(|&i| module[i].is_none() && (fixed[i] || !by_mod.iter().any(|r| r[i])))
        .collect();
    let by_top = reach(&tops);
    let mut home: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        if module[i].is_some() || fixed[i] || by_top[i] {
            continue;
        }
        let owners: Vec<usize> = (0..mods.len()).filter(|&k| by_mod[k][i]).collect();
        if let [k] = owners.as_slice() {
            home[i] = Some(mods[*k]);
        }
    }
    let mut moved: BTreeMap<usize, Vec<TokenStream>> = BTreeMap::new();
    for i in 0..n {
        if let Some(m) = home[i] {
            moved
                .entry(m)
                .or_default()
                .push(shift_relative(items[i].clone(), 1));
        }
    }
    items
        .into_iter()
        .enumerate()
        .map(|(i, it)| {
            if home[i].is_some() {
                return TokenStream::new();
            }
            let Some(extra) = moved.remove(&i) else {
                return it;
            };
            // after the module's `use` lines
            let v: Vec<TokenTree> = it.into_iter().collect();
            let mut out: Vec<TokenTree> = v[..v.len() - 1].to_vec();
            let TokenTree::Group(g) = &v[v.len() - 1] else {
                unreachable!()
            };
            let body: Vec<TokenTree> = g.stream().into_iter().collect();
            let mut at = 0;
            while matches!(body.get(at), Some(TokenTree::Ident(u)) if u == "use") {
                while !matches!(body.get(at), Some(TokenTree::Punct(p)) if p.as_char() == ';') {
                    at += 1;
                }
                at += 1;
            }
            let mut head: TokenStream = body[..at].iter().cloned().collect();
            // written by the short names the module's own items use
            let mut used = BTreeSet::new();
            let extra: Vec<TokenStream> = extra
                .into_iter()
                .map(|t| short_paths(t, &mut used))
                .collect();
            let squeeze = |s: String| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            let had = squeeze(head.to_string());
            for (p, n, import) in SHORT_PATHS {
                let u = use_line(p);
                if *import && used.contains(*n) && !had.contains(&squeeze(u.to_string())) {
                    head.extend(u);
                }
            }
            let rest: TokenStream = body[at..].iter().cloned().collect();
            let mut ng = proc_macro2::Group::new(g.delimiter(), quote!(#head #(#extra)* #rest));
            ng.set_span(g.span());
            out.push(TokenTree::Group(ng));
            out.into_iter().collect()
        })
        .collect()
}

/// Each struct module's `use super::*;` as the names it reads of the expansion's items
/// (`use super::{Event, Window};`), or none; kept whole where the module names something of
/// the invocation's own by a relative path.
pub(crate) fn narrow_super_glob(
    ts: TokenStream,
    defined: &BTreeSet<String>,
    relative: &BTreeSet<String>,
) -> TokenStream {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    for (i, t) in v.iter().enumerate() {
        let in_mod = i >= 2
            && matches!(&v[i - 2], TokenTree::Ident(k) if k == "mod")
            && matches!(&v[i - 1], TokenTree::Ident(_));
        match t {
            TokenTree::Group(g) if in_mod && g.delimiter() == proc_macro2::Delimiter::Brace => {
                let body: Vec<TokenTree> = g.stream().into_iter().collect();
                let glob = quote!(
                    use super::*;
                )
                .to_string();
                let head: TokenStream = body.iter().take(6).cloned().collect();
                if head.to_string() != glob {
                    out.push(t.clone());
                    continue;
                }
                let rest: TokenStream = body[6..].iter().cloned().collect();
                let mut named = BTreeSet::new();
                token_idents(rest.clone(), &mut named);
                let mut own = BTreeSet::new();
                defined_names(rest.clone(), &mut own);
                own.insert(v[i - 1].to_string());
                let head = if named.iter().any(|n| relative.contains(n)) {
                    // a glob shadows the prelude (a user's `Result<T>`), a name imported by
                    // name shadows the glob: the prelude's names the module uses, by name
                    let uses = |n: &str| named.contains(n) && !own.contains(n);
                    let pick = |names: &[&str]| -> Vec<Ident> {
                        names
                            .iter()
                            .filter(|n| uses(n))
                            .map(|n| format_ident!("{}", n))
                            .collect()
                    };
                    let mut prelude = TokenStream::new();
                    if uses("Result") {
                        prelude.extend(quote!(
                            use ::core::result::Result;
                        ));
                    }
                    let res = pick(&["Err", "Ok"]);
                    if !res.is_empty() {
                        prelude.extend(quote!(use ::core::result::Result::{#(#res),*};));
                    }
                    let mut opt = pick(&["None", "Some"]);
                    if uses("Option") {
                        opt.insert(0, format_ident!("self"));
                    }
                    if !opt.is_empty() {
                        prelude.extend(quote!(use ::core::option::Option::{#(#opt),*};));
                    }
                    for (n, p) in [
                        ("String", quote!(::std::string::String)),
                        ("Vec", quote!(::std::vec::Vec)),
                        ("Box", quote!(::std::boxed::Box)),
                    ] {
                        if uses(n) {
                            prelude.extend(quote!(use #p;));
                        }
                    }
                    quote!(use super::*; #prelude)
                } else {
                    let names: Vec<Ident> = named
                        .iter()
                        .filter(|n| defined.contains(*n) && !own.contains(*n))
                        .map(|n| format_ident!("{}", n))
                        .collect();
                    match names.as_slice() {
                        [] => quote!(),
                        [one] => quote!(use super::#one;),
                        _ => quote!(use super::{#(#names),*};),
                    }
                };
                let mut ng = proc_macro2::Group::new(g.delimiter(), quote!(#head #rest));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
            }
            t => out.push(t.clone()),
        }
    }
    out.into_iter().collect()
}

/// The paths written in full where they are made, and the names they are `use`d by.
/// (The prelude's names are written as they are, with no `use`.)
pub(crate) const SHORT_PATHS: &[(&str, &str, bool)] = &[
    ("::graph_runtime::Refusal", "Refusal", true),
    ("::core::result::Result", "Result", false),
    ("::core::convert::Infallible", "Infallible", true),
    ("::core::option::Option", "Option", false),
    ("::core::convert::Into", "Into", false),
    ("::std::string::String", "String", false),
    ("::std::format", "format", false),
    ("::core::format_args", "format_args", false),
    // (`write!` needs `fmt::Write` in scope: `use ::core::fmt::Write as _;`)
    ("::core::write", "write", true),
    ("::std::vec", "vec", false),
    ("::std::vec::Vec", "Vec", false),
    ("::std::borrow::Cow", "Cow", true),
    ("::std::collections::HashMap", "HashMap", true),
    ("::std::collections::hash_map::Entry", "Entry", true),
    ("::graph_std::text::CharMap", "CharMap", true),
    ("::graph_std::Ratio", "Ratio", true),
    ("::core::num::NonZeroI8", "NonZeroI8", true),
    ("::core::num::NonZeroI16", "NonZeroI16", true),
    ("::core::num::NonZeroI32", "NonZeroI32", true),
    ("::core::num::NonZeroI64", "NonZeroI64", true),
    ("::core::num::NonZeroI128", "NonZeroI128", true),
    ("::core::num::NonZeroU8", "NonZeroU8", true),
    ("::core::num::NonZeroU16", "NonZeroU16", true),
    ("::core::num::NonZeroU32", "NonZeroU32", true),
    ("::core::num::NonZeroU64", "NonZeroU64", true),
];

/// The `use` line that lets a module write one of `SHORT_PATHS` by its name (a macro of a
/// trait's method, by the trait: `write!` by `fmt::Write`).
pub(crate) fn use_line(p: &str) -> TokenStream {
    let p = if p == "::core::write" {
        "::core::fmt::Write as _"
    } else {
        p
    };
    format!("use {p};").parse().unwrap()
}

/// These tokens with each of `SHORT_PATHS` written by its name; the names used.
pub(crate) fn short_paths(ts: TokenStream, used: &mut BTreeSet<&'static str>) -> TokenStream {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let mut i = 0;
    'next: while i < v.len() {
        for (path, name, _) in SHORT_PATHS {
            // `::a::b::C`: three `::` and three names
            let parts: Vec<&str> = path.trim_start_matches("::").split("::").collect();
            let mut j = i;
            let mut ok = true;
            for p in &parts {
                let colons = matches!((v.get(j), v.get(j + 1)),
                    (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b)))
                        if a.as_char() == ':' && b.as_char() == ':');
                let ident = matches!(v.get(j + 2), Some(TokenTree::Ident(x)) if x == p);
                if !(colons && ident) {
                    ok = false;
                    break;
                }
                j += 3;
            }
            // not the middle of a longer path (`x::core::…`; a label is not one)
            let label = i > 1 && matches!(&v[i - 2], TokenTree::Punct(p) if p.as_char() == '\'');
            let after_path = i > 0
                && !label
                && matches!(&v[i - 1], TokenTree::Ident(k) if !matches!(
                    k.to_string().as_str(),
                    "mut" | "dyn" | "impl" | "as" | "in" | "return" | "else" | "move" | "ref"
                        | "const" | "static" | "type" | "where" | "for" | "if" | "match"
                        | "while" | "break" | "use"
                ));
            // (a macro's path only before its `!`: `::std::vec::Vec` is not `vec!`)
            let is_macro = matches!(*name, "vec" | "format" | "format_args" | "write");
            let bang = matches!(v.get(j), Some(TokenTree::Punct(p)) if p.as_char() == '!');
            if ok && !after_path && is_macro == bang {
                used.insert(name);
                if let TokenTree::Ident(last) = &v[j - 1] {
                    out.push(TokenTree::Ident(last.clone()));
                }
                i = j;
                continue 'next;
            }
        }
        out.push(match &v[i] {
            TokenTree::Group(g) => {
                let mut ng = proc_macro2::Group::new(g.delimiter(), short_paths(g.stream(), used));
                ng.set_span(g.span());
                TokenTree::Group(ng)
            }
            t => t.clone(),
        });
        i += 1;
    }
    out.into_iter().collect()
}

/// Whether these tokens are an expression Rust can work out in a `const` block: literals,
/// struct and variant constructors, borrowed texts and the `const fn`s of the stores, with
/// no conversion, allocation, copy of a run-time value or trait method.
pub(crate) fn const_capable(e: &TokenStream) -> bool {
    const DENY: &[&str] = &[
        "self",
        "into",
        "Into",
        "format",
        "String",
        "clone",
        "to_string",
        "to_owned",
        "Owned",
        "from_vec",
        "vec",
        "from_members",
        "make",
        "from_look",
        "iter",
        "collect",
        "expect",
        "unwrap",
        "Store",
        "ListStore",
        "get",
        "contains_key",
    ];
    fn ok(ts: TokenStream) -> bool {
        ts.into_iter().all(|t| match t {
            proc_macro2::TokenTree::Ident(i) => {
                let s = i.to_string();
                !DENY.contains(&s.as_str())
            }
            proc_macro2::TokenTree::Group(g) => ok(g.stream()),
            _ => true,
        })
    }
    ok(nonzero_gets(e.clone()))
}

/// These tokens without each `.get()` of no arguments: what a `NonZero…` is read with, a
/// `const fn` (a map's `get` takes a key).
pub(crate) fn nonzero_gets(ts: TokenStream) -> TokenStream {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let empty_get = matches!(&v[i], TokenTree::Punct(p) if p.as_char() == '.')
            && matches!(v.get(i + 1), Some(TokenTree::Ident(g)) if g == "get")
            && matches!(v.get(i + 2), Some(TokenTree::Group(g))
                if g.delimiter() == proc_macro2::Delimiter::Parenthesis && g.stream().is_empty());
        if empty_get {
            i += 3;
            continue;
        }
        out.push(match &v[i] {
            TokenTree::Group(g) => {
                let mut ng = proc_macro2::Group::new(g.delimiter(), nonzero_gets(g.stream()));
                ng.set_span(g.span());
                TokenTree::Group(ng)
            }
            t => t.clone(),
        });
        i += 1;
    }
    out.into_iter().collect()
}

/// `let x: f64 = e;` read only by the struct's literal (`Self { x, … }`), as `x: e` there:
/// where `e` reads only numbers and Bools (inputs, or such lets), so that working it out
/// later is the same.
pub(crate) fn inline_scalar_lets(
    lets: Vec<TokenStream>,
    mut inits: Vec<TokenStream>,
    prim_ports: &BTreeSet<String>,
) -> (Vec<TokenStream>, Vec<TokenStream>) {
    use proc_macro2::TokenTree;
    const PRIM: &[&str] = &[
        "f64", "f32", "bool", "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128",
        "usize",
    ];
    // `let name: prim = expr;`
    let parse = |l: &TokenStream| -> Option<(String, TokenStream)> {
        let v: Vec<TokenTree> = l.clone().into_iter().collect();
        match v.as_slice() {
            [TokenTree::Ident(k), TokenTree::Ident(n), TokenTree::Punct(c), TokenTree::Ident(t), TokenTree::Punct(eq), rest @ .., TokenTree::Punct(semi)]
                if k == "let"
                    && c.as_char() == ':'
                    && PRIM.contains(&t.to_string().as_str())
                    && eq.as_char() == '='
                    && semi.as_char() == ';' =>
            {
                Some((n.to_string(), rest.iter().cloned().collect()))
            }
            _ => None,
        }
    };
    let scalars: BTreeSet<String> = lets
        .iter()
        .filter_map(|l| parse(l).map(|p| p.0))
        .chain(prim_ports.iter().cloned())
        .collect();
    let mut out = Vec::new();
    for (k, l) in lets.iter().enumerate() {
        let Some((n, e)) = parse(l) else {
            out.push(l.clone());
            continue;
        };
        let reads = lets
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != k)
            .map(|(_, x)| ident_count(x.clone(), &n))
            .sum::<usize>()
            + inits
                .iter()
                .map(|x| ident_count(x.clone(), &n))
                .sum::<usize>();
        let at = inits
            .iter()
            .position(|i| matches!(i.clone().into_iter().collect::<Vec<_>>().as_slice(), [TokenTree::Ident(x)] if *x == n));
        // what it reads: numbers, or what it calls (a name before `(`)
        let v: Vec<TokenTree> = e.clone().into_iter().collect();
        let plain = {
            fn ok(v: &[TokenTree], scalars: &BTreeSet<String>) -> bool {
                v.iter().enumerate().all(|(i, t)| match t {
                    TokenTree::Ident(x) => {
                        let s = x.to_string();
                        let called = matches!(v.get(i + 1), Some(TokenTree::Group(g)) if g.delimiter() == proc_macro2::Delimiter::Parenthesis);
                        let path_or_field = i > 0 && matches!(&v[i - 1], TokenTree::Punct(p) if p.as_char() == '.' || p.as_char() == ':');
                        called || path_or_field || scalars.contains(&s) || ["as", "true", "false"].contains(&s.as_str())
                            || PRIM.contains(&s.as_str())
                    }
                    TokenTree::Group(g) => ok(&g.stream().into_iter().collect::<Vec<_>>(), scalars),
                    _ => true,
                })
            }
            ok(&v, &scalars)
        };
        match at {
            Some(i) if reads == 1 && plain => {
                let id = format_ident!("{}", n);
                inits[i] = quote!(#id: #e);
            }
            _ => out.push(l.clone()),
        }
    }
    (out, inits)
}

/// `let a = inputs.a; let b = inputs.b;` as one `let Inputs { a, b, .. } = inputs;`.
pub(crate) fn merge_input_lets(
    lets: Vec<TokenStream>,
    inputs_name: &Ident,
    all: usize,
) -> Vec<TokenStream> {
    use proc_macro2::TokenTree;
    let field_let = |l: &TokenStream| -> Option<(Ident, Ident)> {
        let v: Vec<TokenTree> = l.clone().into_iter().collect();
        match v.as_slice() {
            [TokenTree::Ident(k), TokenTree::Ident(x), TokenTree::Punct(eq), TokenTree::Ident(i), TokenTree::Punct(dot), TokenTree::Ident(f), TokenTree::Punct(semi)]
                if k == "let"
                    && eq.as_char() == '='
                    && i == "inputs"
                    && dot.as_char() == '.'
                    && semi.as_char() == ';' =>
            {
                Some((x.clone(), f.clone()))
            }
            _ => None,
        }
    };
    let pairs: Vec<(Ident, Ident)> = lets.iter().map_while(field_let).collect();
    if pairs.len() < 2 {
        return lets;
    }
    let binds: Vec<TokenStream> = pairs
        .iter()
        .map(|(x, f)| if x == f { quote!(#x) } else { quote!(#f: #x) })
        .collect();
    let rest = if pairs.len() < all {
        quote!(..)
    } else {
        quote!()
    };
    let mut out = vec![quote!(let #inputs_name { #(#binds,)* #rest } = inputs;)];
    out.extend(lets.into_iter().skip(pairs.len()));
    out
}

/// An expression without the parentheses around the whole of it.
pub(crate) fn unparen(e: TokenStream) -> TokenStream {
    let v: Vec<proc_macro2::TokenTree> = e.clone().into_iter().collect();
    match v.as_slice() {
        [proc_macro2::TokenTree::Group(g)]
            if g.delimiter() == proc_macro2::Delimiter::Parenthesis
                && !g.stream().into_iter().any(
                    |t| matches!(t, proc_macro2::TokenTree::Punct(p) if p.as_char() == ','),
                ) =>
        {
            g.stream()
        }
        _ => e,
    }
}

/// Whether code only reads fields of `self` (and their bits) and compares and joins them:
/// what a `const fn` may do.
pub(crate) fn reads_fields_only(ts: &TokenStream, kept_prim_call: bool) -> bool {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    v.iter().enumerate().all(|(i, t)| match t {
        TokenTree::Ident(n) => {
            let after_dot = i > 0 && matches!(&v[i - 1], TokenTree::Punct(p) if p.as_char() == '.');
            let called = matches!(v.get(i + 1), Some(TokenTree::Group(g)) if g.delimiter() == proc_macro2::Delimiter::Parenthesis);
            match (after_dot, called) {
                (true, true) => kept_prim_call && n.to_string().starts_with("carry_differs"),
                (true, false) => true,
                (false, _) => ["self", "true", "false", "if", "else"].contains(&n.to_string().as_str()),
            }
        }
        // (no comparison: `==` of a type of the program is not `const`)
        TokenTree::Punct(p) => !matches!(p.as_char(), ':' | '?' | '=' | '<' | '>'),
        TokenTree::Group(g) => reads_fields_only(&g.stream(), kept_prim_call),
        TokenTree::Literal(_) => true,
    })
}

/// A whole number without the `as` from one integer type to another around it (`(x as
/// i64)` is `x`): each keeps the value, which is in every type it is written at.
pub(crate) fn uncast(e: TokenStream) -> TokenStream {
    use proc_macro2::{Delimiter, TokenTree};
    const INTS: &[&str] = &[
        "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "usize", "isize",
    ];
    let v: Vec<TokenTree> = e.clone().into_iter().collect();
    if let [TokenTree::Group(g)] = v.as_slice() {
        if g.delimiter() == Delimiter::Parenthesis {
            let w: Vec<TokenTree> = g.stream().into_iter().collect();
            let n = w.len();
            if n >= 3
                && matches!(&w[n - 2], TokenTree::Ident(a) if a == "as")
                && matches!(&w[n - 1], TokenTree::Ident(t) if INTS.contains(&t.to_string().as_str()))
            {
                return uncast(w[..n - 2].iter().cloned().collect());
            }
        }
    }
    e
}

/// `!x`, with `!x.is_some()` written `x.is_none()`.
pub(crate) fn negate(x: TokenStream) -> TokenStream {
    let ts: Vec<proc_macro2::TokenTree> = x.clone().into_iter().collect();
    if let [proc_macro2::TokenTree::Ident(v), proc_macro2::TokenTree::Punct(dot), proc_macro2::TokenTree::Ident(m), proc_macro2::TokenTree::Group(g)] =
        ts.as_slice()
    {
        if dot.as_char() == '.' && m == "is_some" && g.stream().is_empty() {
            return quote!(#v.is_none());
        }
    }
    quote!((!#x))
}

/// How often an identifier is named in some code.
pub(crate) fn ident_count(ts: TokenStream, name: &str) -> usize {
    ts.into_iter()
        .map(|tt| match tt {
            proc_macro2::TokenTree::Ident(i) => usize::from(i == name),
            proc_macro2::TokenTree::Group(g) => ident_count(g.stream(), name),
            _ => 0,
        })
        .sum()
}

pub(crate) fn token_idents(ts: TokenStream, out: &mut BTreeSet<String>) {
    for t in ts {
        match t {
            proc_macro2::TokenTree::Ident(i) => {
                out.insert(i.to_string());
            }
            proc_macro2::TokenTree::Group(g) => token_idents(g.stream(), out),
            _ => {}
        }
    }
}

/// `let`s (each `let name ...;`, in order) without those nothing after them reads.
pub(crate) fn prune_lets(lets: Vec<TokenStream>, tail: &[&TokenStream]) -> Vec<TokenStream> {
    let mut live = BTreeSet::new();
    for t in tail {
        token_idents((*t).clone(), &mut live);
    }
    let mut kept = Vec::new();
    for l in lets.into_iter().rev() {
        let mut it = l.clone().into_iter();
        let name = match (it.next(), it.next()) {
            (Some(proc_macro2::TokenTree::Ident(k)), Some(proc_macro2::TokenTree::Ident(n)))
                if k == "let" && n != "mut" =>
            {
                Some(n.to_string())
            }
            _ => None,
        };
        if name.as_ref().is_some_and(|n| !live.contains(n)) {
            continue;
        }
        token_idents(l.clone(), &mut live);
        kept.push(l);
    }
    kept.reverse();
    kept
}

/// `self.name` read as the local `name`, for these names.
pub(crate) fn self_fields_as_locals(ts: TokenStream, names: &BTreeSet<String>) -> TokenStream {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < v.len() {
        if let (TokenTree::Ident(a), Some(TokenTree::Punct(p)), Some(TokenTree::Ident(n))) =
            (&v[i], v.get(i + 1), v.get(i + 2))
        {
            if a == "self" && p.as_char() == '.' && names.contains(&n.to_string()) {
                out.push(TokenTree::Ident(n.clone()));
                i += 3;
                continue;
            }
        }
        out.push(match &v[i] {
            TokenTree::Group(g) => {
                let mut n = proc_macro2::Group::new(
                    g.delimiter(),
                    self_fields_as_locals(g.stream(), names),
                );
                n.set_span(g.span());
                TokenTree::Group(n)
            }
            t => t.clone(),
        });
        i += 1;
    }
    out.into_iter().collect()
}

/// The arguments of `::std::format!(…)` when these tokens are that and nothing else.
pub(crate) fn format_args_of(ts: &TokenStream) -> Option<TokenStream> {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    let n = v.len();
    if n < 2 {
        return None;
    }
    match (&v[n - 2], &v[n - 1]) {
        (TokenTree::Punct(p), TokenTree::Group(g))
            if p.as_char() == '!'
                && g.delimiter() == proc_macro2::Delimiter::Parenthesis
                && matches!(&v[n - 3], TokenTree::Ident(i) if i == "format")
                && v[..n - 3].iter().all(|t| {
                    matches!(t, TokenTree::Punct(_))
                        || matches!(t, TokenTree::Ident(i) if i == "std")
                }) =>
        {
            Some(g.stream())
        }
        _ => None,
    }
}

/// `f(args)` as `f_into(&mut __text, args)`.
pub(crate) fn into_call(call: &TokenStream) -> Option<TokenStream> {
    use proc_macro2::TokenTree;
    let v: Vec<TokenTree> = call.clone().into_iter().collect();
    match v.as_slice() {
        [TokenTree::Ident(f), TokenTree::Group(g)] => {
            let fi = format_ident!("{}_into", f);
            let args = g.stream();
            Some(quote!(#fi(&mut __text, #args)))
        }
        _ => None,
    }
}

/// `fn`s with one definition written once (`share::share_fns`), on the parsed Rust.
pub(crate) use share::{share_fns, share_tokens};

mod share {
    //! Two `fn`s that say the same are written once, as a person would: the same signature
    //! and body up to the names of their parameters and locals (each consistently renamed),
    //! and up to the names of other `fn`s already found the same. Free `fn`s of one module,
    //! and inherent methods of one type, are compared; merging some may make others the same,
    //! so the comparison is repeated until nothing more merges.
    //!
    //! Only what names the merged `fn` is pointed at the kept one: a path that resolves to it
    //! (a call, a `fn` used as a value, `super::f`, a `use super::{f}`), and a method call on
    //! `self` inside the type's own `impl` (`Self::m`, `T::m`). A field, a local or a method of
    //! another type that happens to be spelt like it is left alone. A `pub` `fn` (or one the
    //! program exports by name) keeps its name and is never removed.
    //!
    //! A free `fn` written the same in two structs' modules, that names nothing else of its
    //! module, is written once in the module around them, where both modules already import
    //! from (`use super::…`), and they import it by name.

    use proc_macro2::{Ident, TokenStream, TokenTree};
    use quote::{quote, ToTokens};
    use std::collections::{BTreeMap, BTreeSet};
    use syn::visit_mut::{self, VisitMut};
    use syn::{Expr, Item, Pat, Token};

    type Methods = BTreeMap<(String, String), String>;

    /// These tokens, read as a Rust file, with their `fn`s shared (as they are, if they do not
    /// read as Rust).
    pub(crate) fn share_tokens(ts: TokenStream) -> TokenStream {
        match syn::parse2::<syn::File>(ts.clone()) {
            Ok(mut f) => {
                share_fns(&mut f.items, &BTreeSet::new(), true);
                f.into_token_stream()
            }
            Err(_) => ts,
        }
    }

    /// The `fn`s of these items (and of the modules among them) that say the same written
    /// once. `keep` names what is kept whatever names it (what the program exports); `moves`
    /// lets a `fn` two structs' modules write the same go to the module around them.
    pub(crate) fn share_fns(items: &mut Vec<Item>, keep: &BTreeSet<String>, moves: bool) {
        merge_scope(items, keep);
        for it in items.iter_mut() {
            if let Item::Mod(m) = it {
                if let Some((_, inner)) = &mut m.content {
                    share_fns(inner, keep, moves);
                }
            }
        }
        if moves && move_shared(items, keep) {
            merge_scope(items, keep);
        }
        drop_unused(items, keep);
    }

    // ------------------------------------------------------------ what a body says

    /// A walk over a body that knows which names are its locals: it either writes the body
    /// in a form that does not depend on the locals' names (`canon`, the key two `fn`s are
    /// compared by), or points the paths to merged `fn`s at the kept ones.
    struct Walk<'a> {
        canon: bool,
        scopes: Vec<BTreeMap<String, String>>,
        next: usize,
        /// Free `fn`s by a bare name (or `self::f`): the name each is written by now.
        fns: &'a BTreeMap<String, String>,
        /// `super::f`: the module around's renames.
        supers: &'a BTreeMap<String, String>,
        /// Methods: `(type, name)` to the name it is written by now.
        methods: &'a Methods,
        /// The type whose `impl` is read (`self.m()`, `Self::m`).
        in_impl: Option<String>,
        /// The names bound by the first alternative of each `|` pattern being read.
        or_first: Vec<BTreeMap<String, String>>,
        or_reuse: Vec<BTreeMap<String, String>>,
        /// Something whose names cannot be followed (an unknown macro, an item in a body).
        opaque: bool,
        changed: bool,
    }

    impl<'a> Walk<'a> {
        fn new(canon: bool, fns: &'a BTreeMap<String, String>, supers: &'a BTreeMap<String, String>, methods: &'a Methods, in_impl: Option<String>) -> Self {
            Walk { canon, scopes: vec![BTreeMap::new()], next: 0, fns, supers, methods, in_impl, or_first: Vec::new(), or_reuse: Vec::new(), opaque: false, changed: false }
        }

        fn local(&self, n: &str) -> Option<&String> {
            self.scopes.iter().rev().find_map(|s| s.get(n))
        }

        fn rename(&mut self, id: &mut Ident, to: &str) {
            if id != to {
                *id = Ident::new(to, id.span());
                self.changed = true;
            }
        }

        /// The names a pattern binds, in the innermost scope. In a pattern that may not match
        /// (`match`, `if let`), a bare name may be a constant or a unit variant (`None`): it
        /// is compared as written (and still hides an outer local of that name).
        fn bind(&mut self, p: &mut Pat, refutable: bool) {
            match p {
                Pat::Ident(pi) => {
                    if let Some((_, sub)) = &mut pi.subpat {
                        self.bind(sub, refutable);
                    }
                    let name = pi.ident.to_string();
                    let sure = !refutable || pi.by_ref.is_some() || pi.mutability.is_some() || pi.subpat.is_some();
                    let to = match self.or_reuse.last().and_then(|m| m.get(&name)) {
                        Some(t) => t.clone(),
                        None if sure && self.canon => {
                            self.next += 1;
                            format!("__l{}", self.next - 1)
                        }
                        None => name.clone(),
                    };
                    if let Some(first) = self.or_first.last_mut() {
                        first.insert(name.clone(), to.clone());
                    }
                    self.scopes.last_mut().unwrap().insert(name, to.clone());
                    if self.canon {
                        pi.ident = Ident::new(&to, pi.ident.span());
                    }
                }
                Pat::Struct(ps) => {
                    for fp in ps.fields.iter_mut() {
                        self.bind(&mut fp.pat, refutable);
                        if self.canon && fp.colon_token.is_none() {
                            fp.colon_token = Some(Default::default());
                        }
                    }
                }
                Pat::TupleStruct(t) => t.elems.iter_mut().for_each(|e| self.bind(e, refutable)),
                Pat::Tuple(t) => t.elems.iter_mut().for_each(|e| self.bind(e, refutable)),
                Pat::Slice(s) => s.elems.iter_mut().for_each(|e| self.bind(e, refutable)),
                Pat::Or(o) => {
                    let mut cases = o.cases.iter_mut();
                    if let Some(first) = cases.next() {
                        self.or_first.push(BTreeMap::new());
                        self.bind(first, refutable);
                        let names = self.or_first.pop().unwrap();
                        self.or_reuse.push(names);
                        for c in cases {
                            self.bind(c, refutable);
                        }
                        self.or_reuse.pop();
                    }
                }
                Pat::Reference(r) => self.bind(&mut r.pat, refutable),
                Pat::Paren(pp) => self.bind(&mut pp.pat, refutable),
                Pat::Type(pt) => {
                    self.visit_type_mut(&mut pt.ty);
                    self.bind(&mut pt.pat, refutable);
                }
                Pat::Lit(_) | Pat::Range(_) | Pat::Path(_) | Pat::Wild(_) | Pat::Rest(_) => {}
                _ => self.opaque = true,
            }
        }

        fn scoped<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
            self.scopes.push(BTreeMap::new());
            let r = f(self);
            self.scopes.pop();
            r
        }

        /// A macro's arguments read as Rust: those of the `format!` family (with the names its
        /// text reads, `{x}`), `vec!` and `matches!`. Another macro cannot be followed.
        fn walk_macro(&mut self, m: &mut syn::Macro) -> bool {
            use syn::parse::Parser;
            use syn::punctuated::Punctuated;
            let name = m.path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default();
            let fmt_at = match name.as_str() {
                "format" | "format_args" | "print" | "println" | "eprint" | "eprintln" | "panic" | "unreachable" | "todo" | "unimplemented" => Some(0),
                "write" | "writeln" | "assert" | "debug_assert" => Some(1),
                "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => Some(2),
                "vec" => None,
                "matches" => {
                    let p = |input: syn::parse::ParseStream| {
                        let e: Expr = input.parse()?;
                        input.parse::<Token![,]>()?;
                        let pat = Pat::parse_multi_with_leading_vert(input)?;
                        let guard = if input.peek(Token![if]) {
                            input.parse::<Token![if]>()?;
                            Some(input.parse::<Expr>()?)
                        } else {
                            None
                        };
                        if input.peek(Token![,]) {
                            input.parse::<Token![,]>()?;
                        }
                        Ok((e, pat, guard))
                    };
                    let Ok((mut e, mut pat, mut guard)) = p.parse2(m.tokens.clone()) else { return false };
                    let before = self.changed;
                    self.changed = false;
                    self.visit_expr_mut(&mut e);
                    self.scoped(|w| {
                        w.bind(&mut pat, true);
                        if let Some(g) = &mut guard {
                            w.visit_expr_mut(g);
                        }
                    });
                    if self.canon || self.changed {
                        let g = guard.iter();
                        m.tokens = quote!(#e, #pat #(if #g)*);
                    }
                    self.changed |= before;
                    return true;
                }
                _ => return false,
            };
            let before = self.changed;
            self.changed = false;
            if let Ok(mut args) = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(m.tokens.clone()) {
                for (k, a) in args.iter_mut().enumerate() {
                    if Some(k) == fmt_at {
                        if let Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) = a {
                            if !self.format_text(s) {
                                return false;
                            }
                            continue;
                        }
                    }
                    self.visit_expr_mut(a);
                }
                if self.canon || self.changed {
                    m.tokens = args.into_token_stream();
                }
            } else if name == "vec" {
                let p = |input: syn::parse::ParseStream| {
                    let a: Expr = input.parse()?;
                    input.parse::<Token![;]>()?;
                    let b: Expr = input.parse()?;
                    Ok((a, b))
                };
                let Ok((mut a, mut b)) = p.parse2(m.tokens.clone()) else { return false };
                self.visit_expr_mut(&mut a);
                self.visit_expr_mut(&mut b);
                if self.canon || self.changed {
                    m.tokens = quote!(#a; #b);
                }
            } else {
                return false;
            }
            self.changed |= before;
            true
        }

        /// A format text's names (`{x}`, `{x:>8}`) as the locals they read are written in the
        /// key; false where it cannot be followed (`{:w$}` reading a local).
        fn format_text(&mut self, s: &mut syn::LitStr) -> bool {
            if !self.canon {
                return true;
            }
            let v = s.value();
            let cs: Vec<char> = v.chars().collect();
            let mut out = String::new();
            let mut i = 0;
            while i < cs.len() {
                let c = cs[i];
                if (c == '{' || c == '}') && cs.get(i + 1) == Some(&c) {
                    out.push(c);
                    out.push(c);
                    i += 2;
                    continue;
                }
                if c != '{' {
                    out.push(c);
                    i += 1;
                    continue;
                }
                let end = match cs[i..].iter().position(|&x| x == '}') {
                    Some(e) => i + e,
                    None => return false,
                };
                let inner: String = cs[i + 1..end].iter().collect();
                let (arg, spec) = match inner.find(':') {
                    Some(k) => (&inner[..k], &inner[k..]),
                    None => (&inner[..], ""),
                };
                if spec.contains('$') {
                    return false;
                }
                let arg = arg.trim();
                let named = arg.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
                let arg = match self.local(arg) {
                    Some(to) if named => to.clone(),
                    _ => arg.to_string(),
                };
                out.push('{');
                out.push_str(&arg);
                out.push_str(spec);
                out.push('}');
                i = end + 1;
            }
            *s = syn::LitStr::new(&out, s.span());
            true
        }

        /// A macro that cannot be read as Rust: its calls `f(…)` (not a method, not a local)
        /// pointed at the kept `fn`s.
        fn rename_tokens(&mut self, ts: TokenStream) -> TokenStream {
            let v: Vec<TokenTree> = ts.into_iter().collect();
            let mut out = Vec::with_capacity(v.len());
            for (i, t) in v.iter().enumerate() {
                match t {
                    TokenTree::Ident(id) => {
                        let n = id.to_string();
                        let call = matches!(v.get(i + 1), Some(TokenTree::Group(g)) if g.delimiter() == proc_macro2::Delimiter::Parenthesis);
                        let after_dot = matches!(i.checked_sub(1).and_then(|j| v.get(j)), Some(TokenTree::Punct(p)) if p.as_char() == '.' || p.as_char() == ':');
                        match self.fns.get(&n) {
                            Some(to) if call && !after_dot && self.local(&n).is_none() => {
                                self.changed = true;
                                out.push(TokenTree::Ident(Ident::new(to, id.span())));
                            }
                            _ => out.push(t.clone()),
                        }
                    }
                    TokenTree::Group(g) => {
                        let mut ng = proc_macro2::Group::new(g.delimiter(), self.rename_tokens(g.stream()));
                        ng.set_span(g.span());
                        out.push(TokenTree::Group(ng));
                    }
                    _ => out.push(t.clone()),
                }
            }
            out.into_iter().collect()
        }
    }

    impl VisitMut for Walk<'_> {
        fn visit_signature_mut(&mut self, s: &mut syn::Signature) {
            for g in s.generics.params.iter_mut() {
                self.visit_generic_param_mut(g);
            }
            for a in s.inputs.iter_mut() {
                match a {
                    syn::FnArg::Typed(pt) => {
                        self.visit_type_mut(&mut pt.ty);
                        self.bind(&mut pt.pat, false);
                    }
                    syn::FnArg::Receiver(r) => self.visit_receiver_mut(r),
                }
            }
            self.visit_return_type_mut(&mut s.output);
        }

        fn visit_block_mut(&mut self, b: &mut syn::Block) {
            self.scoped(|w| visit_mut::visit_block_mut(w, b));
        }

        fn visit_stmt_mut(&mut self, s: &mut syn::Stmt) {
            match s {
                syn::Stmt::Local(l) => {
                    if let Some(init) = &mut l.init {
                        self.visit_expr_mut(&mut init.expr);
                        if let Some((_, d)) = &mut init.diverge {
                            self.visit_expr_mut(d);
                        }
                    }
                    let refutable = l.init.as_ref().is_some_and(|i| i.diverge.is_some());
                    self.bind(&mut l.pat, refutable);
                }
                syn::Stmt::Item(it) => {
                    if self.canon {
                        self.opaque = true;
                    } else {
                        // (an item in a body reads no local of it)
                        let saved = std::mem::replace(&mut self.scopes, vec![BTreeMap::new()]);
                        self.visit_item_mut(it);
                        self.scopes = saved;
                    }
                }
                _ => visit_mut::visit_stmt_mut(self, s),
            }
        }

        fn visit_expr_closure_mut(&mut self, c: &mut syn::ExprClosure) {
            self.scoped(|w| {
                for p in c.inputs.iter_mut() {
                    w.bind(p, false);
                }
                w.visit_return_type_mut(&mut c.output);
                w.visit_expr_mut(&mut c.body);
            });
        }

        fn visit_arm_mut(&mut self, a: &mut syn::Arm) {
            self.scoped(|w| {
                w.bind(&mut a.pat, true);
                if let Some((_, g)) = &mut a.guard {
                    w.visit_expr_mut(g);
                }
                w.visit_expr_mut(&mut a.body);
            });
        }

        fn visit_expr_for_loop_mut(&mut self, f: &mut syn::ExprForLoop) {
            self.visit_expr_mut(&mut f.expr);
            self.scoped(|w| {
                w.bind(&mut f.pat, false);
                w.visit_block_mut(&mut f.body);
            });
        }

        fn visit_expr_if_mut(&mut self, e: &mut syn::ExprIf) {
            self.scoped(|w| {
                w.visit_expr_mut(&mut e.cond);
                w.visit_block_mut(&mut e.then_branch);
            });
            if let Some((_, x)) = &mut e.else_branch {
                self.visit_expr_mut(x);
            }
        }

        fn visit_expr_while_mut(&mut self, e: &mut syn::ExprWhile) {
            self.scoped(|w| {
                w.visit_expr_mut(&mut e.cond);
                w.visit_block_mut(&mut e.body);
            });
        }

        fn visit_expr_let_mut(&mut self, e: &mut syn::ExprLet) {
            self.visit_expr_mut(&mut e.expr);
            self.bind(&mut e.pat, true);
        }

        fn visit_expr_path_mut(&mut self, e: &mut syn::ExprPath) {
            visit_mut::visit_expr_path_mut(self, e);
            if e.qself.is_some() || e.path.leading_colon.is_some() {
                return;
            }
            let segs = &mut e.path.segments;
            if segs.len() == 1 {
                let n = segs[0].ident.to_string();
                if let Some(to) = self.local(&n).cloned() {
                    if self.canon {
                        segs[0].ident = Ident::new(&to, segs[0].ident.span());
                    }
                    return;
                }
                if let Some(to) = self.fns.get(&n).cloned() {
                    self.rename(&mut segs[0].ident, &to);
                }
            } else if segs.len() == 2 {
                let (a, n) = (segs[0].ident.to_string(), segs[1].ident.to_string());
                let to = match a.as_str() {
                    "super" => self.supers.get(&n).cloned(),
                    "self" => self.fns.get(&n).cloned(),
                    "Self" => self.in_impl.clone().and_then(|t| self.methods.get(&(t, n.clone())).cloned()),
                    _ => self.methods.get(&(a.clone(), n.clone())).cloned(),
                };
                if let Some(to) = to {
                    self.rename(&mut segs[1].ident, &to);
                }
            }
        }

        fn visit_expr_method_call_mut(&mut self, mc: &mut syn::ExprMethodCall) {
            if matches!(&*mc.receiver, Expr::Path(p) if p.path.is_ident("self")) {
                if let Some(t) = self.in_impl.clone() {
                    if let Some(to) = self.methods.get(&(t, mc.method.to_string())).cloned() {
                        self.rename(&mut mc.method, &to);
                    }
                }
            }
            visit_mut::visit_expr_method_call_mut(self, mc);
        }

        fn visit_field_value_mut(&mut self, f: &mut syn::FieldValue) {
            let before = self.changed;
            self.changed = false;
            self.visit_expr_mut(&mut f.expr);
            // (`S { x }` with `x` renamed is `S { x: y }`)
            if f.colon_token.is_none() && (self.canon || self.changed) {
                f.colon_token = Some(Default::default());
            }
            self.changed |= before;
        }

        fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
            if !self.walk_macro(m) {
                if self.canon {
                    self.opaque = true;
                } else {
                    m.tokens = self.rename_tokens(m.tokens.clone());
                }
            }
        }

        fn visit_item_impl_mut(&mut self, im: &mut syn::ItemImpl) {
            let saved = std::mem::replace(&mut self.in_impl, impl_type(im));
            visit_mut::visit_item_impl_mut(self, im);
            self.in_impl = saved;
        }

        fn visit_item_fn_mut(&mut self, f: &mut syn::ItemFn) {
            // (a nested `fn` is its own `impl`-less scope)
            let saved = self.in_impl.take();
            let scopes = std::mem::replace(&mut self.scopes, vec![BTreeMap::new()]);
            visit_mut::visit_item_fn_mut(self, f);
            self.scopes = scopes;
            self.in_impl = saved;
        }

        fn visit_impl_item_fn_mut(&mut self, f: &mut syn::ImplItemFn) {
            let scopes = std::mem::replace(&mut self.scopes, vec![BTreeMap::new()]);
            visit_mut::visit_impl_item_fn_mut(self, f);
            self.scopes = scopes;
        }

        fn visit_item_mod_mut(&mut self, _: &mut syn::ItemMod) {
            // (a module's own names are read by its own walk)
        }
    }

    fn impl_type(im: &syn::ItemImpl) -> Option<String> {
        match &*im.self_ty {
            syn::Type::Path(tp) if tp.qself.is_none() => tp.path.get_ident().map(|i| i.to_string()),
            _ => None,
        }
    }

    fn is_doc(a: &syn::Attribute) -> bool {
        a.path().is_ident("doc")
    }

    fn docs(attrs: &[syn::Attribute]) -> Vec<syn::Attribute> {
        attrs.iter().filter(|a| is_doc(a)).cloned().collect()
    }

    /// What a `fn` says, whatever its parameters and locals are named, its own name, its docs,
    /// whether it is `const` and who may call it.
    fn key(sig: &syn::Signature, attrs: &[syn::Attribute], block: &syn::Block, own: String, fns: &BTreeMap<String, String>, methods: &Methods, in_impl: Option<String>) -> String {
        let mut fns = fns.clone();
        let mut methods = methods.clone();
        match &in_impl {
            Some(t) => {
                methods.insert((t.clone(), own.clone()), "__self".into());
            }
            None => {
                fns.insert(own.clone(), "__self".into());
            }
        }
        let empty = BTreeMap::new();
        let mut w = Walk::new(true, &fns, &empty, &methods, in_impl);
        let mut csig = sig.clone();
        let mut cblock = block.clone();
        csig.ident = Ident::new("__self", sig.ident.span());
        csig.constness = None;
        w.visit_signature_mut(&mut csig);
        w.visit_block_mut(&mut cblock);
        let attrs: Vec<&syn::Attribute> = attrs.iter().filter(|a| !is_doc(a)).collect();
        if w.opaque {
            // as written, but for its own name and whether it is `const`
            let mut sig = sig.clone();
            sig.constness = None;
            let one: BTreeMap<String, String> = [(own, "__self".to_string())].into();
            let raw = rename_idents(quote!(#(#attrs)* #sig #block), &one);
            return format!("raw {raw}");
        }
        format!("{}", quote!(#(#attrs)* #csig #cblock))
    }

    fn rename_idents(ts: TokenStream, map: &BTreeMap<String, String>) -> TokenStream {
        ts.into_iter()
            .map(|t| match t {
                TokenTree::Ident(i) => match map.get(&i.to_string()) {
                    Some(n) => TokenTree::Ident(Ident::new(n, i.span())),
                    None => TokenTree::Ident(i),
                },
                TokenTree::Group(g) => {
                    let mut n = proc_macro2::Group::new(g.delimiter(), rename_idents(g.stream(), map));
                    n.set_span(g.span());
                    TokenTree::Group(n)
                }
                t => t,
            })
            .collect()
    }

    fn resolve(map: &BTreeMap<String, String>, n: &str) -> String {
        let mut n = n.to_string();
        while let Some(m) = map.get(&n) {
            n = m.clone();
        }
        n
    }

    /// Docs of `from` the kept `fn`'s do not already say, added after them.
    fn merge_docs(into: &mut Vec<syn::Attribute>, from: &[syn::Attribute]) {
        let mine = docs(into);
        let theirs = docs(from);
        let text = |v: &[syn::Attribute]| v.iter().map(|a| a.to_token_stream().to_string()).collect::<Vec<_>>().join("\n");
        if theirs.is_empty() || text(&mine).contains(&text(&theirs)) {
            return;
        }
        let at = into.iter().rposition(is_doc).map_or(0, |k| k + 1);
        let mut add = Vec::new();
        if !mine.is_empty() {
            add.push(syn::parse_quote!(#[doc = ""]));
        }
        add.extend(theirs);
        into.splice(at..at, add);
    }

    /// Whether these tokens name `name` only as a method on `self` or a path of `Self` or
    /// `ty` (or define it): what the method of `ty` can be pointed elsewhere in.
    fn named_only_as_method(ts: TokenStream, name: &str, ty: &str) -> bool {
        let v: Vec<TokenTree> = ts.into_iter().collect();
        let p = |i: usize, c: char| matches!(v.get(i), Some(TokenTree::Punct(p)) if p.as_char() == c);
        let id = |i: usize, s: &str| matches!(v.get(i), Some(TokenTree::Ident(x)) if x == s);
        for (i, t) in v.iter().enumerate() {
            match t {
                TokenTree::Ident(x) if x == name => {
                    let ok = (i >= 1 && id(i - 1, "fn"))
                        || (i >= 2 && p(i - 1, '.') && id(i - 2, "self"))
                        || (i >= 3 && p(i - 1, ':') && p(i - 2, ':') && (id(i - 3, "Self") || id(i - 3, ty)));
                    if !ok {
                        return false;
                    }
                }
                TokenTree::Group(g) => {
                    if !named_only_as_method(g.stream(), name, ty) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    fn mentions(ts: TokenStream, name: &str) -> bool {
        ts.into_iter().any(|t| match t {
            TokenTree::Ident(i) => i == name,
            TokenTree::Group(g) => mentions(g.stream(), name),
            _ => false,
        })
    }

    fn private(v: &syn::Visibility) -> bool {
        matches!(v, syn::Visibility::Inherited)
    }

    // ------------------------------------------------------------ one module

    /// One module's free `fn`s, and each type's inherent methods, that say the same merged,
    /// until no more do; what names a merged one pointed at the kept one.
    fn merge_scope(items: &mut Vec<Item>, keep: &BTreeSet<String>) {
        let mut fns: BTreeMap<String, String> = BTreeMap::new();
        let mut methods: Methods = BTreeMap::new();
        // the methods of a type whose name is read otherwise than as its own method
        let all: TokenStream = items.iter().filter(|it| !matches!(it, Item::Mod(_))).map(ToTokens::to_token_stream).collect();
        let in_mods: TokenStream = items.iter().filter(|it| matches!(it, Item::Mod(_))).map(ToTokens::to_token_stream).collect();
        // (a `fn` written twice under one name is written once)
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        items.retain(|it| match it {
            Item::Fn(f) => {
                let text = f.to_token_stream().to_string();
                match seen.get(&f.sig.ident.to_string()) {
                    Some(t) if *t == text => false,
                    _ => {
                        seen.insert(f.sig.ident.to_string(), text);
                        true
                    }
                }
            }
            _ => true,
        });
        let mut const_of: BTreeMap<String, bool> = BTreeMap::new();
        let mut const_m: BTreeMap<(String, String), bool> = BTreeMap::new();
        loop {
            let mut more = false;
            // free fns
            let resolved: BTreeMap<String, String> = fns.keys().map(|k| (k.clone(), resolve(&fns, k))).collect();
            let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            for (k, it) in items.iter().enumerate() {
                let Item::Fn(f) = it else { continue };
                let n = f.sig.ident.to_string();
                if fns.contains_key(&n) {
                    continue;
                }
                groups.entry(key(&f.sig, &f.attrs, &f.block, n, &resolved, &methods, None)).or_default().push(k);
            }
            for (_, ks) in groups {
                if ks.len() < 2 {
                    continue;
                }
                let fixed = |k: &usize| match &items[*k] {
                    Item::Fn(f) => !private(&f.vis) || keep.contains(&f.sig.ident.to_string()),
                    _ => true,
                };
                let rep = *ks.iter().find(|k| fixed(k)).unwrap_or(&ks[0]);
                let Item::Fn(r) = &items[rep] else { continue };
                let rn = r.sig.ident.to_string();
                let mut is_const = r.sig.constness.is_some();
                for k in &ks {
                    if *k == rep || fixed(k) {
                        continue;
                    }
                    let Item::Fn(f) = &items[*k] else { continue };
                    if f.sig.ident == rn {
                        continue;
                    }
                    is_const |= f.sig.constness.is_some();
                    fns.insert(f.sig.ident.to_string(), rn.clone());
                    more = true;
                }
                *const_of.entry(rn).or_default() |= is_const;
            }
            // each type's methods
            let mut groups: BTreeMap<(String, String), Vec<(usize, usize)>> = BTreeMap::new();
            for (k, it) in items.iter().enumerate() {
                let Item::Impl(im) = it else { continue };
                if im.trait_.is_some() {
                    continue;
                }
                let Some(t) = impl_type(im) else { continue };
                if !im.generics.params.is_empty() {
                    continue;
                }
                for (j, ii) in im.items.iter().enumerate() {
                    let syn::ImplItem::Fn(f) = ii else { continue };
                    let n = f.sig.ident.to_string();
                    if methods.contains_key(&(t.clone(), n.clone())) {
                        continue;
                    }
                    let key = key(&f.sig, &f.attrs, &f.block, n, &resolved, &methods, Some(t.clone()));
                    groups.entry((t.clone(), key)).or_default().push((k, j));
                }
            }
            for ((t, _), ks) in groups {
                if ks.len() < 2 {
                    continue;
                }
                let get = |(k, j): (usize, usize)| match &items[k] {
                    Item::Impl(im) => match &im.items[j] {
                        syn::ImplItem::Fn(f) => Some(f),
                        _ => None,
                    },
                    _ => None,
                };
                let fixed = |kj: (usize, usize)| {
                    get(kj).is_none_or(|f| {
                        let n = f.sig.ident.to_string();
                        // (a method named otherwise than as its own: a call on another value
                        // may be to it)
                        !private(&f.vis) || keep.contains(&n) || mentions(in_mods.clone(), &n) || !named_only_as_method(all.clone(), &n, &t)
                    })
                };
                let Some(&rep) = ks.iter().find(|kj| get(**kj).is_some_and(|f| !private(&f.vis))).or(ks.first()) else { continue };
                let Some(r) = get(rep) else { continue };
                let rn = r.sig.ident.to_string();
                let mut is_const = r.sig.constness.is_some();
                for kj in &ks {
                    if *kj == rep || fixed(*kj) {
                        continue;
                    }
                    let f = get(*kj).unwrap();
                    if f.sig.ident == rn {
                        continue;
                    }
                    is_const |= f.sig.constness.is_some();
                    methods.insert((t.clone(), f.sig.ident.to_string()), rn.clone());
                    more = true;
                }
                *const_m.entry((t, rn)).or_default() |= is_const;
            }
            // (a method's chain of merges ends at a kept one)
            let keys: Vec<(String, String)> = methods.keys().cloned().collect();
            for k in keys {
                let mut to = methods[&k].clone();
                while let Some(n) = methods.get(&(k.0.clone(), to.clone())) {
                    to = n.clone();
                }
                methods.insert(k, to);
            }
            if !more {
                break;
            }
        }
        if fns.is_empty() && methods.is_empty() {
            return;
        }
        let fns: BTreeMap<String, String> = fns.keys().map(|k| (k.clone(), resolve(&fns, k))).collect();
        // the kept `fn`s: `const` where one merged into them was, with the docs of each
        let mut merged_docs: BTreeMap<String, Vec<Vec<syn::Attribute>>> = BTreeMap::new();
        let mut merged_mdocs: BTreeMap<(String, String), Vec<Vec<syn::Attribute>>> = BTreeMap::new();
        items.retain(|it| match it {
            Item::Fn(f) => {
                let n = f.sig.ident.to_string();
                match fns.get(&n) {
                    Some(to) => {
                        merged_docs.entry(to.clone()).or_default().push(docs(&f.attrs));
                        false
                    }
                    None => true,
                }
            }
            _ => true,
        });
        for it in items.iter_mut() {
            match it {
                Item::Fn(f) => {
                    let n = f.sig.ident.to_string();
                    if const_of.get(&n).copied().unwrap_or(false) {
                        f.sig.constness = Some(Default::default());
                    }
                    for d in merged_docs.get(&n).into_iter().flatten() {
                        merge_docs(&mut f.attrs, d);
                    }
                }
                Item::Impl(im) if im.trait_.is_none() => {
                    let Some(t) = impl_type(im) else { continue };
                    im.items.retain(|ii| match ii {
                        syn::ImplItem::Fn(f) => match methods.get(&(t.clone(), f.sig.ident.to_string())) {
                            Some(to) => {
                                merged_mdocs.entry((t.clone(), to.clone())).or_default().push(docs(&f.attrs));
                                false
                            }
                            None => true,
                        },
                        _ => true,
                    });
                }
                _ => {}
            }
        }
        for it in items.iter_mut() {
            let Item::Impl(im) = it else { continue };
            let Some(t) = impl_type(im) else { continue };
            for ii in im.items.iter_mut() {
                let syn::ImplItem::Fn(f) = ii else { continue };
                let k = (t.clone(), f.sig.ident.to_string());
                if const_m.get(&k).copied().unwrap_or(false) {
                    f.sig.constness = Some(Default::default());
                }
                for d in merged_mdocs.get(&k).into_iter().flatten() {
                    merge_docs(&mut f.attrs, d);
                }
            }
        }
        repoint(items, &fns, &BTreeMap::new(), &methods);
    }

    /// What names a merged `fn` in these items (and the modules among them that can name it)
    /// pointed at the kept one.
    fn repoint(items: &mut [Item], fns: &BTreeMap<String, String>, supers: &BTreeMap<String, String>, methods: &Methods) {
        for it in items.iter_mut() {
            if let Item::Mod(m) = it {
                if let Some((_, inner)) = &mut m.content {
                    // what the module names by a bare name of what is around it: by a glob,
                    // what it does not define itself; by name, what it imports
                    let mut own = BTreeSet::new();
                    for x in inner.iter() {
                        if !matches!(x, Item::Use(_)) {
                            crate::post::defined_names(x.to_token_stream(), &mut own);
                        }
                    }
                    let mut visible = BTreeMap::new();
                    for x in inner.iter_mut() {
                        let Item::Use(u) = x else { continue };
                        if let syn::UseTree::Path(p) = &mut u.tree {
                            if p.ident == "super" {
                                rename_use(&mut p.tree, fns, &own, &mut visible);
                            }
                        }
                    }
                    let none = BTreeMap::new();
                    repoint(inner, &visible, fns, &none);
                }
                continue;
            }
            let mut w = Walk::new(false, fns, supers, methods, None);
            w.visit_item_mut(it);
        }
    }

    /// A `use super::…` tree with each merged `fn` it imports by name named as the kept one
    /// (once); what the module then names by a bare name of them.
    fn rename_use(t: &mut syn::UseTree, fns: &BTreeMap<String, String>, own: &BTreeSet<String>, visible: &mut BTreeMap<String, String>) {
        match t {
            syn::UseTree::Glob(_) => {
                for (a, b) in fns {
                    if !own.contains(a) {
                        visible.insert(a.clone(), b.clone());
                    }
                }
            }
            syn::UseTree::Name(n) => {
                if let Some(to) = fns.get(&n.ident.to_string()) {
                    n.ident = Ident::new(to, n.ident.span());
                }
            }
            syn::UseTree::Rename(r) => {
                if let Some(to) = fns.get(&r.ident.to_string()) {
                    r.ident = Ident::new(to, r.ident.span());
                }
            }
            syn::UseTree::Group(g) => {
                for x in g.items.iter_mut() {
                    rename_use(x, fns, own, visible);
                }
                let mut seen = BTreeSet::new();
                let items: Vec<syn::UseTree> = std::mem::take(&mut g.items).into_iter().filter(|x| seen.insert(x.to_token_stream().to_string())).collect();
                g.items = items.into_iter().collect();
            }
            syn::UseTree::Path(_) => {}
        }
    }

    // ------------------------------------------------------------ across modules

    /// A free `fn` written the same in two modules that both import from the module around
    /// them, naming nothing else of its own module, written once around them: the modules
    /// import it by name. Whether one moved.
    fn move_shared(items: &mut Vec<Item>, keep: &BTreeSet<String>) -> bool {
        let mut outer = BTreeSet::new();
        let mut outer_uses = BTreeSet::new();
        for it in items.iter() {
            crate::post::defined_names(it.to_token_stream(), &mut outer);
            if let Item::Use(u) = it {
                outer_uses.insert(u.tree.to_token_stream().to_string());
            }
        }
        outer.extend(keep.iter().cloned());
        for it in items.iter() {
            let Item::Mod(m) = it else { continue };
            for x in m.content.iter().flat_map(|c| c.1.iter()) {
                let public = match x {
                    Item::Const(i) => !private(&i.vis),
                    Item::Enum(i) => !private(&i.vis),
                    Item::Fn(i) => !private(&i.vis),
                    Item::Static(i) => !private(&i.vis),
                    Item::Struct(i) => !private(&i.vis),
                    Item::Trait(i) => !private(&i.vis),
                    Item::Type(i) => !private(&i.vis),
                    Item::Union(i) => !private(&i.vis),
                    Item::Use(i) => !private(&i.vis),
                    Item::Mod(i) => !private(&i.vis),
                    _ => false,
                };
                if public {
                    crate::post::defined_names(x.to_token_stream(), &mut outer);
                }
            }
        }
        // per module: the `fn`s that may move, by what they say
        let mut by_key: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        for (k, it) in items.iter().enumerate() {
            let Item::Mod(m) = it else { continue };
            let Some((_, inner)) = &m.content else { continue };
            let imports = inner.iter().any(|x| matches!(x, Item::Use(u) if matches!(&u.tree, syn::UseTree::Path(p) if p.ident == "super")));
            if !imports {
                continue;
            }
            let mut own = BTreeSet::new();
            for x in inner {
                crate::post::defined_names(x.to_token_stream(), &mut own);
            }
            // a trait the module imports for its methods (`use … as _;`) that the module
            // around does not
            let traits_here = inner.iter().any(|x| match x {
                Item::Use(u) => {
                    let s = u.tree.to_token_stream().to_string();
                    s.ends_with("as _") && !outer_uses.contains(&s)
                }
                _ => false,
            });
            for x in inner {
                let Item::Fn(f) = x else { continue };
                if !private(&f.vis) {
                    continue;
                }
                let n = f.sig.ident.to_string();
                let mut named = BTreeSet::new();
                crate::post::token_idents(f.to_token_stream(), &mut named);
                if named.contains("super") || named.contains("self") || named.iter().any(|x| *x != n && own.contains(x)) {
                    continue;
                }
                if traits_here {
                    struct Calls(bool);
                    impl<'v> syn::visit::Visit<'v> for Calls {
                        fn visit_expr_method_call(&mut self, _: &'v syn::ExprMethodCall) {
                            self.0 = true;
                        }
                        fn visit_macro(&mut self, _: &'v syn::Macro) {
                            self.0 = true;
                        }
                    }
                    let mut c = Calls(false);
                    syn::visit::Visit::visit_item_fn(&mut c, f);
                    if c.0 {
                        continue;
                    }
                }
                let key = key(&f.sig, &f.attrs, &f.block, n.clone(), &BTreeMap::new(), &BTreeMap::new(), None);
                by_key.entry(key).or_default().push((k, n));
            }
        }
        let mut moved = false;
        for (_, fs) in by_key {
            let mods: BTreeSet<usize> = fs.iter().map(|f| f.0).collect();
            if mods.len() < 2 || mods.len() != fs.len() {
                continue;
            }
            // named as the first that names nothing around, nor anything in the others
            let own_of = |k: usize| {
                let mut own = BTreeSet::new();
                if let Item::Mod(m) = &items[k] {
                    for x in &m.content.as_ref().unwrap().1 {
                        if !matches!(x, Item::Fn(f) if fs.iter().any(|(j, n)| *j == k && f.sig.ident == n)) {
                            crate::post::defined_names(x.to_token_stream(), &mut own);
                        }
                    }
                }
                own
            };
            let Some(name) = fs.iter().map(|f| f.1.clone()).find(|n| !outer.contains(n) && fs.iter().all(|(k, _)| !own_of(*k).contains(n))) else { continue };
            let mut taken: Option<syn::ItemFn> = None;
            let mut extra_docs = Vec::new();
            for (k, n) in &fs {
                let Item::Mod(m) = &mut items[*k] else { continue };
                let inner = &mut m.content.as_mut().unwrap().1;
                let at = inner.iter().position(|x| matches!(x, Item::Fn(f) if f.sig.ident == n)).unwrap();
                let Item::Fn(f) = inner.remove(at) else { unreachable!() };
                match &taken {
                    None => taken = Some(f),
                    Some(_) => extra_docs.push(docs(&f.attrs)),
                }
                // imported by name where the module imports by name
                for x in inner.iter_mut() {
                    let Item::Use(u) = x else { continue };
                    let syn::UseTree::Path(p) = &mut u.tree else { continue };
                    if p.ident != "super" {
                        continue;
                    }
                    let id = Ident::new(&name, proc_macro2::Span::call_site());
                    match &mut *p.tree {
                        syn::UseTree::Glob(_) => {}
                        syn::UseTree::Group(g) => g.items.push(syn::parse_quote!(#id)),
                        other => {
                            let o = other.clone();
                            *other = syn::parse_quote!({#o, #id});
                        }
                    }
                    break;
                }
                if *n != name {
                    let map: BTreeMap<String, String> = [(n.clone(), name.clone())].into();
                    repoint(inner, &map, &BTreeMap::new(), &BTreeMap::new());
                }
            }
            let mut f = taken.unwrap();
            f.sig.ident = Ident::new(&name, f.sig.ident.span());
            for d in &extra_docs {
                merge_docs(&mut f.attrs, d);
            }
            items.push(Item::Fn(f));
            outer.insert(name);
            moved = true;
        }
        moved
    }

    /// A private free `fn` nothing names is not written (nor what only it named).
    fn drop_unused(items: &mut Vec<Item>, keep: &BTreeSet<String>) {
        loop {
            let all: Vec<TokenStream> = items.iter().map(ToTokens::to_token_stream).collect();
            let unused: Vec<usize> = items
                .iter()
                .enumerate()
                .filter_map(|(k, it)| {
                    let Item::Fn(f) = it else { return None };
                    let n = f.sig.ident.to_string();
                    if !private(&f.vis) || keep.contains(&n) {
                        return None;
                    }
                    let named = all.iter().enumerate().any(|(j, ts)| {
                        if j == k {
                            // (its own name once is its definition)
                            let mut c = 0;
                            count(ts.clone(), &n, &mut c);
                            c > 1
                        } else {
                            mentions(ts.clone(), &n)
                        }
                    });
                    (!named).then_some(k)
                })
                .collect();
            if unused.is_empty() {
                return;
            }
            for k in unused.into_iter().rev() {
                items.remove(k);
            }
        }
    }

    fn count(ts: TokenStream, n: &str, c: &mut usize) {
        for t in ts {
            match t {
                TokenTree::Ident(i) if i == n => *c += 1,
                TokenTree::Group(g) => count(g.stream(), n, c),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> TokenStream {
        s.parse().expect("tokens")
    }

    /// The tokens written out without spaces (how a text is spaced depends on how its
    /// tokens were made).
    fn text(t: TokenStream) -> String {
        t.to_string().split_whitespace().collect()
    }

    #[test]
    fn prune_lets_keeps_what_is_read_after() {
        let lets = vec![ts("let a = 1;"), ts("let b = a + 1;"), ts("let c = 3;")];
        let tail = ts("b");
        let kept: Vec<String> = prune_lets(lets, &[&tail]).into_iter().map(text).collect();
        assert_eq!(kept, ["leta=1;", "letb=a+1;"]);
    }

    /// The items after `share_tokens`, written without spaces.
    fn shared(t: TokenStream) -> String {
        text(share_tokens(t))
    }

    #[test]
    fn share_merges_fns_that_differ_only_in_their_locals_names() {
        let out = shared(quote!(
            fn int8(n: i32) -> bool {
                let m = n;
                matches!(m, -128..=127)
            }
            /// A small one.
            const fn small(p: i32) -> bool {
                let q = p;
                matches!(q, -128..=127)
            }
            pub const X: bool = int8(3) && small(4);
        ));
        assert_eq!(out.matches("matches!").count(), 1, "{out}");
        // the first's name, `const` as one of them was, with the other's doc
        assert!(out.contains("#[doc=r\"Asmallone.\"]constfnint8(n:i32)"), "{out}");
        assert!(out.contains("int8(3)&&int8(4)"), "{out}");
        // and a text's names are the locals they read
        let out = shared(quote!(
            fn a(x: i32) -> String { format!("x is {x}") }
            fn b(y: i32) -> String { format!("x is {y}") }
            fn c(x: i32) -> String { format!("{}", "{x}") }
            fn d(y: i32) -> String { format!("{}", "{y}") }
            pub fn all() -> [String; 4] { [a(1), b(2), c(3), d(4)] }
        ));
        assert!(out.contains("[a(1),a(2),c(3),d(4)]"), "{out}");
    }

    #[test]
    fn share_points_only_calls_at_the_kept_fn() {
        // `b` is merged into `a`; the field `b`, the method `b` of another type and the
        // local `b` are other things spelt the same
        let out = shared(quote!(
            pub struct P { pub b: i32 }
            impl P { pub fn b(&self) -> i32 { self.b } }
            fn a(x: i32) -> i32 { x * 2 }
            fn b(y: i32) -> i32 { y * 2 }
            pub fn c(p: &P) -> i32 {
                let k = b(p.b) + p.b();
                let b = 3;
                k + b + P { b }.b
            }
        ));
        assert!(!out.contains("fnb(y"), "{out}");
        assert!(out.contains("letk=a(p.b)+p.b();"), "{out}");
        assert!(out.contains("letb=3;k+b+P{b}.b"), "{out}");
        assert!(out.contains("pubstructP{pubb:i32}"), "{out}");
        assert!(out.contains("pubfnb(&self)->i32{self.b}"), "{out}");
    }

    #[test]
    fn share_keeps_apart_what_only_looks_the_same() {
        // a pattern that may not match names its constant as written; a shadowing `match`
        // arm reads its own binding, not the parameter
        let out = shared(quote!(
            fn a(v: Option<i32>, x: i32) -> i32 { match v { Some(x) => x, None => x } }
            fn b(v: Option<i32>, y: i32) -> i32 { match v { Some(x) => y, None => y } }
            pub fn all() -> i32 { a(None, 1) + b(None, 2) }
        ));
        assert!(out.contains("a(None,1)+b(None,2)"), "{out}");
    }

    #[test]
    fn share_repeats_until_nothing_more_merges() {
        // `c` and `d` say the same only once `a` and `b` are found the same
        let out = shared(quote!(
            fn a(x: i32) -> i32 { x + 1 }
            fn b(y: i32) -> i32 { y + 1 }
            fn c(z: i32) -> i32 { a(z) * 2 }
            fn d(w: i32) -> i32 { b(w) * 2 }
            pub fn all() -> i32 { c(1) + d(2) }
        ));
        assert!(out.contains("c(1)+c(2)"), "{out}");
        assert!(out.contains("fnc(z:i32)->i32{a(z)*2}"), "{out}");
        assert!(!out.contains("fnb(") && !out.contains("fnd("), "{out}");
    }

    #[test]
    fn share_merges_a_types_own_methods_only() {
        let out = shared(quote!(
            pub struct P { x: i32 }
            pub struct Q { x: i32 }
            impl P {
                fn m(&self) -> i32 { self.x + 1 }
                fn n(&self) -> i32 { self.x + 1 }
                pub fn get(&self) -> i32 { self.m() + self.n() + Self::n(self) }
            }
            impl Q {
                fn m(&self) -> i32 { self.x + 1 }
                pub fn get(&self) -> i32 { self.m() }
            }
        ));
        // `P::n` is `P::m`; `Q::m` is another type's, kept
        assert!(out.contains("self.m()+self.m()+Self::m(self)"), "{out}");
        assert_eq!(out.matches("fnm(&self)").count(), 2, "{out}");
        assert!(!out.contains("fnn("), "{out}");
        // a method named on a value whose type is not known here is not merged
        let out = shared(quote!(
            pub struct P { x: i32 }
            impl P {
                fn m(&self) -> i32 { self.x + 1 }
                fn n(&self) -> i32 { self.x + 1 }
                pub fn get(&self, o: &P) -> i32 { self.m() + o.n() }
            }
        ));
        assert!(out.contains("fnn(&self)"), "{out}");
    }

    #[test]
    fn share_moves_a_fn_two_modules_write_the_same() {
        let out = shared(quote!(
            pub struct Pair { pub s: String }
            pub use a::*;
            mod a {
                use super::Pair;
                fn p_s(n: i32) -> String { format!("x is {n}") }
                pub fn ma(n: i32) -> Pair { Pair { s: p_s(n) } }
            }
            pub use b::*;
            mod b {
                use super::{Pair};
                fn q_s(m: i32) -> String { format!("x is {m}") }
                pub fn mb(n: i32) -> Pair { Pair { s: q_s(n) } }
            }
            // a module that imports nothing keeps its own
            mod c {
                fn r_s(m: i32) -> String { format!("x is {m}") }
                pub fn mc(n: i32) -> String { r_s(n) }
            }
        ));
        assert!(out.contains("moda{usesuper::{Pair,p_s};pubfnma"), "{out}");
        assert!(out.contains("modb{usesuper::{Pair,p_s};pubfnmb(n:i32)->Pair{Pair{s:p_s(n)}}}"), "{out}");
        assert!(out.ends_with("fnp_s(n:i32)->String{format!(\"xis{n}\")}"), "{out}");
        assert!(out.contains("fnr_s(m:i32)"), "{out}");
    }

    #[test]
    fn short_paths_name_what_they_shorten() {
        let mut used = BTreeSet::new();
        let out = short_paths(
            ts("fn f() -> ::core::option::Option<::std::string::String> { None }"),
            &mut used,
        );
        assert_eq!(text(out), "fnf()->Option<String>{None}");
        assert_eq!(used, ["Option", "String"].into_iter().collect(), "{used:?}");
    }

    #[test]
    fn shift_relative_moves_paths_in() {
        let out = shift_relative(ts("self::a::f(super::b, crate::c, x.self_y)"), 1);
        assert_eq!(text(out), "super::a::f(super::super::b,crate::c,x.self_y)");
        assert_eq!(text(shift_relative(ts("self::a"), 0)), "self::a");
    }

    #[test]
    fn without_module_names_a_modules_items_from_inside() {
        let out = without_module(
            ts("struct L { at: shapes::Point, b: a::shapes::Q }"),
            "shapes",
        );
        assert_eq!(text(out), "structL{at:Point,b:a::shapes::Q}");
    }

    #[test]
    fn narrow_super_glob_imports_by_name() {
        let defined: BTreeSet<String> = ["Event", "Other"].iter().map(|s| s.to_string()).collect();
        // as the generator writes it (`quote!`)
        let module = quote!(
            pub use m::*;
            mod m {
                use super::*;
                pub struct M {
                    e: Event,
                }
            }
        );
        let out = narrow_super_glob(module, &defined, &BTreeSet::new());
        assert_eq!(
            text(out),
            "pubusem::*;modm{usesuper::Event;pubstructM{e:Event,}}"
        );
        // a module that names nothing of the expansion imports nothing
        let out = narrow_super_glob(
            quote!(
                mod n {
                    use super::*;
                    pub struct N {
                        x: i32,
                    }
                }
            ),
            &defined,
            &BTreeSet::new(),
        );
        assert_eq!(text(out), "modn{pubstructN{x:i32,}}");
    }

    #[test]
    fn home_items_puts_an_item_beside_its_one_user() {
        let items = vec![
            ts("pub struct Helper { x: i32 }"),
            ts("pub use m::*; mod m { pub struct M { h: Helper } }"),
        ];
        let out: Vec<String> = home_items(items).into_iter().map(text).collect();
        let all = out.join(" ");
        assert!(
            all.contains("modm{pubstructM{h:Helper}pubstructHelper{x:i32}}")
                || all.contains("modm{pubstructHelper{x:i32}pubstructM{h:Helper}}"),
            "{all}"
        );
    }
}
