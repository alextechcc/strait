//! The passes over the written Rust tokens, after the code generator has written them: where
//! items go (`home_items`), what a module imports (`narrow_super_glob`), short paths, `let`s
//! inlined or pruned, `fn`s written twice merged, and the small token helpers they share.
//! None of them reads the generator's state.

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

/// A program's name that is a Rust keyword (`type`, the field a type computes): written as a
/// raw identifier, `r#type`. The generator's own `type Name = …;` (a name follows it) is left.
pub(crate) fn raw_program_keywords(ts: TokenStream) -> TokenStream {
    use proc_macro2::{Group, TokenTree};
    let toks: Vec<TokenTree> = ts.into_iter().collect();
    let mut out = Vec::with_capacity(toks.len());
    for (k, t) in toks.iter().enumerate() {
        out.push(match t {
            TokenTree::Ident(i)
                if i == "type" && !matches!(toks.get(k + 1), Some(TokenTree::Ident(_))) =>
            {
                TokenTree::Ident(Ident::new_raw("type", i.span()))
            }
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), raw_program_keywords(g.stream()));
                ng.set_span(g.span());
                TokenTree::Group(ng)
            }
            other => other.clone(),
        });
    }
    out.into_iter().collect()
}

pub(crate) fn is_keyword_pub(n: &str) -> bool {
    is_keyword(n)
}

/// Whether a name is one of Rust's keywords (a program's name that is one takes a `_`).
pub(crate) fn is_keyword(n: &str) -> bool {
    matches!(
        n,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
            | "gen"
    )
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

/// A step two structs Rust runs both make, written once: a free `fn` with the same body in
/// two structs' modules (`fn p_s(n: i32) -> String`, for `Pair.s` read by `A` and `B`),
/// that names nothing else of its module, is taken out of them and given back as an item of
/// its own, which both use (named as the first names it; the others' calls are pointed at
/// it). The items, and the steps taken out.
pub(crate) fn share_steps(items: Vec<TokenStream>) -> (Vec<TokenStream>, Vec<TokenStream>) {
    use proc_macro2::{Delimiter, Group, TokenTree};
    // each struct's module: its tokens before the braces, and its items
    let mut mods: Vec<Option<(Vec<TokenTree>, Group, syn::File)>> = Vec::new();
    for it in &items {
        let parsed = struct_module(it).and_then(|_| {
            let v: Vec<TokenTree> = it.clone().into_iter().collect();
            let TokenTree::Group(g) = v.last()?.clone() else { return None };
            let f = syn::parse2::<syn::File>(g.stream());
            let mut f = f.ok()?;
            // (a step too small for a `fn` of its own is written where it is used first)
            crate::tidy::inline_small_fns(&mut f.items);
            Some((v[..v.len() - 1].to_vec(), g, f))
        });
        mods.push(parsed);
    }
    let mut top: BTreeSet<String> = BTreeSet::new();
    for (it, m) in items.iter().zip(&mods) {
        if m.is_none() {
            defined_names(it.clone(), &mut top);
        }
    }
    // the free `fn`s of each module that name nothing else of it, by their body
    let mut by_body: BTreeMap<String, Vec<(usize, String, syn::ItemFn)>> = BTreeMap::new();
    for (k, m) in mods.iter().enumerate() {
        let Some((_, _, f)) = m else { continue };
        let mut own = BTreeSet::new();
        for it in &f.items {
            defined_names(quote::ToTokens::to_token_stream(it), &mut own);
        }
        own.remove("fn");
        // the names the module's other items use
        let mut used = BTreeSet::new();
        for it in &f.items {
            if !matches!(it, syn::Item::Fn(_)) {
                token_idents(quote::ToTokens::to_token_stream(it), &mut used);
            }
        }
        for it in &f.items {
            let syn::Item::Fn(func) = it else { continue };
            let name = func.sig.ident.to_string();
            if !used.contains(&name) {
                continue;
            }
            let ts = quote::ToTokens::to_token_stream(func);
            let mut named = BTreeSet::new();
            token_idents(ts, &mut named);
            if named.contains("super") || named.iter().any(|n| *n != name && own.contains(n)) {
                continue;
            }
            let mut anon = func.clone();
            anon.sig.ident = Ident::new("__self", anon.sig.ident.span());
            let key = quote::ToTokens::to_token_stream(&anon).to_string();
            by_body.entry(key).or_default().push((k, name, func.clone()));
        }
    }
    // the modules that already read an item of the expansion outside them (a type two
    // structs share): only those take a step from outside too, so that an expansion whose
    // modules read nothing outside them still goes where `use super::…` cannot be written
    // (in a function body)
    let reads_outside: Vec<bool> = mods
        .iter()
        .map(|m| {
            m.as_ref().is_some_and(|(_, g, _)| {
                let mut named = BTreeSet::new();
                token_idents(g.stream(), &mut named);
                named.iter().any(|n| top.contains(n))
            })
        })
        .collect();
    let mut shared = Vec::new();
    // per module: the `fn`s taken out, and the calls to point elsewhere
    let mut taken: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    let mut renames: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    for (_, fs) in by_body {
        let modules: BTreeSet<usize> = fs.iter().map(|f| f.0).collect();
        if modules.len() < 2 || modules.iter().any(|k| !reads_outside[*k]) {
            continue;
        }
        let name = fs[0].1.clone();
        if top.contains(&name) {
            continue;
        }
        top.insert(name.clone());
        for (k, n, _) in &fs {
            taken.entry(*k).or_default().insert(n.clone());
            if *n != name {
                renames.entry(*k).or_default().insert(n.clone(), name.clone());
            }
        }
        shared.push(quote::ToTokens::to_token_stream(&fs[0].2));
    }
    if shared.is_empty() {
        return (items, shared);
    }
    // a call `old(…)` (not a method, not a definition) pointed at the shared `fn`
    fn rename_calls(ts: TokenStream, map: &BTreeMap<String, String>) -> TokenStream {
        let v: Vec<TokenTree> = ts.into_iter().collect();
        let mut out = Vec::with_capacity(v.len());
        for (i, t) in v.iter().enumerate() {
            match t {
                TokenTree::Ident(id) => {
                    let call = matches!(v.get(i + 1), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis);
                    let after_dot = matches!(i.checked_sub(1).and_then(|j| v.get(j)), Some(TokenTree::Punct(p)) if p.as_char() == '.');
                    let after_fn = matches!(i.checked_sub(1).and_then(|j| v.get(j)), Some(TokenTree::Ident(k)) if k == "fn");
                    match map.get(&id.to_string()) {
                        Some(n) if call && !after_dot && !after_fn => out.push(TokenTree::Ident(Ident::new(n, id.span()))),
                        _ => out.push(t.clone()),
                    }
                }
                TokenTree::Group(g) => {
                    let mut n = Group::new(g.delimiter(), rename_calls(g.stream(), map));
                    n.set_span(g.span());
                    out.push(TokenTree::Group(n));
                }
                _ => out.push(t.clone()),
            }
        }
        out.into_iter().collect()
    }
    let items = items
        .into_iter()
        .zip(mods)
        .enumerate()
        .map(|(k, (it, m))| {
            let (Some(gone), Some((head, g, f))) = (taken.get(&k), m) else { return it };
            let kept: Vec<TokenStream> = f
                .items
                .iter()
                .filter(|x| !matches!(x, syn::Item::Fn(func) if gone.contains(&func.sig.ident.to_string())))
                .map(quote::ToTokens::to_token_stream)
                .collect();
            let mut inner: TokenStream = kept.into_iter().collect();
            if let Some(map) = renames.get(&k) {
                inner = rename_calls(inner, map);
            }
            let mut ng = Group::new(Delimiter::Brace, inner);
            ng.set_span(g.span());
            let mut v = head;
            v.push(TokenTree::Group(ng));
            v.into_iter().collect()
        })
        .collect();
    (items, shared)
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
    ("::graph_runtime::Mismatch", "Mismatch", true),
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

/// Free `fn`s written twice with the same body under two names (two conditions that say the
/// same) written once, and the other name's uses pointed at it.
pub(crate) fn dedup_fns(helpers: Vec<TokenStream>) -> Vec<TokenStream> {
    use proc_macro2::TokenTree;
    fn name_of(ts: &TokenStream) -> Option<String> {
        let mut prev_fn = false;
        for t in ts.clone() {
            match t {
                TokenTree::Ident(i) if prev_fn => return Some(i.to_string()),
                TokenTree::Ident(i) if i == "fn" => prev_fn = true,
                TokenTree::Ident(i) if i == "impl" => return None,
                _ => {}
            }
        }
        None
    }
    fn rename(ts: TokenStream, map: &BTreeMap<String, String>) -> TokenStream {
        ts.into_iter()
            .map(|t| match t {
                TokenTree::Ident(i) => match map.get(&i.to_string()) {
                    Some(n) => TokenTree::Ident(Ident::new(n, i.span())),
                    None => TokenTree::Ident(i),
                },
                TokenTree::Group(g) => {
                    let mut n = proc_macro2::Group::new(g.delimiter(), rename(g.stream(), map));
                    n.set_span(g.span());
                    TokenTree::Group(n)
                }
                t => t,
            })
            .collect()
    }
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let mut out = Vec::new();
    for h in helpers {
        if let Some(n) = name_of(&h) {
            let one: BTreeMap<String, String> = [(n.clone(), "__self".to_string())].into();
            let key = rename(h.clone(), &one).to_string();
            if let Some(f) = first.get(&key) {
                map.insert(n, f.clone());
                continue;
            }
            first.insert(key, n);
        }
        out.push(h);
    }
    let mut out: Vec<TokenStream> = if map.is_empty() {
        out
    } else {
        out.into_iter().map(|h| rename(h, &map)).collect()
    };
    // and a free `fn` nothing names (a comparison a setter that reduces its input does not
    // make) is not written
    loop {
        let names: Vec<Option<String>> = out.iter().map(name_of).collect();
        let mut used = BTreeSet::new();
        for (h, n) in out.iter().zip(&names) {
            let mut ids = BTreeSet::new();
            token_idents(h.clone(), &mut ids);
            if let Some(n) = n {
                // its own name, once, is its definition
                let mut count = 0;
                fn count_ident(ts: TokenStream, n: &str, c: &mut usize) {
                    for t in ts {
                        match t {
                            TokenTree::Ident(i) if i == n => *c += 1,
                            TokenTree::Group(g) => count_ident(g.stream(), n, c),
                            _ => {}
                        }
                    }
                }
                count_ident(h.clone(), n, &mut count);
                if count < 2 {
                    ids.remove(n);
                }
            }
            used.extend(ids);
        }
        let before = out.len();
        out = out
            .into_iter()
            .zip(names)
            .filter(|(_, n)| n.as_ref().is_none_or(|n| used.contains(n)))
            .map(|(h, _)| h)
            .collect();
        if out.len() == before {
            return out;
        }
    }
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

    #[test]
    fn dedup_fns_writes_a_body_once_and_drops_what_nothing_names() {
        let helpers = vec![
            quote!(
                fn int8(p0: i32) -> bool {
                    matches!(p0, -128..=127)
                }
            ),
            quote!(
                fn small(p0: i32) -> bool {
                    matches!(p0, -128..=127)
                }
            ),
            // what names it: an item that is not a free `fn` (a free `fn` nothing names is
            // not written)
            quote!(
                const X: bool = small(3);
            ),
        ];
        let out: Vec<String> = dedup_fns(helpers).into_iter().map(text).collect();
        let all = out.join(" ");
        assert_eq!(all.matches("matches!").count(), 1, "{all}");
        assert!(all.contains("int8(3)"), "{all}");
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
